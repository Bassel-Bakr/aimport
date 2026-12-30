//! What the abilities of a character do to it (docs/porting-followup.md, C-031, C-047, C-107).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::rig::view_of;
use super::{Figure, JUMP, directions};
use crate::SIMULATION;
use crate::zones::skills::{Dash, Deed, Grip, Order, Recall, Sense, Shoot, Sprint, Strike, Told};
use geometry::maths::Maths;
use geometry::space::Point;
use std::ops::Range;

/// What the abilities of a character do to it now.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Spell {
    /// Whether it cannot attack.
    pub(super) is_unarmed: bool,
    /// Whether it cannot turn.
    pub(super) cannot_turn: bool,
    /// Whether its keys stay as they are.
    pub(super) keeps_keys: bool,
    /// Its sprint, if it makes one.
    sprint: Option<Sprint>,
    /// Whether one has begun or ended since the last one that ended by the keys that move (+0xd9e).
    has_sprint: bool,
    /// Whether an ability takes it back, so that nobody sees, touches or hurts it.
    is_recalled: bool,
}

/// Returns a part of a speed, as the end of a dash leaves it. A part of 0 leaves a little in each direction.
fn left(speed: Point, part: f64) -> Point {
    if part == 0.0 {
        let least = SIMULATION.zones_practice.least;
        Point::new(least, least, least)
    } else {
        speed * part
    }
}

impl Spell {
    /// Tells whether its sprint keeps its keys to the sides as they are while it goes ahead.
    pub(super) fn keeps_aside(&self) -> bool {
        self.sprint.is_some_and(|sprint| sprint.leads_ahead)
    }
}

