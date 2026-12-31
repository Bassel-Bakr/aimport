//! A character in a run of a scenario (docs/porting-followup.md, C-107).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Stage;
use super::aim::{Aim, End, Eyes};
use super::arms::{Arms, Changer};
use super::bodies::{Husk, Limbs, Part, Shells, resized, tilted};
use super::changes::Changes;
use super::health::Health;
use super::health::single;
use super::help::Help;
use super::jolts::Jolts;
use super::lives::Lives;
use super::lumps::Lump;
use super::objects::{PARTS, Touch};
use super::recall::Trails;
use super::role::{Corpse, Member, Slot};
use super::shots::Slowness;
use super::sight::{Outline, Seen, Spare};
use super::skins::{Model, Skin};
use super::strikes::Swings;
use super::targets::Seeker;
use super::timers::Timers;
use super::turns::Turns;
use crate::SIMULATION;
use crate::clocks::Clock;
use crate::zones::crowd::Blocker;
use crate::zones::figure::hands::Hands;
use crate::zones::figure::{Figure, Gift, Mind};
use crate::zones::pilot::{Pilot, Prey, Sense};
use contracts::scenario::map::Passage;
use geometry::space::Point;
use logic::Ledger;
use physics::heights::dice::Dice;

/// What a bot does with its targets.
#[derive(Debug, Clone)]
pub struct Wits {
    /// Who chooses them.
    pub seeker: Seeker,
    /// How it aims at them.
    pub aim: Aim,
}

/// A character in a run.
pub struct Being<'a> {
    /// Its place in the list of the characters.
    pub slot: &'a Slot<'a>,
    /// Which bot of its rotation it is now.
    pub member: &'a Member<'a>,
    /// Its body, and who leads it.
    pub figure: Figure<'a>,
    /// What it does with its targets, if it is a bot.
    pub wits: Option<Wits>,
    /// Its weapons.
    pub arms: Arms,
    /// When it changes them, if it is a bot.
    pub changer: Changer,
    /// How they help it to aim, if it is a player.
    pub help: Help,
    /// Whether it has chosen one of them.
    pub has_weapon: bool,
    /// How slow others have made it.
    pub slowness: Slowness,
    /// What turns its view, if it is a player.
    pub jolts: Jolts,
    /// Where something that the player shoots now would meet it (+0x5a0).
    pub meeting: Point,
    /// Whose turn it is in its rotation, if it has one.
    pub turns: Option<Turns>,
    /// Its lives.
    pub lives: Lives,
    /// Its health.
    pub health: Health,
    /// Whether each of the characters has taken some of its health in this life.
    pub attackers: Vec<bool>,
    /// How the shapes of its body move, in the order of [`Limbs`].
    pub hulls: [Lump; 4],
    /// How its other shapes move ([`Shells::rest`]), as long as it never got a profile, so that everything hits them too.
    pub spare: Option<[Lump; 4]>,
    /// Whom its abilities hit.
    pub swings: Swings,
    /// Where it was, if an ability can take it back.
    pub trails: Trails,
    /// How often it has killed.
    pub kills: u32,
    /// Where a teleporter takes it after a time.
    pub passage: Option<Passage>,
    /// From when on the player can come back by hand, while he is dead.
    pub again: Option<f64>,
    /// Whether it is gone for good, so that nobody leads it any more and it does not count as a bot of the run.
    pub is_gone: bool,
    /// Whether it is not in the run: The game has not made it yet (0x1410374f0), or has taken it out, which happens with the next timers after it is
    /// gone (0x141034ee0). Until then, everybody can still see and touch it.
    pub has_left: bool,
    /// Its own timers (+0x4d0 of the game).
    pub timers: Timers,
    /// Where its parts write these down.
    pub ledger: Ledger,
    /// What of it has changed since others have been told how it is.
    pub changes: Changes,
    /// The pieces of it that everything hits.
    flesh: Shells,
    /// Those that only projectiles hit.
    pub shells: Shells,
    /// What it has on its bones, if shots hit its model.
    pub skin: Skin,
    /// The names of the models of its weapons, by their places, or empty ones for those that never had any. There are none before the game has made what holds
    /// the weapons.
    pub looks: Vec<Option<&'a str>>,
    /// That of the weapon of which its animation has heard last, if that has one.
    pub heard: Option<&'a str>,
    /// The last model with bones that it had, whose mesh it still has while its own model is made of shapes.
    pub worn: Option<&'a Model>,
    /// What it leaves behind as it dies (+0xbc0 of the game).
    pub corpse: Corpse,
    /// Whether it has a model with an animation in one of its lives.
    pub dances: bool,
    /// Its chances.
    pub dice: Dice,
    /// How fast its time passes.
    pub pace: f64,
    /// What its own clock showed at the start of this frame, and what it does at the end. That adds up its frames, each of which has 32 bits (0x141075300 and 0x143051140).
    pub clock: [f64; 2],
    /// Which of the aim profiles were simple when it loaded its own.
    pub simple: Vec<bool>,
}

