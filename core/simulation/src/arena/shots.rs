//! What the weapons of characters do in a run: their triggers, their shots, explosions, and what these do to others (0x1410804b0,
//! 0x141097c80, 0x141091260, 0x14108ef50, 0x141095ad0, 0x14108aca0 and 0x141085500 in KovaaKs, docs/porting-followup.md, C-109).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Arena;
use super::aim::{Sight, Trigger};
use super::arms::{Arm, Arms, Blast, Change, Harm, Holder, Path, Rest, Shot, Told};
use super::bodies::Part;
use super::fate::Blow;
use super::help::Cause;
use super::recorders::Step;
use crate::SIMULATION;
use crate::clocks::Clock;
use crate::zones::figure::Mind;
use crate::zones::figure::hands::Grips;
use crate::zones::figure::rig::turn_of;
use crate::zones::pilot::angles;
use crate::zones::pilot::track::{Grip, Hold};
use crate::zones::skills;
use contracts::run::{Key, Stroke};
use geometry::maths::Maths;
use geometry::space::{Point, Rotation};
use std::f64::consts::TAU;
use std::iter;
use std::sync::Arc;

/// How far a shot turns away from where its character looks, in degrees.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Scatter {
    /// By its place in the pattern of its weapon: up and to the right.
    pub pattern: [f64; 2],
    /// By a spread over a circle: up and to the right (0x14108cb60).
    pub round: [f64; 2],
    /// By a spread over a square: to its side, up and to the right (0x14108e280).
    pub cone: [f64; 3],
    /// By the recoil of its weapon: up and to the right (0x14108d3c0).
    pub recoil: [f64; 2],
    /// By a hit and by a landing of its player: up. The shots of a bot do not follow either (0x14108c400 and 0x14108e530).
    pub jolts: f64,
}

/// Where a ray of a shot goes, and how.
#[derive(Debug, Clone, Copy)]
struct Ray {
    /// Where it begins.
    from: Point,
    /// Where it ends if nothing is in its way.
    to: Point,
    /// Its radius, or 0 if it is a line.
    radius: f64,
    /// Whether it goes on through characters.
    pierces: bool,
}

/// Where a ray touches something.
#[derive(Debug, Clone, Copy)]
struct Contact {
    /// The part of its way that is over then.
    part: f64,
    /// The direction out of what it touches.
    out: Point,
    /// Whether that is the head of a character.
    is_head: bool,
}

/// How hits have made a character slower (0x141401c40, the event `CharacterTagged` of the Blueprint `FPSCharacter`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slowness {
    /// The factor for its speed now.
    factor: f64,
    /// The factor that it had when something hit it last.
    start: f64,
    /// Which part of the way back to its whole speed is over.
    part: f64,
    /// Which part of that way it makes in a second.
    rate: f64,
}

impl Default for Slowness {
    fn default() -> Self {
        Self {
            factor: 1.0,
            start: 1.0,
            part: 1.0,
            rate: 0.0,
        }
    }
}

impl Slowness {
    /// Gets worse by a hit that lasts for a time, with a factor of its own and the lowest one that several hits have together.
    fn grow(&mut self, [time, factor, least]: [f64; 3]) {
        self.factor = least.max(self.factor * factor);
        (self.start, self.part, self.rate) = (self.factor, 0.0, 1.0 / time);
    }

    /// Gets better for some time, and tells whether it is over by that.
    fn pass(&mut self, time: f64) -> bool {
        let part = self.part + self.rate * time;
        self.part = part.min(1.0);
        self.factor = self.start + (1.0 - self.start) * self.part;
        part > 1.0
    }
}

impl Ray {
    /// Returns its whole way.
    fn way(&self) -> Point {
        self.to - self.from
    }

    /// Returns where its middle is after a part of its way.
    fn at(&self, part: f64) -> Point {
        self.from + self.way() * part
    }

    /// Returns where it touches the parts of a character first, if it does.
    fn meets<'b>(&self, parts: impl Iterator<Item = (&'b Part, bool)>) -> Option<Contact> {
        let contacts = parts.filter_map(|(part, is_head)| {
            let (part, out) = part.strike(self.from, self.radius, self.way())?;
            Some(Contact { part, out, is_head })
        });
        contacts.min_by(|one, other| one.part.total_cmp(&other.part))
    }

    /// Returns the point of what it touches that is nearest to its middle.
    fn point(&self, contact: &Contact) -> Point {
        self.at(contact.part) - contact.out * self.radius
    }
}

/// Returns the radius with which something looks for what it meets. If it is very small, only a line does that (0x142b28520).
fn thick(radius: f64) -> f64 {
    if radius > SIMULATION.arena_shots.thin {
        radius
    } else {
        0.0
    }
}