impl Figure<'_> {
    /// Begins the times of its abilities.
    pub fn begin_skills(&mut self, now: f64) {
        self.skills.begin_uses(now, &mut self.dice);
    }

    /// Begins the time until it tries its abilities by the settings of another bot of its rotation (0x14102ad60 and 0x14102fd40).
    pub fn plan_tries(&mut self, now: f64) {
        self.skills.plan_tries(now, &mut self.dice);
    }

    /// Draws whether it wants to use its abilities, as the last thing that its controller does with a new character (0x141032c70).
    pub fn wish(&mut self, now: f64) {
        self.skills.wish(now, &mut self.dice);
    }

    /// Begins the time at the start of a run in which it uses no abilities, as the last thing that its controller begins (0x1410294b0).
    pub fn block_skills(&mut self, now: f64) {
        self.skills.hold_back(now, &mut self.dice);
    }

    /// Fills its abilities as it comes back.
    pub(super) fn refill_skills(&mut self, now: f64) {
        self.skills.refill(now, &mut self.dice);
    }

    /// Begins the time until it tries its abilities (0x14102fd40).
    pub fn begin_tries(&mut self, now: f64) {
        self.skills.begin_tries(now, &mut self.dice);
    }

    /// Notices a hit, by which it may use an ability later.
    pub fn feel_pain(&mut self, damage: f64, now: f64) {
        self.skills.hit(damage, now, &mut self.dice);
    }

    /// Gets something back for its abilities because somebody died whom it has hurt (0x1410532f0).
    pub fn win_charges(&mut self, now: f64) {
        self.skills.win(now, &mut self.dice);
    }

    /// Learns whether the weapon in its hands still needs a moment after its last shot, and which weapons of its own an ability can shoot.
    /// Its abilities may wait for that.
    pub fn feel_weapon(&mut self, is_busy: bool, can_shoot: impl Fn(usize, bool) -> bool) {
        self.skills.feel_weapon(is_busy, can_shoot);
        self.tell_blocks();
    }

    /// Ends the dashes and sprints that yield because it wants to shoot. Of a dash, nothing else ends then: what it does to its character
    /// goes on, and so does the ball that hits others. The timer of a sprint goes on (0x141053eb0, 0x14103e2f0 and 0x1410405e0).
    pub fn pull_trigger(&mut self, now: f64) {
        for index in self.skills.own() {
            match self.skills.deed(index) {
                Deed::Dash(dash) if dash.yields => self.skills.stop(index, now, &mut self.dice),
                Deed::Sprint(sprint) if sprint.yields => self.end_sprint(sprint),
                _ => {}
            }
        }
    }

    /// Presses the key of one of its abilities or lets go of it, as a recording does (0x141054050).
    pub fn press_skill(&mut self, key: usize, is_pressed: bool) {
        self.skills.press(key, is_pressed);
        if !is_pressed {
            self.let_go(self.skills.own().start + key);
        }
    }

    /// Holds the key of one of its abilities or lets go of it itself, which does nothing while a recording has them (0x141053b10 and
    /// 0x141053ff0).
    pub fn hold_skill(&mut self, key: usize, is_held: bool) {
        let casts = self.mind.deck().casts();
        self.skills.hold(key, is_held, !casts);
        if !is_held && !casts {
            self.let_go(self.skills.own().start + key);
        }
    }

    /// Lets the keys of its abilities be as it holds them itself, because a recording does not hold them any more (0x141052d50).
    pub fn free_skills(&mut self) {
        for index in self.skills.own() {
            if self.skills.free(index) {
                self.let_go(index);
            }
        }
    }

    /// Does what one of its abilities does as its key is let go of: a sprint without a time ends, and the weapon of one that shoots lets go
    /// of its trigger (0x1410405b0 and 0x141040af0).
    fn let_go(&mut self, index: usize) {
        if !self.skills.own().contains(&index) {
            return;
        }
        match self.skills.deed(index) {
            Deed::Sprint(sprint)
                if sprint.time == 0.0 && !(sprint.ends_by_keys && self.spell.has_sprint) =>
            {
                self.end_sprint(sprint);
            }
            Deed::Shoot(shoot) => self.skills.order([Order::Grip(Grip::Loose(shoot))]),
            _ => {}
        }
    }

    /// Lets the time pass in which no key for an ability works, and tells whether such keys do something in this frame (0x141053ef0).
    pub fn feel_keys(&mut self, frame: f64) -> bool {
        self.skills.pass_rest(frame);
        !(self.is_hidden() || self.spell.is_unarmed || self.is_stunned)
    }

    /// Uses one of its abilities if its key is held. Each key works only a time after any other one (0x141053ef0).
    pub fn use_key(&mut self, index: usize, pause: f64, now: f64) {
        let told = self.skills.use_by_key(index, pause, now, &mut self.dice);
        self.obey_skill(index, told, now);
        self.tell_blocks();
    }

    /// Returns the number of the weapon that one of its abilities shoots, if it does.
    pub fn gun(&self, index: usize) -> Option<usize> {
        match self.skills.deed(index) {
            Deed::Shoot(shoot) => Some(shoot.arm),
            _ => None,
        }
    }

    /// Returns how many abilities it has.
    pub fn skills(&self) -> usize {
        self.skills.count()
    }

    /// Returns the numbers of its own abilities.
    pub fn own_skills(&self) -> Range<usize> {
        self.skills.own()
    }

    /// Returns the numbers of the abilities that are new in this frame.
    pub fn new_skills(&self) -> Range<usize> {
        self.skills.news()
    }

    /// Notices that a frame is over in which some of its abilities may have been new.
    pub fn settle_skills(&mut self) {
        self.skills.settle();
    }

    /// Learns where the weapons are that its own abilities shoot.
    pub fn load_guns(&mut self, guns: &[usize]) {
        self.skills.load_guns(guns);
    }

    /// Loses an ability that the last bot of its rotation had.
    pub fn lose_skill(&mut self, index: usize) {
        self.skills.lose(index);
    }

    /// Returns what its abilities still have to do to others, one after the other.
    pub fn order(&mut self) -> Option<Order> {
        self.skills.next_order()
    }

    /// Returns what one of its abilities does.
    pub fn deed(&self, index: usize) -> Deed {
        self.skills.deed(index)
    }

    /// Returns how one of its abilities hits others, and whether that is a melee ability.
    pub fn strike(&self, index: usize) -> Option<(Strike, bool)> {
        match self.skills.deed(index) {
            Deed::Strike(strike) => Some((strike, true)),
            Deed::Dash(dash) => dash.strike.map(|strike| (strike, false)),
            _ => None,
        }
    }

    /// Returns the middle and the radius of the ball with which one of its abilities hits others. That of a melee ability hangs ahead of its
    /// eyes, which something may have lifted, as far away as the body wanted for which it was made (0x14103c790), and that of a dash around its
    /// middle (0x14103db50). Both have its size, as far as their bodies have followed that, and stay balls (0x142e731e0 and 0x142e8a520).
    pub fn ball(&self, index: usize, lift: Point) -> Option<(Point, f64)> {
        let (strike, is_melee) = self.strike(index)?;
        let ([width, _], [wide, high]) = (self.scale(), self.skills.grown(index));
        let radius = strike.reach * wide.min(high);
        if !is_melee {
            return Some((self.middle(), radius));
        }
        let [[x, y, z], ..] = self.level_sight();
        let girth = self
            .skills
            .girth(index)
            .unwrap_or(self.kind.character().hitbox.radius);
        let away = girth + strike.reach;
        Some((
            self.eyes() + lift + Point::new(x, y, z) * (away * width),
            radius,
        ))
    }

    /// Lets one of its abilities live for a frame that ends now.
    pub fn practise(&mut self, index: usize, now: f64) {
        let told = self.skills.frame(index, now, &mut self.dice);
        self.obey_skill(index, told, now);
        self.tell_blocks();
    }

    /// Runs a timer of its tries, and tells whether it tries all of its abilities then.
    pub fn wake(&mut self, timer: usize, now: f64) -> bool {
        let tries = self.skills.wake(timer, now, &mut self.dice);
        self.tell_blocks();
        tries
    }

    /// Runs a timer of one of its abilities, if it has that one.
    pub fn wake_skill(&mut self, index: usize, timer: usize, now: f64) {
        if !self.skills.living().contains(&index) {
            return;
        }
        let told = self.skills.wake_one(index, timer, now, &mut self.dice);
        self.obey_skill(index, told, now);
        self.tell_blocks();
    }

    /// Tells the rules what it cannot do now. While nobody can see it, it tries nothing.
    fn tell_blocks(&mut self) {
        let Spell {
            is_unarmed,
            keeps_keys,
            ..
        } = self.spell;
        let is_stunned = self.is_stunned;
        self.skills.block([
            is_unarmed || is_stunned,
            keeps_keys || is_stunned,
            self.is_hidden() || is_stunned,
        ]);
    }

    /// Tells whether an ability keeps it from shooting.
    pub fn is_unarmed(&self) -> bool {
        self.spell.is_unarmed
    }

    /// Tells whether it is stunned.
    pub fn is_stunned(&self) -> bool {
        self.is_stunned
    }

    /// Is stunned from now on, by which it lets go of its key for jumping (0x141074b30 and 0x141401f20).
    pub fn stun(&mut self, now: f64) {
        self.press(JUMP, false, false, now);
        self.is_stunned = true;
        self.tell_blocks();
    }

    /// Is not stunned any more.
    pub fn come_to(&mut self) {
        self.is_stunned = false;
        self.tell_blocks();
    }

    /// Tells whether it is down because it crouches.
    pub fn crouches(&self) -> bool {
        self.run.climb.is_low
    }

    /// Gets the factors for its highest speed and its acceleration.
    pub fn carry(&mut self, burden: [f64; 2]) {
        self.burden = burden;
    }

    /// Tries one of its abilities, which may block the next ones. One that shoots needs a bot that uses weapons (0x141039790).
    pub fn attempt(&mut self, index: usize, uses_weapons: bool, sense: Sense, now: f64) {
        if matches!(self.skills.deed(index), Deed::Shoot(_)) && !uses_weapons {
            return;
        }
        let told = self.skills.attempt(index, sense, now, &mut self.dice);
        self.obey_skill(index, told, now);
        self.tell_blocks();
    }

    /// Does what the rules told for one of its abilities.
    fn obey_skill(&mut self, index: usize, told: Told, now: f64) {
        if told.begins {
            let casts = self.mind.deck().casts();
            self.skills.spend(index, !casts);
        }
        match self.skills.deed(index) {
            Deed::Dash(dash) => self.obey_dash((index, dash), told, now),
            Deed::Sprint(sprint) => {
                if told.begins {
                    self.spell.sprint = Some(sprint);
                    self.spell.has_sprint = true;
                    self.spell.is_unarmed |= sprint.stops_attacks;
                }
                if told.ends {
                    self.end_sprint(sprint);
                }
            }
            Deed::Strike(strike) => {
                if told.begins {
                    self.begin_strike(index, strike);
                }
                if told.ends {
                    self.skills.order([Order::Calm(index)]);
                }
            }
            Deed::Shoot(shoot) => {
                if told.begins {
                    self.shoot(shoot);
                }
            }
            Deed::Recall(recall) => {
                if told.begins {
                    self.begin_recall(index, recall);
                }
                if told.moves {
                    let left = self.skills.part(index);
                    self.skills.order([Order::Back(index, left)]);
                }
                if told.ends {
                    self.skills.order([Order::Arrive(index)]);
                    if recall.fills {
                        self.skills.order([Order::Grip(Grip::FillAll)]);
                    }
                }
            }
            Deed::Nothing => {}
        }
    }

    /// Does what the rules told for a dash. One that takes health from its character does that before it moves or blocks anything, so that the character
    /// may be dead or another bot by then (0x14103f120).
    fn obey_dash(&mut self, (index, dash): (usize, Dash), told: Told, now: f64) {
        if told.begins {
            self.refresh_by(dash);
        }
        if told.begins && dash.health < 0.0 {
            self.skills
                .order([Order::Hurt(-dash.health), Order::Dash(index)]);
            return;
        }
        if told.begins {
            self.begin_dash(index, dash, now);
        }
        if told.moves {
            self.go_on(index, dash);
        }
        if told.ends {
            self.free_from_dash();
            self.throw(left(self.speed(), dash.left));
            self.skills.order([Order::Calm(index)]);
        }
    }

    /// Begins a dash that has just taken health from its character.
    pub fn dash(&mut self, index: usize, now: f64) {
        if let Deed::Dash(dash) = self.skills.deed(index) {
            self.begin_dash(index, dash, now);
            if dash.time != 0.0 {
                self.go_on(index, dash);
            }
            self.tell_blocks();
        }
    }

    /// Begins to go back to where it was (0x1410402a0).
    fn begin_recall(&mut self, index: usize, recall: Recall) {
        self.skills.order([
            Order::Grip(Grip::Release),
            Order::Grip(Grip::Pause(recall.pause + recall.time)),
            Order::Recall(index),
        ]);
        self.spell.cannot_turn = true;
        self.spell.keeps_keys = true;
        self.spell.is_recalled = true;
    }

    /// Has arrived where it was, and can be seen, touched and hurt again (0x14103f5a0).
    pub fn appear_again(&mut self) {
        self.spell.cannot_turn = false;
        self.spell.keeps_keys = false;
        self.spell.is_recalled = false;
        self.tell_blocks();
    }

    /// Tells whether an ability takes it back, so that nothing hurts it (0x14106fa10).
    pub fn is_recalled(&self) -> bool {
        self.spell.is_recalled
    }

    /// Lets a player neither rise nor fall while an ability takes him back. His key for flying up works in each frame, also if nobody holds it, but only while nothing can
    /// touch him (0x141137f80).
    pub fn hover(&mut self) {
        if self.is_recalled() && matches!(self.mind, super::Mind::Player(_)) {
            self.run.climb.speed = 0.0;
        }
    }

    /// Tells whether nobody can see or touch it.
    pub fn is_hidden(&self) -> bool {
        self.is_away || self.spell.is_recalled
    }

    /// Is put somewhere else on its way back, whatever is in between.
    pub fn put(&mut self, place: Point) {
        self.run.put(place);
    }

    /// Begins to hit others (0x14103cfc0).
    fn begin_strike(&mut self, index: usize, strike: Strike) {
        self.skills
            .order([Order::Grip(Grip::Lower), Order::Grip(Grip::Cancel)]);
        if strike.pause > 0.0 {
            self.skills.order([Order::Grip(Grip::Rest(strike.pause))]);
        }
        self.skills.order([Order::Strike(index)]);
    }

    /// Shoots a weapon of its own (0x141040d20).
    fn shoot(&mut self, shoot: Shoot) {
        self.skills.order([Order::Grip(Grip::Shoot(shoot))]);
    }

    /// Reloads its weapon and gives it health at the start of a dash (0x14103f120 and 0x14103eb70).
    fn refresh_by(&mut self, dash: Dash) {
        if dash.reloads {
            self.skills
                .order([Order::Grip(Grip::Cancel), Order::Grip(Grip::Fill)]);
        }
        self.gained += dash.health.max(0.0);
    }

    /// Does to its weapons and to others what a dash that takes some time does at its start (0x14103ec20 and 0x14103f120).
    fn arm_dash(&mut self, index: usize, dash: Dash) {
        if dash.yields {
            self.skills.order([Order::Grip(Grip::Release)]);
        }
        if dash.stops_attacks {
            self.skills.order([Order::Grip(Grip::Rest(dash.time))]);
        }
        if dash.strike.is_some() {
            self.skills.order([Order::Strike(index)]);
        }
    }

    /// Begins a dash, or pushes it once if that takes no time. It remembers the direction that it keeps, if it does.
    fn begin_dash(&mut self, index: usize, dash: Dash, now: f64) {
        self.skills.keep_way(index, None);
        if dash.time == 0.0 {
            let own = self.speed();
            let own = if dash.is_weightless {
                Point::new(own.x, own.y, 0.0)
            } else {
                own
            };
            let speed = own + self.stride(dash, self.way_of(dash));
            self.throw(speed);
            return;
        }
        self.spell.cannot_turn = dash.keeps_view;
        self.spell.keeps_keys = dash.keeps_keys;
        if dash.is_weightless {
            self.movement.gravity = 0.0;
        }
        self.follow(now);
        self.arm_dash(index, dash);
        let way = dash.keeps_way.then(|| self.way_of(dash));
        self.skills.keep_way(index, way);
    }

    /// Gives it the speed of a dash for the next frame, which leads where it did at first or where it leads now.
    fn go_on(&mut self, index: usize, dash: Dash) {
        let way = self.skills.way(index).unwrap_or_else(|| self.way_of(dash));
        let speed = self.stride(dash, way);
        self.throw(speed);
    }

    /// Returns where the camera in its eyes looks, which looks where its body does while another one is behind it: to the right, up and to its right
    /// side, in degrees (+0x960 of the character, 0x141071380).
    pub fn lens(&self) -> [f64; 3] {
        match (self.is_level, self.lean.is_aslant()) {
            (false, _) => self.mind.camera(),
            (true, false) => [self.mind.front(), 0.0, 0.0],
            (true, true) => view_of(self.turn()),
        }
    }

    /// Returns the directions of its eyes, which look where its body does while its camera is behind it (0x141071380).
    fn level_sight(&self) -> [[f64; 3]; 3] {
        directions(self.lens())
    }

    /// Returns where a dash leads: along its keys or its view, and only level unless it climbs. Keys that are only held in part, as in some
    /// recordings, do not lead it (0x14103e3d0).
    fn way_of(&self, dash: Dash) -> Point {
        let [ahead, right, _] = self.level_sight();
        let level = ahead[0].hypotenuse(ahead[1]);
        let front = [ahead[0] / level, ahead[1] / level];
        let sight = if dash.climbs {
            Point::new(ahead[0], ahead[1], ahead[2])
        } else {
            Point::new(front[0], front[1], 0.0)
        };
        let ways = self.mind.held().ways;
        let [along, aside] = ways;
        let are_whole = ways.iter().all(|way| [-1.0, 0.0, 1.0].contains(way));
        if !dash.follows_keys || !are_whole || (along == 0.0 && aside == 0.0) {
            return sight;
        }
        let far = sight.x.hypotenuse(sight.y);
        let (sine, cosine) = aside.arctangent_over(along).sine_cosine();
        let part = |axis: usize| far * (front[axis] * cosine + right[axis] * sine);
        Point::new(part(0), part(1), sight.z)
    }

    /// Returns the speed of a dash that leads somewhere. Unless the character has no weight meanwhile, that has its own speed up too.
    fn stride(&self, dash: Dash, way: Point) -> Point {
        let own = if dash.is_weightless {
            0.0
        } else {
            self.run.climb.speed
        };
        way * dash.speed + Point::new(0.0, 0.0, dash.up + own)
    }

    /// Ends whatever sprint it makes, because this one does (0x141040760).
    fn end_sprint(&mut self, sprint: Sprint) {
        self.spell.sprint = None;
        self.spell.has_sprint = true;
        if sprint.stops_attacks {
            self.arm_again();
        }
    }

    /// Lets it attack again after a sprint, by which its trigger is as its controller holds it (0x141071030).
    fn arm_again(&mut self) {
        if std::mem::take(&mut self.spell.is_unarmed) {
            self.skills.order([Order::Grip(Grip::Return)]);
        }
    }

    /// Lets it use its keys, turn, attack and fall again after a dash (0x141070990).
    fn free_from_dash(&mut self) {
        self.spell.is_unarmed = false;
        self.spell.cannot_turn = false;
        self.spell.keeps_keys = false;
        self.movement.gravity = self.kind.character().movement.gravity;
    }

    /// Notices whether something was in the way of its dashes in this frame, and the speed that it has after that.
    pub(super) fn collide(&mut self) {
        let mut dashes = self
            .skills
            .living()
            .filter(|index| self.skills.stopped(*index).is_some());
        if dashes.next().is_none() {
            return;
        }
        let Some(speed) = (if self.movement.rules.sweeps {
            self.speed_against()
        } else {
            self.speed_into()
        }) else {
            return;
        };
        for index in self.skills.living() {
            if self.skills.stopped(index).is_some() {
                self.skills.meet(index, speed);
            }
        }
    }

    /// Returns the speed that it has after the first thing that it met whose side looks back at less than 45 degrees on the way that led there.
    /// The game tells what it met after all of its frame, when that has already changed its speed (0x14103deb0 and 0x142e7d0b0).
    fn speed_against(&self) -> Option<Point> {
        let blunt = SIMULATION.zones_practice.blunt.to_radians().cosine();
        let met = self
            .strides
            .met
            .iter()
            .find(|meeting| meeting.looks_back(blunt));
        met.map(|_| self.strides.speed_after(met, self.movement.bounces))
    }

    /// Returns the speed with which it met a wall or a floor closer than 45 degrees to its direction, if it moves without its capsule. What it
    /// meets after that is in the way of what is left of its direction.
    fn speed_into(&self) -> Option<Point> {
        let run = &self.run;
        let speed = run.wanted();
        let walls = run.body.touches.iter().flatten();
        let walls = walls.map(|[x, y]| Point::new(*x, *y, 0.0));
        let blunt = SIMULATION.zones_practice.blunt.to_radians().cosine();
        let mut way = speed;
        let mut is_met = false;
        for out in walls.chain(run.met()) {
            is_met |= -way.unit().dot(out) > blunt;
            way = way - out * way.dot(out);
        }
        is_met.then_some(speed)
    }

    /// Ends the dashes that something was in the way of, as soon as it has moved (0x14103deb0).
    pub fn halt(&mut self, now: f64) {
        for index in self.skills.living() {
            let part = self.skills.stopped(index);
            let Some((speed, part)) = self.skills.met(index).zip(part) else {
                continue;
            };
            self.skills.stop(index, now, &mut self.dice);
            self.free_from_dash();
            self.throw(left(speed, part));
            self.skills.order([Order::Calm(index)]);
        }
    }

    /// Takes the factor of its sprint for its highest speed. A sprint may end if its keys lead where it does not work. Then it can attack
    /// again, but nothing looks at its trigger (0x141064380).
    pub(super) fn sprint(&mut self, keys: [f64; 2]) {
        let sprint = self.spell.sprint.filter(|sprint| sprint.factor != 1.0);
        let factor = sprint.map(|sprint| sprint.factor(keys));
        if factor == Some(None)
            && sprint.is_some_and(|sprint| sprint.ends_by_keys && sprint.time >= 0.0)
        {
            self.spell.sprint = None;
            self.spell.has_sprint = false;
            self.spell.is_unarmed = false;
        }
        self.run.body.haste = factor.flatten().unwrap_or(1.0);
    }
}