/// Returns the bot of a rotation whose turn it is, after one that had the character of the bot with a number, if there was one.
fn member<'a>(
    slot: &'a Slot<'a>,
    last: Option<usize>,
    turns: &mut Option<Turns>,
    dice: &mut Dice,
) -> &'a Member<'a> {
    let index = turns.as_mut().map_or(0, |turns| turns.next(dice));
    let heir = last.and_then(|last| slot.heirs.get(index)?.get(last));
    heir.unwrap_or(&slot.members[index])
}

impl<'a> Being<'a> {
    /// Returns the character with a number, which has not appeared yet. It writes the timers down in a list that it shares with all others.
    pub fn new(
        stage: &Stage<'a>,
        (index, slot): (usize, &'a Slot<'a>),
        seed: u64,
        [world, switch]: [&Ledger; 2],
    ) -> Self {
        let ledger = Ledger::new();
        let list = |clock: Clock| clock.list(0, &ledger);
        let shared = |clock: Clock| clock.list(index, world);
        let mut dice = Dice(seed);
        let mut turns = slot.cast.clone().map(Turns::new);
        let member = if slot.has_file {
            member(slot, None, &mut turns, &mut dice)
        } else {
            turns.iter_mut().for_each(Turns::skip);
            &slot.members[slot.members.len() - 1]
        };
        let brain = member.brain.as_ref();
        let mut mind = brain.map_or_else(
            || Mind::of_player(Hands::new(stage.first.clone())),
            |brain| {
                let names = (slot.names, slot.cast.is_some());
                let (nature, routes) = (brain.nature.clone(), stage.routes.clone());
                let mut pilot = Pilot::new(stage.rules.steering, nature, routes, names);
                pilot.write_to(list(Clock::Moves));
                Mind::of_bot(pilot)
            },
        );
        mind.write_recorder_to(switch.clone());
        let wits = brain.map(|brain| Wits {
            seeker: Seeker::new(
                stage.rules.choosing,
                list(Clock::Targets),
                stage.slots.len(),
            ),
            aim: Aim::new(
                stage.rules.aiming,
                member
                    .arsenal
                    .usual
                    .as_ref()
                    .unwrap_or(&brain.sight)
                    .clone(),
                [Clock::Aim, Clock::Settling].map(list),
            ),
        });
        let (mut attackers, mut looks, mut simple) = (Vec::new(), Vec::new(), Vec::new());
        attackers.resize(stage.slots.len(), false);
        looks.resize(member.looks.len(), None);
        simple.resize(stage.sights, false);
        let seed = dice.fine().to_bits();
        let health = Health::new(member.vigor, 0.0, [Clock::Health, Clock::Shield].map(list));
        let mut being = Self {
            slot,
            member,
            figure: Figure::new(&member.kind, mind, stage.beat, seed, ledger.clone()),
            wits,
            arms: Arms::new(
                stage.rules.arming,
                [&member.arsenal.arms, &member.arsenal.guns],
                ledger.clone(),
                &mut dice,
            ),
            changer: Changer::new(stage.rules.changing, ledger.clone()),
            help: Help::new(stage.rules.helping, shared(Clock::Help)),
            has_weapon: false,
            slowness: Slowness::default(),
            jolts: Jolts::default(),
            meeting: Point::default(),
            turns,
            lives: Lives::new(
                slot.lives,
                [Clock::Return, Clock::Place, Clock::Jumps].map(shared),
            ),
            health,
            attackers,
            hulls: [Lump::default(); 4],
            spare: (member.kind.gift != Gift::All).then(Default::default),
            swings: Swings::new(member.kind.skills.own(), stage.slots.len()),
            trails: Trails::new(&member.kind.skills, shared(Clock::Trail)),
            kills: 0,
            passage: None,
            again: None,
            is_gone: member.is_missing,
            has_left: brain.is_some(),
            timers: Timers::default(),
            ledger,
            changes: Changes::ALL,
            flesh: Shells::flesh(),
            shells: Shells::default(),
            skin: Skin::new(),
            looks,
            heard: None,
            worn: None,
            corpse: Corpse::default(),
            dances: slot.members.iter().any(Member::dances),
            dice,
            pace: 1.0,
            clock: [0.0; 2],
            simple,
        };
        being.wear();
        if slot.is_refitted && member.kind.gift == Gift::All {
            being.refit();
        }
        being
    }