impl Arena<'_> {
    /// Returns what the weapons of a character know about it.
    fn holder(&self, index: usize) -> Holder {
        let being = &self.all[index];
        let figure = &being.figure;
        let speed = figure.speed();
        Holder {
            frame: self.beat_of(index),
            world: self.world,
            is_alive: being.health.is_alive(),
            uses_weapons: being.wits.is_none() || being.member.arsenal.uses_weapons,
            is_stunned: figure.is_stunned(),
            is_blocked: figure.is_unarmed(),
            speed: speed.x.hypotenuse(speed.y),
            most: being.member.kind.character().movement.speed,
            crouches: figure.crouches() && figure.stands(),
            stands: figure.stands(),
            is_player: being.wits.is_none(),
            stoops: figure.crouches(),
        }
    }

    /// Tells a weapon of a character what it has to know now.
    fn inform(&mut self, index: usize, weapon: usize) {
        let (holder, waits) = (self.holder(index), self.has_darts(index, weapon));
        self.all[index].arms.feel(weapon, &holder, waits);
    }

    /// Does what a weapon has told. Sights that come up at once take the camera to the eyes before the weapon lets go of a charge
    /// (0x1410910f0), and bots hear it also if it only lets projectiles explode (0x141091260). Only after that, it takes another one of its
    /// profiles.
    fn carry_on(&mut self, index: usize, weapon: usize, told: Told) {
        self.choose_camera(index);
        if told.bursts {
            self.burst(index, weapon);
        }
        if let Some(numbers) = told.shoots {
            self.shoot(index, weapon, numbers);
        }
        if told.bursts || told.shoots.is_some() {
            self.be_heard(index, weapon);
        }
        if told.paces {
            self.burden(index);
            self.all[index].figure.take_pace();
        }
        self.jolt(index, told.turns);
        if told.swaps {
            let being = &mut self.all[index];
            let told = being.arms.swap(weapon, self.now, &mut being.dice);
            being.grasp();
            self.carry_on(index, weapon, told);
        }
    }

    /// Turns the view of a player up and to the right, unless a turn is nearly nothing (0x1410851c0 and 0x141085360).
    fn jolt(&mut self, index: usize, turns: [f64; 2]) {
        let least = SIMULATION.arena_jolts.least;
        let turns = turns.map(|turn| if turn.abs() <= least { 0.0 } else { turn });
        if let Mind::Player(hands) = &mut self.all[index].figure.mind {
            hands.jolt(turns);
        }
    }

    /// Forgets what would still turn the view of a player, as the frame of his controller is over (0x142edd080).
    pub(super) fn forget_jolts(&mut self, index: usize) {
        if let Mind::Player(hands) = &mut self.all[index].figure.mind {
            hands.forget_jolts();
        }
    }

    /// Takes the camera behind a character, or that in its eyes if it has no other or looks through its sights (0x141071380).
    fn choose_camera(&mut self, index: usize) {
        let being = &mut self.all[index];
        let is_behind = being.member.traits.behind.is_some() && !being.arms.is_close();
        let was_behind = std::mem::replace(&mut being.figure.is_level, is_behind);
        if was_behind && !is_behind {
            being.figure.level();
        }
    }

    /// Lets the view of a player turn because of a hit, in the part of a frame that waits for his movement and by his own time. That stops while
    /// he is stunned, a recording that sets his places turns him or nobody can see him (offsets 2209 to 2244, 3087 and 5156 to 5281 of the
    /// Blueprint `FPSCharacter`, 0x1410741c0, 0x141048070 and 0x14106b720).
    pub(super) fn flinch(&mut self, index: usize) {
        let beat = self.beat_of(index);
        let being = &mut self.all[index];
        let (figure, deck) = (&being.figure, being.figure.mind.deck());
        let is_led = figure.is_hidden() || figure.is_stunned() || deck.turns() && deck.places();
        if being.wits.is_none() && !is_led {
            let up = being.jolts.flinch(beat);
            self.jolt(index, [up, 0.0]);
        }
    }

    /// Lets the view of a character begin to sway because of a hit with which it got on the ground or left it, unless it already does (0x14106fd70). The time
    /// line of that gets its step now, so it still goes on in this frame (0x1430424c0).
    pub(super) fn shake(&mut self, index: usize) {
        let being = &mut self.all[index];
        if being.figure.is_shaken() && being.jolts.begin_to_sway(&being.member.traits.sway) {
            self.recorders.play(Step::Sway(index));
        }
    }

    /// Lets the view of a character sway for a frame, by its own time (0x142b19340). Its eyes move by it with all that hangs on them (0x14105d270).
    pub(super) fn sway(&mut self, index: usize) {
        let beat = self.beat_of(index);
        let being = &mut self.all[index];
        let up = being.jolts.sway(beat, &being.member.traits.sway);
        if !being.jolts.sways() {
            self.recorders.stop(Step::Sway(index));
        }
        self.jolt(index, [up, 0.0]);
        self.refresh(index);
        self.clash(index);
    }

    /// Lets a controller do something with the trigger of its character. It only remembers its key while a recording has the weapons, and it
    /// can only pull the trigger while nothing keeps it from that (0x14107f3d0, 0x141080310 and 0x141026600).
    pub(super) fn use_trigger(&mut self, index: usize, trigger: Trigger) {
        let being = &mut self.all[index];
        if trigger == Trigger::Once {
            being.arms.release_soon();
        }
        being.arms.holds = trigger != Trigger::Release;
        if being.figure.mind.deck().fights() {
            return;
        }
        if trigger == Trigger::Release {
            self.release(index);
        } else if being.can_fire() {
            self.press(index, trigger);
        }
    }

    /// Pulls the trigger of a character, which ends the dashes and sprints that yield to that and its protection (0x14107f440).
    pub(super) fn press(&mut self, index: usize, trigger: Trigger) {
        self.all[index].figure.pull_trigger(self.now);
        self.carry_out(index);
        let weapon = self.all[index].arms.held();
        self.inform(index, weapon);
        let being = &mut self.all[index];
        being.health.is_protected = false;
        let told = being.arms.pull(trigger, self.now, &mut being.dice);
        self.carry_on(index, weapon, told);
        if !self.all[index].arms.changes() {
            self.tell_help(index, Cause::Press);
        }
    }

    /// Lets go of the trigger of a character, whoever holds it (0x1410803f0).
    pub(super) fn release(&mut self, index: usize) {
        let weapon = self.all[index].arms.held();
        self.inform(index, weapon);
        let being = &mut self.all[index];
        let told = being.arms.pull(Trigger::Release, self.now, &mut being.dice);
        self.carry_on(index, weapon, told);
        self.tell_help(index, Cause::Release);
    }

    /// Lets go of the trigger of a charged weapon for a player, but not of the key for it (0x14113a330).
    pub(super) fn loose(&mut self, index: usize) {
        let weapon = self.all[index].arms.held();
        self.inform(index, weapon);
        let being = &mut self.all[index];
        let told = being.arms.loose(self.now, &mut being.dice);
        self.carry_on(index, weapon, told);
    }

    /// Does what a recording did with a key for weapons or abilities, or with its own step. After it, the keys are as the controller holds them
    /// (0x14107e8d0 and 0x141052d50).
    pub(super) fn hold(&mut self, index: usize, hold: Hold) {
        match hold {
            Hold::Press(Grip::Attack) => self.press(index, Trigger::Hold),
            Hold::Release(Grip::Attack) => self.release(index),
            Hold::Press(Grip::Reload) => self.reload(index),
            Hold::Press(Grip::Slot(weapon)) => self.take_arm(index, weapon),
            Hold::Press(Grip::Skill(skill)) => self.press_skill(index, skill, true),
            Hold::Release(Grip::Skill(skill)) => self.press_skill(index, skill, false),
            Hold::Press(Grip::Sights) => self.all[index].arms.want_sights(true),
            Hold::Release(Grip::Sights) => self.all[index].arms.want_sights(false),
            Hold::Return => self.free_keys(index),
            Hold::Begin | Hold::Stop => {
                self.all[index]
                    .figure
                    .mind
                    .deck_mut()
                    .flip(hold == Hold::Begin);
                self.recorders.hear();
            }
            Hold::Press(_) | Hold::Release(_) => {}
        }
    }

    /// Presses the key for an ability of a character or lets go of it, as a recording does.
    fn press_skill(&mut self, index: usize, skill: usize, is_pressed: bool) {
        self.all[index].figure.press_skill(skill, is_pressed);
        self.carry_out(index);
    }

    /// Does what a player wants with the keys for his weapons and abilities, in the order in which he has pressed them or let go of them
    /// (0x14307bf50).
    pub(super) fn use_grips(&mut self, index: usize, grips: Grips) {
        let Mind::Player(hands) = &self.all[index].figure.mind else {
            return;
        };
        let mut last = hands.grips();
        let mut strokes = std::mem::take(&mut self.strokes);
        for stroke in strokes.drain(..) {
            self.hear(index, stroke);
            last.take(stroke);
        }
        self.strokes = strokes;
        for stroke in last.strokes_to(grips) {
            self.hear(index, stroke);
        }
        self.heed_mouse(index);
    }

    /// Does what a player wants with a key for his weapons and abilities that he presses or lets go of. The one for shooting also lets him
    /// come back after a death (0x141139150, 0x141139220, 0x14107fe10, 0x14107e880, 0x1410809a0, 0x141080a30, 0x141053b10 and 0x141053ff0).
    /// So does the one for jumping (0x141137230). While nobody can see him, he only notices the keys for reloading and for the help of his weapon (`Hotbar` of the Blueprint
    /// `NewCharacterPlayerController`).
    fn hear(&mut self, index: usize, stroke: Stroke) {
        let figure = &mut self.all[index].figure;
        let is_seen = !figure.is_hidden();
        let Mind::Player(hands) = &mut figure.mind else {
            return;
        };
        let (is_new, fights) = (hands.grab(stroke), hands.deck().fights());
        if hands.tap(stroke, !is_seen) {
            self.return_by_hand(index);
            return;
        }
        if !is_new {
            return;
        }
        match (stroke.key, stroke.is_down) {
            (Key::Skill, is_down) if is_seen && stroke.index < figure.skills() => {
                figure.hold_skill(stroke.index, is_down);
                self.carry_out(index);
            }
            (Key::Weapon, true) if is_seen && !fights => self.take_arm(index, stroke.index),
            (Key::Reload, true) if !fights => self.reload(index),
            (Key::Sights, is_down) if is_seen => self.use_sights(index, is_down),
            (Key::Help, is_down) => {
                self.tell_help(index, if is_down { Cause::Begin } else { Cause::End })
            }
            (Key::Fire, true) => {
                if is_seen {
                    self.use_trigger(index, Trigger::Hold);
                }
                self.return_by_hand(index);
            }
            (Key::Fire, false) if is_seen => self.use_trigger(index, Trigger::Release),
            _ => {}
        }
    }

    /// Lets the keys of a character be as its controller holds them, unless the next recording has them already.
    fn free_keys(&mut self, index: usize) {
        let being = &mut self.all[index];
        if !being.figure.mind.deck().casts() {
            being.figure.free_skills();
            self.carry_out(index);
        }
        let being = &self.all[index];
        if being.figure.mind.deck().fights() {
            return;
        }
        let peers = being.arms.peers;
        self.return_trigger(index);
        self.use_sights(index, peers);
    }

    /// Pulls the trigger of a character or lets go of it, as its controller holds the key for that (0x14107e8d0 and 0x141071030).
    fn return_trigger(&mut self, index: usize) {
        let being = &self.all[index];
        let holds = being.arms.holds;
        if !being.can_fire() || being.figure.mind.deck().fights() || holds == being.arms.shoots() {
            return;
        }
        if holds {
            self.press(index, Trigger::Hold);
        } else {
            self.release(index);
        }
    }

    /// Lets a character press or let go of the key for its sights, which does nothing while a recording has its weapons or the sights still
    /// move (0x1410809a0, 0x141080a30 and 0x14107e9e0).
    fn use_sights(&mut self, index: usize, is_held: bool) {
        let being = &mut self.all[index];
        being.arms.peers = is_held;
        if being.figure.mind.deck().fights() {
            return;
        }
        let weapon = being.arms.held();
        self.inform(index, weapon);
        let being = &mut self.all[index];
        let told = being.arms.use_sights(is_held, self.now, &mut being.dice);
        self.carry_on(index, weapon, told);
    }

    /// Lowers the sights of a character that dies (0x141089810).
    pub(super) fn lower_sights(&mut self, index: usize) {
        let weapon = self.all[index].arms.held();
        self.inform(index, weapon);
        let being = &mut self.all[index];
        let told = being.arms.lower(self.now, &mut being.dice);
        self.carry_on(index, weapon, told);
    }

    /// Lets a character reload the weapon in its hands (0x14107fe10).
    fn reload(&mut self, index: usize) {
        let weapon = self.all[index].arms.held();
        self.inform(index, weapon);
        let being = &mut self.all[index];
        being.arms.reload(self.now, &mut being.dice);
    }

    /// Does what an ability of a character does to its weapons.
    pub(super) fn grip(&mut self, index: usize, grip: skills::Grip) {
        let now = self.now;
        let weapon = self.all[index].arms.held();
        self.inform(index, weapon);
        let being = &mut self.all[index];
        let (arms, dice) = (&mut being.arms, &mut being.dice);
        match grip {
            skills::Grip::Return => self.return_trigger(index),
            skills::Grip::Release => self.use_trigger(index, Trigger::Release),
            skills::Grip::Lower => arms.want_sights(false),
            skills::Grip::Cancel => arms.cancel(now, dice),
            skills::Grip::Fill => arms.fill_held(),
            skills::Grip::FillAll => arms.fill(),
            skills::Grip::Rest(time) => arms.rest(Rest::Least, time, now, dice),
            skills::Grip::Pause(time) => arms.rest(Rest::Anew, time, now, dice),
            skills::Grip::Shoot(shoot) => self.shoot_gun(index, shoot),
            skills::Grip::Loose(shoot) => self.loose_gun(index, shoot),
        }
    }

    /// Lets an ability of a character let go of the trigger of its own weapon (0x141040af0).
    fn loose_gun(&mut self, index: usize, shoot: skills::Shoot) {
        let now = self.now;
        let weapon = self.all[index].arms.slots() + shoot.arm;
        self.inform(index, weapon);
        let being = &mut self.all[index];
        let told = being
            .arms
            .loose_gun(shoot.arm, shoot.pause, now, &mut being.dice);
        self.carry_on(index, weapon, told);
    }

    /// Lets an ability of a character shoot a weapon of its own, by which the one in the hands may have to wait (0x141040d20).
    fn shoot_gun(&mut self, index: usize, shoot: skills::Shoot) {
        let now = self.now;
        let weapon = self.all[index].arms.slots() + shoot.arm;
        self.inform(index, weapon);
        let being = &mut self.all[index];
        let told = being.arms.shoot_gun(
            shoot.arm,
            [shoot.pause, shoot.rounds as f64],
            now,
            &mut being.dice,
        );
        self.carry_on(index, weapon, told);
        if shoot.pause > 0.0 {
            let being = &mut self.all[index];
            being
                .arms
                .rest(Rest::Only, shoot.pause, now, &mut being.dice);
        }
    }

    /// Lets a character want another weapon (0x14107e880).
    fn take_arm(&mut self, index: usize, weapon: usize) {
        let held = self.all[index].arms.held();
        self.inform(index, held);
        let being = &mut self.all[index];
        let Some(told) = being.arms.take(weapon, self.now, &mut being.dice) else {
            return;
        };
        self.carry_on(index, held, told);
        let being = &mut self.all[index];
        let told = being.arms.put_away(weapon, self.now, &mut being.dice);
        self.carry_on(index, held, told);
    }

    /// Lets what holds the weapons of a character live for a frame. It changes them if it can, and moves its sights (0x1410804b0, 0x141080570 and
    /// 0x14107eb30).
    pub(super) fn handle(&mut self, index: usize) {
        let now = self.now;
        self.choose_camera(index);
        let held = self.all[index].arms.held();
        self.inform(index, held);
        let being = &mut self.all[index];
        if let Some((last, told)) = being.arms.change(now, &mut being.dice) {
            self.carry_on(index, last, told);
            if self.player == Some(index) {
                self.all[index].grasp();
            }
            self.press_again(index);
        }
        let held = self.all[index].arms.held();
        self.inform(index, held);
        let being = &mut self.all[index];
        let told = being.arms.sight(now, &mut being.dice);
        self.carry_on(index, held, told);
        self.burden(index);
        self.refresh(index);
    }

    /// Lets a weapon of a character live for a frame, in which it may shoot several times (0x141097c80).
    pub(super) fn live(&mut self, index: usize, weapon: usize) {
        let now = self.now;
        self.inform(index, weapon);
        let being = &mut self.all[index];
        let told = being.arms.move_sights(weapon, now, &mut being.dice);
        self.carry_on(index, weapon, told);
        self.inform(index, weapon);
        let being = &mut self.all[index];
        let mut told = being.arms.frame(weapon, now, &mut being.dice);
        self.carry_on(index, weapon, told);
        while told.again {
            self.inform(index, weapon);
            let being = &mut self.all[index];
            told = being.arms.go_on(weapon, now, &mut being.dice);
            self.carry_on(index, weapon, told);
        }
    }

    /// Pulls the trigger of a new weapon if the character still wants to shoot. Nothing keeps it from that (0x14107f440).
    fn press_again(&mut self, index: usize) {
        if self.all[index].arms.shoots() {
            self.press(index, Trigger::Hold);
        }
    }

    /// Runs a timer of a weapon of a character.
    pub(super) fn wake_arm(&mut self, index: usize, [weapon, timer]: [usize; 2]) {
        let now = self.now;
        self.inform(index, weapon);
        let being = &mut self.all[index];
        let told = being.arms.wake([weapon, timer], now, &mut being.dice);
        self.carry_on(index, weapon, told);
    }

    /// Begins the times after which a bot changes its weapon, as it loads its profile (0x141032c70).
    pub(super) fn plan_changes(&mut self, index: usize) {
        let being = &mut self.all[index];
        let pause = being.member.arsenal.pause;
        let is_aimless = being
            .member
            .brain
            .as_ref()
            .is_some_and(|brain| brain.is_aimless);
        being
            .changer
            .load(is_aimless, pause, self.now, &mut being.dice);
    }

    /// Runs a timer after which a bot may choose a weapon and the profile by which it aims with that (0x14102ab90 and 0x141038090).
    pub(super) fn choose_arm(&mut self, index: usize, timer: [usize; 2]) {
        let now = self.now;
        let being = &mut self.all[index];
        let member = being.member;
        let arsenal = &member.arsenal;
        let is_free = !being.figure.mind.deck().fights();
        let senses = [arsenal.uses_weapons && is_free, being.arms.reloads()];
        match being
            .changer
            .wake(timer, senses, arsenal.pause, now, &mut being.dice)
        {
            Some(Change::First) => {
                let first = Arms::first(&arsenal.weights);
                being.has_weapon = first.is_some();
                if let Some(weapon) = first.filter(|_| is_free) {
                    self.take_arm(index, weapon);
                }
            }
            Some(Change::Draw) => {
                let weapon = Arms::draw(&arsenal.weights, &mut being.dice);
                if let Some(weapon) = weapon {
                    self.take_arm(index, weapon);
                }
                let sight =
                    weapon.map_or(arsenal.usual.as_ref(), |weapon| arsenal.sights.get(weapon));
                self.aim_by(index, sight, weapon.is_some());
            }
            Some(Change::Plain) => {
                let sight = member.brain.as_ref().map(|brain| &brain.sight);
                self.aim_by(index, sight, false);
            }
            None => {}
        }
    }

    /// Lets a bot aim by a profile. If that comes with a weapon, a sniper begins anew (0x141036d80 and 0x1410376b0).
    fn aim_by(&mut self, index: usize, sight: Option<&Arc<Sight>>, begins: bool) {
        let Some(sight) = sight.map(|sight| self.all[index].sight(sight)) else {
            return;
        };
        self.think(index, |_, around, _, dice| {
            if begins {
                around
                    .aim
                    .turn_into(sight, &around.eyes, &mut around.view, dice);
            } else {
                around.aim.take_sight(sight);
            }
        });
    }

    /// Lets a character get faster again after a hit for a frame.
    pub(super) fn recover(&mut self, index: usize) {
        let beat = self.beat_of(index);
        if self.all[index].slowness.pass(beat) {
            self.recorders.stop(Step::Slow(index));
        }
        self.burden(index);
    }

    /// Lets a character feel what makes it slower: its weapon, its charge, its sights and hits (0x141072160 and 0x141042dc0).
    fn burden(&mut self, index: usize) {
        let being = &mut self.all[index];
        let [speed, acceleration] = being.arms.burden();
        being
            .figure
            .carry([speed * being.slowness.factor, acceleration]);
    }

    /// Gives one who has killed a character the ammunition for that, and may end the help of a player (0x1410937a0 and the function
    /// `GotKillCredit` of the Blueprint `FPSCharacter`).
    pub(super) fn reward(&mut self, index: usize, victim: usize) {
        let gift = self.all[victim].member.arsenal.gift;
        let spare = self.stage.limits.spare;
        let killer = &mut self.all[index];
        killer.arms.win([gift, spare], self.now, &mut killer.dice);
        self.tell_help(index, Cause::Kill);
    }

    /// Lets a weapon shoot what it has loaded with its spread and its charge, and then all that shoots with it now (0x141091260).
    fn shoot(&mut self, index: usize, weapon: usize, numbers: [f64; 2]) {
        let arms = &self.all[index].arms;
        let (Some((loaded, first)), Some(arm)) = (arms.loaded(weapon), arms.active(weapon)) else {
            return;
        };
        let (loaded, arm, others) = (loaded.clone(), arm.clone(), arms.others(weapon).cloned());
        self.fire(index, [weapon, first], [&arm, &loaded], numbers);
        if let Some(others) = others {
            for number in 1..others.shots.len() {
                self.fire(index, [weapon, number], [&arm, &others], numbers);
            }
        }
        let being = &mut self.all[index];
        let told = being.arms.end_shot(weapon, self.now, &mut being.dice);
        self.jolt(index, told.turns);
    }

    /// Sends off one of the shots that a weapon has loaded, by how it spreads them now (0x14108ef50 and 0x141093290). Each projectile counts
    /// as a shot, and all rays together as one.
    fn fire(
        &mut self,
        index: usize,
        [weapon, number]: [usize; 2],
        [arm, loaded]: [&Arc<Arm>; 2],
        [spread, charge]: [f64; 2],
    ) {
        let shots = loaded.shots.get(number);
        let Some(shot) = shots.filter(|shot| shot.path != Path::Nowhere) else {
            return;
        };
        let Path::Ray {
            reach,
            radius,
            pierces,
        } = shot.path
        else {
            for bullet in 0..shot.count {
                let scatter = self.scatter([index, weapon], arm, bullet, spread);
                let start = self.start(index, shot.from, &scatter);
                self.launch((index, weapon, number), loaded, charge, start);
                if self.all[index].arms.counts(weapon) {
                    self.note_bullet([index, weapon], shot.possible());
                    self.count_shot(index, shot.possible());
                }
            }
            return;
        };
        let radius = thick(radius);
        let outer = std::mem::replace(&mut self.base, self.found.len());
        let mut possible = 0.0;
        for bullet in 0..shot.count {
            let scatter = self.scatter([index, weapon], arm, bullet, spread);
            let [from, to] = self.line(index, shot.from, &scatter, reach);
            let ray = Ray {
                from,
                to,
                radius,
                pierces,
            };
            self.send([index, weapon], shot, &ray, charge);
            if self.all[index].arms.counts(weapon) {
                self.note_bullet([index, weapon], shot.possible());
                possible += shot.possible();
            }
        }
        if shot.count > 0 && self.all[index].arms.counts(weapon) {
            self.count_shot(index, possible);
        }
        self.settle([index, weapon], &shot.harm);
        self.found.truncate(self.base);
        self.base = outer;
    }

    /// Draws how far a bullet turns away (0x14108cb60 and 0x14108e280).
    fn scatter(
        &mut self,
        [index, weapon]: [usize; 2],
        arm: &Arm,
        bullet: usize,
        spread: f64,
    ) -> Scatter {
        let being = &mut self.all[index];
        let dice = &mut being.dice;
        let wide = spread.clamp(0.0, SIMULATION.arena_shots.widest);
        let mut scatter = Scatter {
            pattern: arm.turns.get(bullet).copied().unwrap_or_default(),
            recoil: being.arms.lean(weapon),
            jolts: if being.wits.is_none() {
                being.jolts.lean(&being.member.traits.sway)
            } else {
                0.0
            },
            ..Scatter::default()
        };
        if arm.is_round {
            let far = dice.roll() * wide;
            let (sin, cos) = (dice.roll() * TAU).sine_cosine();
            scatter.round = [sin * far, cos * far];
        } else {
            let [side, right, up] = [0; 3].map(|_| dice.span([-wide, wide]));
            scatter.cone = [side, up, right];
        }
        scatter
    }

    /// Returns where a ray begins and ends. It ends at a distance from the camera, also if it begins somewhere else (0x14108dc20 and
    /// 0x14108cee0).
    fn line(&self, index: usize, offset: Point, scatter: &Scatter, reach: f64) -> [Point; 2] {
        let figure = &self.all[index].figure;
        let view = turn_of(figure.camera());
        let [side, up, right] = scatter.cone;
        let turned = Rotation::from_degrees(side, up, right).after(view);
        let [_, pitch, yaw] = turned.degrees();
        let pitch =
            pitch + scatter.round[0] + scatter.pattern[0] + scatter.recoil[0] + scatter.jolts;
        let yaw = yaw + scatter.round[1] + scatter.pattern[1] + scatter.recoil[1];
        let [ahead, _, _] = Rotation::from_degrees(0.0, pitch, yaw).axes();
        [
            self.muzzle(index, view.apply(offset), view),
            self.camera(index) + ahead * reach,
        ]
    }

    /// Returns where a ray begins that a character shoots along a view, from a place next to its eyes. With a camera behind it, it begins next
    /// to that instead if nothing is between its eyes and what the camera shows (0x14108dc20).
    fn muzzle(&self, index: usize, offset: Point, view: Rotation) -> Point {
        let near = self.eyes(index) + offset;
        if !self.all[index].figure.is_level {
            return near;
        }
        let [reach, _] = SIMULATION.arena_shots.sights;
        let way = self.sight(index, offset, view, reach);
        if self.wall(&Ray { from: near, ..way }).is_some() {
            near
        } else {
            way.from
        }
    }

    /// Returns a line from next to the camera of a character to what that shows straight ahead, up to a distance (0x14108dc20 and
    /// 0x14108d5a0).
    fn sight(&self, index: usize, offset: Point, view: Rotation, reach: f64) -> Ray {
        let [ahead, _, _] = view.axes();
        let camera = self.camera(index);
        let ray = Ray {
            from: camera + offset,
            to: camera + ahead * reach,
            radius: 0.0,
            pierces: false,
        };
        let to = self
            .wall(&ray)
            .map_or(ray.to, |(part, out)| ray.at(part) + out);
        Ray { to, ..ray }
    }

    /// Returns where the camera of a character is: in its eyes or behind it (+0x970 of the character).
    pub(super) fn camera(&self, index: usize) -> Point {
        let figure = &self.all[index].figure;
        let eyes = self.eyes(index);
        if figure.is_level {
            eyes + figure.rig.place(figure.turn())
        } else {
            eyes
        }
    }

    /// Lets the camera behind a character follow it, unless a wall or somebody else is in its way. Sights move it (0x142c992d0 and
    /// 0x141083fe0).
    pub(super) fn place_camera(&mut self, index: usize) {
        let being = &self.all[index];
        let Some(arm) = being.member.traits.behind else {
            return;
        };
        let shift = being.arms.shift();
        let [back, aside, up] = std::array::from_fn(|axis| arm[axis] + shift[axis]);
        let view = match &being.figure.mind {
            Mind::Player(hands) => hands.view(),
            Mind::Pilot(_) => being.figure.rig.lead,
        };
        let [ahead, right, _] = turn_of(view).axes();
        let eyes = self.eyes(index);
        let from = eyes + Point::new(0.0, 0.0, up);
        let mut place = from - ahead * back + right * aside;
        if back != 0.0 {
            place = self.clear_way(index, from, place);
        }
        let figure = &mut self.all[index].figure;
        figure.rig.follow(figure.turn(), view, place - eyes);
    }

    /// Returns how far the camera behind a character gets on its way to a place before something stops it (0x142c992d0).
    fn clear_way(&self, index: usize, from: Point, to: Point) -> Point {
        let radius = SIMULATION.arena_shots.camera;
        let ray = Ray {
            from,
            to,
            radius,
            pierces: false,
        };
        if self.stage.walls.screens.touch(from, radius) {
            return from;
        }
        let others = (0..self.all.len()).filter(|other| *other != index);
        let parts = others.filter_map(|other| Some(ray.meets(self.parts(other))?.part));
        let wall = self.wall(&ray).map(|(part, _)| part);
        ray.at(parts.chain(wall).fold(1.0, f64::min))
    }

    /// Returns where the camera in the eyes of a character is, which also moves up when its player lands.
    pub(super) fn eyes(&self, index: usize) -> Point {
        self.all[index].brow()
    }

    /// Returns where a projectile begins, and how its directions are turned. Its own turns come before the view, except for a spread over a
    /// square, which comes after it (0x141093290, 0x14108dc20 and 0x142d15410). With a camera behind its character, it goes from the eyes to
    /// what the camera shows (0x14108d5a0).
    fn start(&self, index: usize, offset: Point, scatter: &Scatter) -> (Point, Rotation) {
        let figure = &self.all[index].figure;
        let view = turn_of(figure.camera());
        let [side, up, right] = scatter.cone;
        let turns = [
            scatter.pattern,
            scatter.round,
            scatter.recoil,
            [scatter.jolts, 0.0],
        ];
        let turns = turns.map(|[up, right]| Rotation::from_degrees(0.0, up, right));
        let [pattern, round, recoil, jolts] = turns;
        let offset = view.apply(offset);
        let from = self.eyes(index) + offset;
        let lead = if figure.is_level {
            let [_, reach] = SIMULATION.arena_shots.sights;
            let [yaw, pitch] = angles(self.sight(index, offset, view, reach).to - from);
            Rotation::from_degrees(0.0, pitch, yaw)
        } else {
            view
        };
        let own = lead.after(jolts.after(recoil.after(round).after(pattern)));
        let turn = Rotation::from_degrees(side, up, right).after(own);
        (from, turn)
    }

    /// Returns whom a line straight ahead from the camera of a character meets first, if nothing is before that (0x141132b00).
    pub(super) fn ahead(&self, index: usize) -> Option<usize> {
        let [yaw, pitch, tilt] = self.all[index].figure.mind.view();
        let [ahead, _, _] = Rotation::from_degrees(tilt, pitch, yaw).axes();
        let from = self.camera(index);
        let ray = Ray {
            from,
            to: from + ahead * SIMULATION.arena_help.reach,
            radius: 0.0,
            pierces: false,
        };
        let others = (0..self.all.len()).filter(|other| *other != index);
        let hits = others.filter_map(|other| Some((other, ray.meets(self.parts(other))?.part)));
        let (other, part) = hits.min_by(|(_, one), (_, other)| one.total_cmp(other))?;
        self.stage
            .walls
            .lets_through(from, ray.at(part))
            .then_some(other)
    }

    /// Sends a ray, lets it explode where it ends, and notices whom it hits (0x141095ad0).
    fn send(&mut self, [index, weapon]: [usize; 2], shot: &Shot, ray: &Ray, charge: f64) {
        if ray.pierces {
            self.pierce([index, weapon], shot, ray, charge);
            return;
        }
        let others = (0..self.all.len()).filter(|other| *other != index);
        let hits = others.filter_map(|other| Some((other, ray.meets(self.parts(other))?)));
        let hit = hits.min_by(|(_, one), (_, other)| one.part.total_cmp(&other.part));
        let wall = self.wall(ray);
        let hit = hit.filter(|(_, contact)| wall.is_none_or(|(part, _)| contact.part <= part));
        let end = match (&hit, wall) {
            (Some((_, contact)), _) => ray.at(contact.part) + contact.out,
            (None, Some((part, out))) => ray.at(part) + out,
            (None, None) => ray.to,
        };
        self.note_ray(index, [ray.from, end]);
        self.explode_shot([index, weapon], shot, end, hit.map(|(victim, _)| victim));
        if let Some((victim, contact)) = hit {
            self.note(
                [index, weapon],
                victim,
                (&shot.harm, charge),
                (ray.point(&contact), contact.is_head),
            );
        }
    }

    /// Returns after which part of its way a ray meets a wall, if it does, and the direction out of that.
    fn wall(&self, ray: &Ray) -> Option<(f64, Point)> {
        let (screens, way) = (self.stage.walls.screens, ray.way());
        if ray.radius <= 0.0 {
            return screens.line(ray.from, way);
        }
        screens
            .first_halt(ray.from, ray.radius, way)
            .map(|stop| (stop.part, stop.out))
    }

    /// Sends a ray through all characters up to a wall, which a line without any width looks for (0x142d2bfa0 and 0x142d14380).
    fn pierce(&mut self, [index, weapon]: [usize; 2], shot: &Shot, ray: &Ray, charge: f64) {
        let line = Ray {
            radius: 0.0,
            ..*ray
        };
        let wall = self.wall(&line);
        let to = wall.map_or(ray.to, |(part, out)| ray.at(part) + out);
        let ray = Ray { to, ..*ray };
        self.note_ray(index, [ray.from, to]);
        self.explode_shot([index, weapon], shot, to, None);
        let mut struck = std::mem::take(&mut self.struck);
        let others = (0..self.all.len()).filter(|other| *other != index);
        struck.extend(others.filter_map(|other| {
            let contact = ray.meets(self.parts(other))?;
            Some((contact.part, other, ray.point(&contact), contact.is_head))
        }));
        struck.sort_unstable_by(|one, other| one.0.total_cmp(&other.0).then(one.1.cmp(&other.1)));
        for (_, victim, point, is_head) in struck.drain(..) {
            self.note(
                [index, weapon],
                victim,
                (&shot.harm, charge),
                (point, is_head),
            );
        }
        self.struck = struck;
    }

    /// Returns the place of a character in the list of those that the shot of now hits, where it comes once (0x141088cb0).
    fn entry(&mut self, victim: usize) -> usize {
        let mut own = self.found.iter().enumerate().skip(self.base);
        let place = own
            .find(|(_, (found, ..))| *found == victim)
            .map(|(place, _)| place);
        place.unwrap_or_else(|| {
            self.found.extend([(victim, 0.0, false)]);
            self.found.len() - 1
        })
    }

    /// Notices that a ray hits a character at a point. One that only its head hurts gets no damage elsewhere (0x141088cb0 and
    /// 0x141084b80).
    fn note(
        &mut self,
        [index, weapon]: [usize; 2],
        victim: usize,
        (harm, charge): (&Harm, f64),
        (at, is_head): (Point, bool),
    ) {
        self.all[index].arms.count_again(weapon);
        let entry = self.entry(victim);
        let is_head = is_head && harm.finds_head;
        if self.seen[victim].needs_head && !is_head {
            return;
        }
        let distance = (at - self.all[index].figure.middle()).length();
        let damage = harm.at(distance, charge, is_head);
        if damage.abs() > SIMULATION.arena_arms.least {
            self.found[entry].2 |= is_head;
            self.found[entry].1 += damage;
            self.count_damage(index, victim, damage);
        }
        if self.is_mark(index, victim) {
            self.note_mark([index, weapon]);
        }
    }

    /// Lets the rays of a shot do to all that they have hit what they do. If they do no damage, nothing happens (0x14108ef50).
    fn settle(&mut self, [index, weapon]: [usize; 2], harm: &Harm) {
        let own = &self.found[self.base..];
        let sum: f64 = own.iter().map(|(_, damage, _)| damage).sum();
        let is_head = own.iter().any(|(.., is_head)| *is_head);
        if sum.abs() <= SIMULATION.arena_arms.least {
            return;
        }
        let from = self.all[index].figure.middle();
        for entry in self.base..self.found.len() {
            let (victim, damage, meets_head) = self.found[entry];
            let before = self.before(victim);
            self.affect((index, weapon), victim, harm, is_head);
            let blow = Blow {
                damage,
                by: Some(index),
                from,
                push: harm.push,
            };
            self.hurt(victim, &blow);
            self.note_strike([index, victim], before, meets_head);
            self.shove(index, victim, from, harm.flat);
            self.count_hit(index, victim, damage);
        }
    }

    /// Lets a shot explode somewhere if it can. Its rays do something to those around it later as well.
    fn explode_shot(
        &mut self,
        [index, weapon]: [usize; 2],
        shot: &Shot,
        at: Point,
        spared: Option<usize>,
    ) {
        if let Some(blast) = &shot.blast {
            self.blow_up((index, weapon), (blast, &shot.harm, &shot.harm), at, spared);
        }
    }

    /// Lets something of a character explode, which hurts all around it but one (0x14108aca0). The effects are those of the shot that
    /// its weapon has loaded last, while all else belongs to what explodes.
    pub(super) fn explode(
        &mut self,
        by: (usize, usize),
        blast: &Blast,
        harm: &Harm,
        at: Point,
        spared: Option<usize>,
        effects: &Harm,
    ) {
        let outer = std::mem::replace(&mut self.base, self.found.len());
        self.blow_up(by, (blast, harm, effects), at, spared);
        self.found.truncate(self.base);
        self.base = outer;
    }

    /// Does what an explosion does. First comes the character that it belongs to, and then all others in their order.
    fn blow_up(
        &mut self,
        (by, weapon): (usize, usize),
        (blast, harm, effects): (&Blast, &Harm, &Harm),
        at: Point,
        spared: Option<usize>,
    ) {
        let numbers = &SIMULATION.arena_shots;
        let way = [at, at + Point::new(0.0, 0.0, numbers.rise)];
        let from = at - Point::new(0.0, 0.0, numbers.sink);
        let others = (0..self.all.len()).filter(|other| *other != by);
        let mut has_mark = false;
        for victim in iter::once(by).chain(others) {
            let seen = &self.seen[victim];
            let root = seen.end.middle;
            let is_near = self
                .parts(victim)
                .any(|(part, _)| part.meets(&way, thick(blast.radius)));
            let is_stopped = blast.is_stopped && !self.stage.walls.lets_through(at, root);
            if spared == Some(victim) || !is_near || is_stopped || seen.needs_head {
                continue;
            }
            self.entry(victim);
            let [middle, end] = blast.damage;
            let far = (root - at).length().min(blast.radius) / blast.radius;
            let damage = (end - middle) * far + middle;
            let is_own = victim == by;
            if is_own && blast.forgets {
                self.all[by].attackers.fill(false);
            }
            let blow = Blow {
                damage: if is_own { damage * blast.own } else { damage },
                by: Some(by),
                from,
                push: harm.push,
            };
            let before = self.before(victim);
            self.hurt(victim, &blow);
            if !is_own {
                self.note_strike([by, victim], before, false);
                self.affect((by, weapon), victim, effects, false);
            }
            self.shove(by, victim, from, harm.flat);
            self.count_hit(by, victim, blow.damage);
            self.count_damage(by, victim, blow.damage);
            has_mark |= self.is_mark(by, victim);
        }
        if has_mark {
            self.note_mark([by, weapon]);
        }
    }

    /// Pushes a character by speeds that do not depend on the damage: up, and level away from a place (0x140d0cc90, 0x140d0cc30 and
    /// 0x141063300). The factor of 100 and the mass cancel each other out here too (0x142b2d290).
    pub(super) fn shove(
        &mut self,
        by: usize,
        victim: usize,
        from: Point,
        [level, up]: [[f64; 2]; 2],
    ) {
        let dice = &mut self.all[by].dice;
        let up = dice.span(up);
        let level = dice.span(level);
        let figure = &mut self.all[victim].figure;
        if up != 0.0 {
            figure.push(Point::new(0.0, 0.0, up));
        }
        if level != 0.0 {
            let way = figure.middle() - from;
            let way = Point::new(way.x, way.y, 0.0);
            let is_far = way.dot(way) > SIMULATION.arena_arms.least;
            figure.push(if is_far { way.unit() } else { way } * level);
        }
    }

    /// Lets a hit stun a character and make it slower, unless it is dead or in the team of who did it (0x141085500). A stun also tells the
    /// weapons of the victim (0x141074b30), and ends that who did it reloads the one in its hands. The hit also turns the view of a player.
    pub(super) fn affect(
        &mut self,
        (by, weapon): (usize, usize),
        victim: usize,
        harm: &Harm,
        is_head: bool,
    ) {
        let (now, time) = (self.now, self.time_of(victim));
        if !self.all[victim].health.is_alive() || self.seen[by].is_mate(&self.seen[victim]) {
            return;
        }
        if harm.stun > 0.0 {
            let being = &mut self.all[victim];
            Clock::Daze.list(0, &being.ledger).set(0, time + harm.stun);
            being.figure.stun(time);
            being.arms.stun(now, &mut being.dice);
            let being = &mut self.all[by];
            being.arms.cancel(now, &mut being.dice);
        }
        let [time, factor, least] = harm.slow;
        if time > 0.0 && factor < 1.0 && least < 1.0 {
            self.all[victim].slowness.grow(harm.slow);
            self.recorders.play(Step::Slow(victim));
            self.burden(victim);
        }
        let being = &mut self.all[by];
        let jab = being.arms.punch(weapon, is_head, now, &mut being.dice);
        let being = &mut self.all[victim];
        if let Some(jab) = jab.filter(|_| being.wits.is_none()) {
            being.jolts.punch(jab);
        }
    }
}