    /// Gets its shapes and its model by its first profile. A bot gets that before the game hides it (0x141034450, offset 1333 of the Blueprint
    /// `FPSCharacter`), and the player after that, as the game loads the scenario into the open level (0x14106d8b0).
    fn wear(&mut self) {
        if self.member.kind.gift != Gift::Nothing {
            self.lay();
        }
        self.dress(self.wits.is_none(), false);
    }

    /// Gets its profile a second time as its controller takes it, if it is a bot that has one (`ReceivePossessed` of the Blueprint `FPSCharacter`, 0x142be3c60
    /// and 0x14106f850). Its bodies get the size of its own model by that, and its health one more pause. It has no weapons and abilities yet.
    pub fn be_led(&mut self) {
        if self.wits.is_some() && self.member.kind.gift == Gift::All {
            self.lay();
            self.dress(true, false);
            self.health.turn_into(self.member.vigor, 0.0);
        }
    }

    /// Tells whether it has had its first profile already as the game looks up its rotation, so that it gets that once more (0x141032a70 and 0x1410322c0).
    pub fn begins_twice(&self) -> bool {
        self.turns.is_some() && self.slot.has_file
    }

    /// Tells whether it cannot move through the capsules of others, and whether it cannot move through their shapes and models either. It only learns the
    /// latter from a profile (0x1410717e0).
    pub fn meets(&self) -> [bool; 2] {
        let is_solid = !self.member.room.is_loose;
        [is_solid, is_solid && self.member.kind.gift == Gift::All]
    }

    /// Has another size and another speed of its time from now on, in a game with frames of this length, and tells whether the size is a new
    /// one (0x14136c7a0 and 0x14136c840).
    pub fn adapt(&mut self, scale: [f64; 2], pace: f64, beat: f64) -> bool {
        if pace != self.pace {
            self.pace = pace;
            self.keep_time(beat);
        }
        self.figure.resize(scale)
    }

    /// Has a game with frames of this length from now on.
    pub fn keep_time(&mut self, beat: f64) {
        self.figure.keep_time(beat * self.pace);
    }

    /// Lets its time pass by a frame of this length, after one that was as long.
    pub fn grow_older(&mut self, beat: f64) {
        let [_, start] = self.clock;
        self.clock = [start, start + single(beat * single(self.pace))];
    }

    /// Becomes the next bot of its rotation, if it has one, and returns the damage that it does to itself by that, if it does. It gets its own
    /// time and that of the game, and a list for the abilities that it had. If the scenario lacks something of that bot, it is gone (0x14102ad60).
    pub fn turn_over(&mut self, times: [f64; 2], relics: &Ledger) -> Option<f64> {
        self.turns.as_ref()?;
        self.member = member(
            self.slot,
            Some(self.member.whose),
            &mut self.turns,
            &mut self.dice,
        );
        self.is_gone |= self.member.is_missing;
        self.load(times, relics, true)
    }

    /// Gets its profile once more at the start of a run, if it is a bot of a rotation. The game makes its character with that as soon as it knows whose
    /// turn it is. Then it finds a character that is there already, and gives it the same profile (0x1410322c0, 0x141032a70 and 0x14102ad60). Its
    /// controller has not asked for the time between two tries of its abilities by then. One without a profile only loses the collision of the shapes that
    /// are not those of a cylinder (0x141071190).
    pub fn load_again(&mut self, relics: &Ledger) {
        if self.turns.is_none() {
            return;
        }
        if self.member.keeps {
            self.spare = None;
            let scale = self.figure.scale();
            self.changes.add(Changes::PIECES);
            self.flesh.renew(scale);
            self.shells.renew(scale);
        } else {
            self.load([0.0; 2], relics, false);
            self.figure.settle_skills();
        }
    }

    /// Gets what its profile says, and returns the damage that it does to itself by that, if it does (0x14106f7a0 and 0x1410717e0). It gets its own time
    /// and that of the game, and learns whether its controller begins the time between two tries of its abilities first. Those that it had are still
    /// there until timers run that it writes down in a list (0x141052e30 and 0x142a09d50). Without a profile, only its controller is another one.
    fn load(&mut self, [now, time]: [f64; 2], relics: &Ledger, tries: bool) -> Option<f64> {
        if self.member.keeps {
            self.figure.change_leader(&self.member.kind);
            self.figure.plan_tries(now);
            return None;
        }
        self.spare = None;
        for skill in self.figure.own_skills() {
            relics.set(skill, time + SIMULATION.arena_lives.relics);
        }
        self.figure.turn_into(&self.member.kind, now);
        if tries {
            self.figure.plan_tries(now);
        }
        let skills = self.figure.own_skills();
        self.trails
            .add(&self.member.kind.skills, skills.start, time);
        self.swings.add(skills, self.attackers.len());
        let arsenal = &self.member.arsenal;
        self.arms
            .turn_into([&arsenal.arms, &arsenal.guns], now, &mut self.dice);
        self.figure.load_guns(self.arms.guns());
        self.lay();
        self.learn_looks();
        self.dress(self.figure.is_hidden(), self.hears_load());
        self.health.turn_into(self.member.vigor, now)
    }

    /// Tells whether it is a bot that uses its weapons itself, and not a recording (0x14102a1b0).
    pub fn uses_weapons(&self) -> bool {
        self.member.arsenal.uses_weapons && !self.figure.mind.deck().fights()
    }

    /// Tells whether nothing keeps it from pulling its trigger (0x14107e6f0).
    pub fn can_fire(&self) -> bool {
        self.health.is_alive() && !self.figure.is_unarmed()
    }

    /// Returns the number of its target, if it has one.
    pub fn target(&self) -> Option<usize> {
        self.wits.as_ref().and_then(|wits| wits.seeker.target)
    }

    /// Tells whether it still waits until something hurts it.
    pub fn waits(&self) -> bool {
        matches!(&self.figure.mind, Mind::Pilot(pilot) if pilot.waits())
    }

    /// Tells whether it follows its waypoints whether it has a target or not.
    pub fn leads(&self) -> bool {
        matches!(&self.figure.mind, Mind::Pilot(pilot) if pilot.leads())
    }

    /// Returns how high its body without its head is now, and with it. The latter counts how it crouches also if it is too wide for that
    /// (0x141069620).
    fn heights(&self) -> [f64; 2] {
        let [_, trunk] = self.figure.size();
        let head = self
            .member
            .build
            .head
            .map_or(0.0, |head| 2.0 * head.radius + head.gap);
        [
            trunk,
            self.member.kind.sizes.trunk * self.figure.share() + head,
        ]
    }

    /// Returns half of the height that has to be free where it appears, which counts how it crouches also if it is too wide for that (0x14106e520
    /// and 0x141064600).
    pub fn half_room(&self) -> f64 {
        let [_, height] = self.heights();
        height.max(self.member.room.width) / 2.0
    }

    /// Returns how far what holds its eyes is lifted against its body, because its player sways after he has landed (+0x950 of the character, on
    /// which the camera in its eyes hangs, 0x14105d270).
    pub fn sway(&self) -> f64 {
        self.jolts.lift(&self.member.traits.sway)
    }

    /// Returns how far its eyes are from where they are while its player does not sway.
    pub fn lift(&self) -> Point {
        self.figure.lifted(self.sway())
    }

    /// Returns where the camera in its eyes is (+0x960 of the character).
    pub fn brow(&self) -> Point {
        self.figure.eyes() + self.lift()
    }

    /// Returns the end of a line of aim at it. The place of its head has its size, while its height is the one that is written for it
    /// (0x141069740 and 0x141069620).
    pub fn end(&self) -> End {
        let [trunk, height] = self.heights();
        let up = self
            .member
            .build
            .head
            .map_or(0.0, |head| trunk / 2.0 + head.gap + head.radius);
        let ([_, tall], body) = (self.figure.scale(), self.figure.trunk());
        let parts = [
            body,
            body + self.figure.tilted(Point::new(0.0, 0.0, up * tall)),
        ];
        let middle = self.figure.middle();
        End {
            middle,
            speed: self.figure.speed(),
            camera: self.brow(),
            parts: self.figure.fitted().map_or([middle; 2], |_| parts),
            height,
        }
    }

    /// Returns how all of its shapes move that stop others.
    fn lumps(&mut self) -> impl Iterator<Item = &mut Lump> {
        self.changes.add(Changes::HULLS);
        self.hulls.iter_mut().chain(self.spare.iter_mut().flatten())
    }

    /// Lets the physics move all of its bodies in a frame of the game with a length, each with a way of its own (0x142e748f0 and 0x142e9ea40).
    pub fn settle(&mut self, frame: f64) {
        self.hear_put();
        let (middle, turn) = (self.figure.middle(), self.figure.turn());
        self.lumps()
            .for_each(|hull| hull.step((middle, turn), frame));
        self.skin.settle(frame);
        self.figure.settle(frame);
    }

    /// Lets its shapes and its model know if something has put its body somewhere, because that puts them too, as they were then (0x142b9e7b0).
    pub(super) fn hear_put(&mut self) {
        if let Some(pose) = self.figure.hear_put() {
            self.lumps().for_each(|hull| hull.jump(pose));
            self.skin.jump(pose);
        }
    }

    /// Gives its shapes their first bodies, meshes, places and sizes for the profile that it has now, also if that is the same one again (0x141071190,
    /// 0x141402070, 0x141073510 and 0x141072490).
    fn lay(&mut self) {
        let (build, share) = (&self.member.build, self.figure.fitted());
        let size = (self.figure.scale(), self.figure.follows_all());
        self.changes.add(Changes::ALL);
        self.flesh.renew(size.0);
        self.refit();
        self.shells.renew(size.0);
        self.shells.fit(&build.husk, share, size, true);
    }

    /// Puts the model on its shapes and sets their sizes (0x141402070, 0x141073510 and 0x141072490). As a run begins, the game does only that with the player
    /// if the scenario has `DisableCharacterSkinOverrides` (0x1411df0b0).
    fn refit(&mut self) {
        let (build, share) = (&self.member.build, self.figure.fitted());
        let size = (self.figure.scale(), self.figure.follows_all());
        self.changes.add(Changes::ALL);
        self.flesh.lay(&build.flesh, size);
        for (hull, core) in self.hulls.iter_mut().zip(self.flesh.cores(&build.flesh)) {
            hull.core = core;
        }
        for (hull, core) in self
            .spare
            .iter_mut()
            .flatten()
            .zip(self.flesh.spare_cores(&build.flesh))
        {
            hull.core = core;
        }
        self.flesh.fit(&build.flesh, share, size, false);
    }

    /// Fits its shapes to how it crouches now (0x141073510 and 0x141072490) and to its size, unless they fit since others saw it last, and its model to where it is.
    pub fn fit(&mut self, last: Option<&Outline>) {
        self.hear_put();
        let (build, share) = (&self.member.build, self.figure.fitted());
        let size = (self.figure.scale(), self.figure.follows_all());
        if !last.is_some_and(|last| self.is_sized(last)) {
            self.changes.add(Changes::PIECES);
            self.flesh.fit(&build.flesh, share, size, false);
            self.shells.fit(&build.husk, share, size, true);
        }
        let ([_, high], _) = size;
        for (hull, lift) in self.hulls.iter_mut().zip(self.flesh.lifts(&build.flesh)) {
            if hull.lift.total_cmp(&(lift * high)).is_ne() {
                hull.lift = lift * high;
                self.changes.add(Changes::HULLS);
            }
        }
        for (hull, lift) in self
            .spare
            .iter_mut()
            .flatten()
            .zip(self.flesh.spare_lifts())
        {
            hull.lift = lift * high;
        }
        self.hang();
    }

    /// Returns the pieces that shots and zones hit, as it crouches at this moment.
    fn pieces(&self) -> Shells {
        let figure = &self.figure;
        let mut pieces = self.flesh;
        pieces.fit(
            &self.member.build.flesh,
            figure.fitted(),
            (figure.scale(), figure.follows_all()),
            false,
        );
        pieces
    }

    /// Returns the shapes that these are.
    fn flesh(&self) -> Limbs {
        let (figure, flesh) = (&self.figure, &self.member.build.flesh);
        self.hung(
            self.pieces()
                .limbs(flesh, figure.middle(), figure.mind.front(), figure.scale()),
            figure.scale(),
        )
    }

    /// Returns those shapes of some pieces that only a character has that never got a profile.
    fn spares(&self, pieces: &Shells, husk: &Husk) -> Limbs {
        let figure = &self.figure;
        self.hung(
            pieces.rest(husk, figure.middle(), figure.mind.front(), figure.scale()),
            figure.scale(),
        )
    }

    /// Returns what others can know about these, if it has any, in the place of what they knew before.
    pub(super) fn rest(&self, last: Option<Box<Spare>>) -> Option<Box<Spare>> {
        let (mut rest, hulls) = last.zip(self.spare.as_ref())?;
        *rest = if self.figure.is_hidden() {
            Spare::default()
        } else {
            let build = &self.member.build;
            let limbs = self.spares(&self.pieces(), &build.flesh);
            Spare {
                limbs,
                husk: self.spares(&self.shells, &build.husk),
                lumps: self.moving(&limbs, hulls),
            }
        };
        Some(rest)
    }

    /// Returns how shapes of it stop others, by what the physics knows about each.
    fn moving(&self, limbs: &Limbs, hulls: &[Lump; 4]) -> [Option<Blocker>; 4] {
        let figure = &self.figure;
        let (pose, speed) = ((figure.middle(), figure.turn()), figure.speed());
        std::array::from_fn(|index| {
            let limb = limbs[index].as_ref()?;
            Some(hulls[index].body(&limb.part, pose).moving(speed))
        })
    }

    /// Returns the shapes of an upright body of its written size as they are on its own one.
    fn hung(&self, limbs: Limbs, scale: [f64; 2]) -> Limbs {
        let middle = self.figure.middle();
        let limbs = resized(limbs, middle, scale);
        if self.figure.is_aslant() {
            return tilted(limbs, middle, |away| self.figure.tilted(away));
        }
        limbs
    }

    /// Returns what its shapes depend on.
    fn outline(&self) -> Outline {
        let figure = &self.figure;
        Outline {
            whose: std::ptr::from_ref(self.member).addr(),
            is_there: !figure.is_hidden() && self.member.model.is_none(),
            follows_all: figure.follows_all(),
            middle: figure.middle(),
            front: figure.mind.front(),
            lean: figure.lean(),
            scale: figure.scale(),
            share: figure.fitted(),
        }
    }

    /// Returns its shapes that everything hits, and those that only projectiles hit. If shots hit its model, they are not there (0x141071190).
    fn shapes(&self) -> [Limbs; 2] {
        let figure = &self.figure;
        if figure.is_hidden() || self.member.model.is_some() {
            return [[None; 4]; 2];
        }
        let scale = figure.scale();
        let husk = self.shells.limbs(
            &self.member.build.husk,
            figure.middle(),
            figure.mind.front(),
            scale,
        );
        [self.flesh(), self.hung(husk, scale)]
    }

    /// Tells whether its shapes still are as they were with an outline.
    fn is_like(&self, last: &Outline) -> bool {
        let figure = &self.figure;
        last.middle == figure.middle()
            && last.front == figure.mind.front()
            && last.lean == figure.lean()
            && last.is_there == (!figure.is_hidden() && self.member.model.is_none())
            && self.is_sized(last)
    }

    /// Tells whether its pieces still have the sizes that they had with an outline.
    fn is_sized(&self, last: &Outline) -> bool {
        let figure = &self.figure;
        last.whose == std::ptr::from_ref(self.member).addr()
            && last.follows_all == figure.follows_all()
            && last.scale == figure.scale()
            && last.share == figure.fitted()
            && !self.changes.has(Changes::PIECES)
    }

    /// Returns what others can know about it.
    pub fn seen(&self) -> Seen {
        let mut seen = Seen::new(self.end(), self.figure.capsule());
        self.show(&mut seen);
        seen
    }

    /// Lets others know how it is now, instead of what they knew last. Its shapes only change if something has changed on which they depend.
    pub fn show(&self, seen: &mut Seen) {
        let figure = &self.figure;
        let is_like = seen.outline.as_ref().is_some_and(|last| self.is_like(last));
        if !is_like {
            seen.outline = Some(self.outline());
            [seen.limbs, seen.husk] = self.shapes();
            seen.around.set(None);
        }
        seen.end = self.end();
        seen.view = figure.mind.view();
        seen.team = self.slot.team;
        seen.lives = self.health.is_alive();
        seen.health = self.health.left / self.member.vigor.most;
        seen.is_hidden = figure.is_hidden();
        seen.is_gone = self.has_left;
        seen.is_targetable = self
            .member
            .brain
            .as_ref()
            .is_none_or(|brain| !brain.is_untargetable);
        seen.needs_head = self.member.needs_head;
        seen.stands = figure.stands();
        [_, seen.aside] = figure.mind.held().ways;
        seen.capsule = figure.capsule();
        seen.blocker = figure.blocker().filter(|_| !self.member.room.is_loose);
        let pace = Some(figure.speed());
        if !is_like || self.changes.has(Changes::HULLS) || seen.pace != pace {
            seen.lumps = self.moving(&seen.limbs, &self.hulls);
            seen.pace = pace;
        }
    }

    /// Returns with which of its parts it touches the objects of a map, after what others knew about it last.
    pub fn touch(&self, index: usize, seen: &Seen) -> Touch<'_> {
        let figure = &self.figure;
        let parts = (!figure.is_hidden()).then(|| {
            let mut parts: [Option<Part>; PARTS] = [None; PARTS];
            parts[0] = Some(figure.body().into());
            if self.member.model.is_some() {
                return parts;
            }
            let same = seen.outline.as_ref().filter(|last| self.is_like(last));
            for (part, limb) in parts[1..]
                .iter_mut()
                .zip(same.map_or_else(|| self.flesh(), |_| seen.limbs))
            {
                *part = limb.map(|limb| limb.part);
            }
            parts
        });
        Touch {
            index,
            parts,
            rest: self.spare.map(|_| {
                let is_there = !figure.is_hidden();
                if is_there {
                    self.spares(&self.pieces(), &self.member.build.flesh)
                } else {
                    Default::default()
                }
            }),
            pieces: self.feelers(),
            middle: figure.middle(),
            gravity: figure.gravity(),
            is_player: self.wits.is_none(),
        }
    }

    /// Returns what its controller knows in a frame. It sees the player or not, and may have a target.
    pub fn sense(&self, sees: bool, target: Option<&Seen>, frame: f64) -> Sense {
        let (figure, traits) = (&self.figure, &self.member.traits);
        let (bonds, middle) = (figure.bonds(), figure.middle());
        Sense {
            middle,
            camera: figure.camera(),
            feet: self.member.kind.sizes.feet,
            is_alive: self.health.is_alive(),
            stands: figure.stands(),
            speed_square: figure.speed_square(),
            own_speed: f64::from(figure.own_speed() as f32),
            width: self.member.room.width,
            jets: traits.jets,
            climbs_by_key: traits.climbs_by_key,
            cannot_turn: bonds.cannot_turn,
            keeps_keys: bonds.keeps_keys,
            keeps_aside: bonds.keeps_aside,
            target: target.map(|target| Prey {
                away: (target.end.middle - middle).length(),
                aside: target.aside,
            }),
            sees,
            frame,
            is_lost: false,
            is_found: false,
        }
    }

    /// Returns what it needs to know to aim at its target at a time of its own and one of the game.
    pub fn eyes(
        &self,
        all: &[Seen],
        (index, locks_head): (usize, bool),
        [now, time]: [f64; 2],
    ) -> Eyes {
        let figure = &self.figure;
        let target = self.target().map(|target| &all[target]);
        let [yaw, pitch, _] = figure.camera();
        Eyes {
            own: self.end(),
            camera: [yaw, pitch],
            target: target.map(|target| target.end),
            locks_head,
            is_alive: self.health.is_alive(),
            is_foe: target.is_some_and(|target| !all[index].is_mate(target)),
            is_held: figure.bonds().cannot_turn,
            is_led: figure.mind.deck().turns(),
            uses_weapons: self.uses_weapons(),
            can_fire: self.can_fire(),
            has_weapon: self.has_weapon,
            spread: self.arms.spread(),
            now,
            time,
        }
    }
}
