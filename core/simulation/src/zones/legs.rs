//! Bots that walk to the sides, ahead and back by rules in a file (docs/logic.md, docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::acts::Axis;
use super::clearing::Clearing;
use super::gait::Leftover;
use super::lean::Lean;
use super::marks::see;
use crate::SIMULATION;
use contracts::scenario::profiles::Half;
use geometry::space::Point;
use logic::beats::Since;
use logic::{Ledger, Memory, Program, Rule, single};
use physics::heights::dice::Dice;
use physics::obstacles::{Capsule, Obstacles};
use serde::Deserialize;
use std::mem;

/// The rules by which bots of a game walk, and the names in them that the simulation uses.
#[derive(Debug, Deserialize)]
#[serde(try_from = "Program")]
pub struct Walking {
    /// All rules.
    program: Program,
    /// What a new bot does, one after the other.
    begin: [Rule; 3],
    /// That it lives, once it has looked around for the first time. Until then, no direction delays another one (`Add Movement Dodge Cooldowns` 7963, `InitLMP` 73614, and 5495
    /// and 5544 in `AB_M_BOT`).
    lives_on: [Rule; 1],
    /// What is left of the walk of a bot that becomes one without a movement of its own.
    stays: Rule,
    /// What a bot forgets in a new life for which it reads no settings (`Reset Bot Variables` 352 to 1260 in `AB_M_BOT`).
    reset: Rule,
    /// What a bot does that takes another movement profile, one after the other.
    change: [Rule; 3],
    /// How it looks around, one after the other: to the left, to the right, back and ahead, and what it does with a recorded direction then.
    looks: [Rule; 5],
    /// What the bot does some time after something else, before the timers of a frame run.
    delays: [Rule; DELAYS.len()],
    /// How it begins the delays after which it can turn away from the same side again, and how the rules tell that this comes once all is done that its new direction leads to (`Delay` 6681 after
    /// `UpdateNextMovementLR` 6667 in `AB_M_BOT`).
    waits: ([Rule; WAITS.len()], [usize; WAITS.len()]),
    /// What the timers of the bot do.
    timers: [Rule; TIMERS.len()],
    /// What a bot does that an event turns around between the two sides, and between ahead and back.
    switches: [Rule; 2],
    /// Where it says that the bot does not look for anything.
    is_blind: usize,
    /// Where that is which a bot without a movement of its own takes from its file, in the order of [`Leftover`].
    leftover: [usize; 5],
    /// Where it says that the bot ends its way before it takes another direction with another movement profile.
    finishes: usize,
    /// Where it says that the bot keeps its distance from the player, and does not look for walls ahead and back.
    keeps_distance: usize,
    /// Where it says how far from its middle the bot begins to look: to the sides, and ahead and back.
    marks: [usize; 2],
    /// Where it says how far it looks: to the left, to the right, ahead and back.
    sights: [usize; 4],
    /// Where it says which multiple of these ways from its middle that is, or 0 if it does not depend on them.
    share: usize,
    /// Where the way to the player is.
    player: usize,
    /// Where the ways to walls are: to the left, to the right, ahead and back.
    ways: [usize; 4],
    /// What the bot does with each axis after another one took a new direction.
    cools: [Rule; 2],
    /// Where the time is by which this delays it.
    asked: usize,
    /// Where the time is by which it delays the others.
    cooldown: usize,
    /// How the rules tell that an axis does so.
    cooled: [usize; 2],
    /// How it takes the direction of a blink on each axis.
    steer: [Rule; 2],
    /// Where that direction is: to the right and ahead.
    steered: [usize; 2],
    /// Where it says whether walls are close: to the left, to the right, ahead and back.
    close: [usize; 4],
    /// Where its next directions are: to the sides, which is less than 0 for left, and to the ends, which is less than 0 for
    /// back.
    directions: [usize; 2],
    /// Where the settings of a movement profile are.
    profile: [usize; PROFILE.len()],
    /// Where that is which a bot knows over all its lives.
    kept: [usize; KEPT.len()],
    /// What ends with a life, and what goes on while the bot is dead.
    lives: [Rule; 2],
    /// Where that is on which the next direction of each axis depends besides chance, time and walls: its direction, whether that has to change, which tries came first the last
    /// time, and whether it pauses.
    chains: [[usize; 5]; 2],
    /// Where the direction is that comes after a pause: to the sides, and ahead or back.
    nexts: [usize; 2],
    /// Where it says that each of its timers is active, in the order of [`TIMERS`].
    active: [usize; TIMERS.len()],
}

impl TryFrom<Program> for Walking {
    type Error = String;

    fn try_from(program: Program) -> Result<Self, String> {
        let place = |name: &str| program.place(name);
        let mut profile = [0; PROFILE.len()];
        for (setting, name) in profile.iter_mut().zip(PROFILE) {
            *setting = place(name)?;
        }
        let mut kept = [0; KEPT.len()];
        for (value, name) in kept.iter_mut().zip(KEPT) {
            *value = place(name)?;
        }
        let mut waits = [0; WAITS.len()];
        for (wait, (_, name)) in waits.iter_mut().zip(WAITS) {
            *wait = program.tell(name)?;
        }
        Ok(Self {
            begin: rules(&program, ["begin", "choose_ends", "choose_sides"])?,
            lives_on: rules(&program, ["live"])?,
            stays: program.rule("stay")?,
            reset: program.rule("reset")?,
            change: rules(&program, ["change", "change_ends", "change_sides"])?,
            looks: rules(
                &program,
                [
                    "look_left",
                    "look_right",
                    "look_behind",
                    "look_before",
                    "adjust",
                ],
            )?,
            delays: rules(&program, DELAYS)?,
            waits: (rules(&program, WAITS.map(|(rule, _)| rule))?, waits),
            timers: rules(&program, TIMERS)?,
            switches: rules(&program, ["switch_sides", "switch_ends"])?,
            is_blind: place("is_blind")?,
            leftover: [
                place("draws_from_rest")?,
                place("cools")?,
                place("cooldown.min")?,
                place("cooldown.max")?,
                place("joins")?,
            ],
            finishes: place("finishes")?,
            keeps_distance: place("keeps_distance")?,
            marks: [place("sides.mark")?, place("ends.mark")?],
            sights: [
                place("left.sight")?,
                place("right.sight")?,
                place("ahead.sight")?,
                place("back.sight")?,
            ],
            share: place("sight.share")?,
            player: place("player.way")?,
            ways: [
                place("left.way")?,
                place("right.way")?,
                place("ahead.way")?,
                place("back.way")?,
            ],
            cools: rules(&program, ["cool_sides", "cool_ends"])?,
            asked: place("cooldown.asked")?,
            cooldown: place("cooldown")?,
            cooled: [program.tell("sides_cool")?, program.tell("ends_cool")?],
            steer: rules(&program, ["steer_sides", "steer_ends"])?,
            steered: [place("steer.sides")?, place("steer.ends")?],
            close: [
                place("left.is_close")?,
                place("right.is_close")?,
                place("ahead.is_close")?,
                place("back.is_close")?,
            ],
            directions: [place("sides")?, place("ends")?],
            profile,
            kept,
            lives: [program.rule("die")?, program.rule("rest")?],
            chains: [
                [
                    place("sides")?,
                    place("sides.must_change")?,
                    place("sides.first_try")?,
                    place("sides.second_try")?,
                    place("sides.is_pausing")?,
                ],
                [
                    place("ends")?,
                    place("ends.must_change")?,
                    place("ends.first_try")?,
                    place("ends.first_try")?,
                    place("ends.is_pausing")?,
                ],
            ],
            nexts: [place("sides.next")?, place("ends.next")?],
            active: [
                place("sides.runs")?,
                place("ends.runs")?,
                place("sides.is_pausing")?,
                place("ends.is_pausing")?,
            ],
            program,
        })
    }
}

/// How many states an axis can be in: three directions, each with four things that are so or not.
const STATES: usize = 48;

/// Returns the number of the state of an axis, for which a memory says at these places what that depends on.
fn state(memory: &Memory, [way, others @ ..]: [usize; 5]) -> usize {
    let way = memory.get(way);
    let way = usize::from(way >= 0.0) + usize::from(way > 0.0);
    others.iter().fold(way, |state, place| {
        2 * state + usize::from(memory.get(*place) != 0.0)
    })
}

/// Finds rules by their names.
pub(super) fn rules<const COUNT: usize>(
    program: &Program,
    names: [&str; COUNT],
) -> Result<[Rule; COUNT], String> {
    let first = program.rule(names[0])?;
    let mut all = [first; COUNT];
    for (rule, name) in all.iter_mut().zip(names) {
        *rule = program.rule(name)?;
    }
    Ok(all)
}

/// Something that a bot does in several steps, after each of which other axes of its movement may answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// It takes its first directions.
    Begin,
    /// It counts as alive, after it has looked around for the first time.
    Live,
    /// It takes another movement profile.
    Change,
    /// It looks around.
    Look,
    /// It goes on in the direction of a blink.
    Steer,
}

/// The names of what a bot does some time after something else, before the timers of a frame run (`Delay` in `AB_M_BOT`).
const DELAYS: [&str; 12] = [
    "turn_from_left",
    "free_left",
    "turn_from_right",
    "free_right",
    "turn_from_back",
    "free_back",
    "turn_from_ahead",
    "free_ahead",
    "free_switch_left",
    "free_switch_right",
    "free_switch_ahead",
    "free_switch_back",
];

/// The names of the rules that begin a delay after a turn, each with that of what tells that it is time for that.
const WAITS: [(&str, &str); 8] = [
    ("wait_left", "waits_left"),
    ("wait_right", "waits_right"),
    ("wait_back", "waits_back"),
    ("wait_ahead", "waits_ahead"),
    ("wait_switch_left", "waits_switch_left"),
    ("wait_switch_right", "waits_switch_right"),
    ("wait_switch_ahead", "waits_switch_ahead"),
    ("wait_switch_back", "waits_switch_back"),
];

/// The names of what its timers do.
const TIMERS: [&str; 4] = [
    "sides_time_is_over",
    "ends_time_is_over",
    "sides_pause_is_over",
    "ends_pause_is_over",
];

/// The names of the settings that a movement profile has.
pub const PROFILE: [&str; 21] = [
    "alternates",
    "sides.is_forced",
    "sides.pause.chance",
    "sides.pause.min",
    "sides.pause.max",
    "ends.is_forced",
    "ends.pause.chance",
    "ends.pause.min",
    "ends.pause.max",
    "left.weight",
    "left.time.min",
    "left.time.max",
    "right.weight",
    "right.time.min",
    "right.time.max",
    "ahead.weight",
    "ahead.time.min",
    "ahead.time.max",
    "back.weight",
    "back.time.min",
    "back.time.max",
];

/// The names of what a bot knows over all its lives: how likely its next directions are because of walls, and which try came first
/// (`Reset Bot Variables` in `AB_M_BOT`).
const KEPT: [&str; 7] = [
    "left.factor",
    "right.factor",
    "ahead.factor",
    "back.factor",
    "sides.first_try",
    "sides.second_try",
    "ends.first_try",
];

impl Walking {
    /// Returns the value that a name in the rules has at first. A name that they do not have is a mistake in their file.
    pub fn value(&self, name: &str) -> f64 {
        let place = self.program.place(name);
        let place = place.unwrap_or_else(|error| panic!("{error}"));
        self.program.memory().get(place)
    }

    /// Returns the legs of a bot with these settings, each with its name in the rules. A name that they do not have is a
    /// mistake in their file.
    pub fn legs(&'static self, settings: &[(&str, f64)]) -> Legs {
        let mut memory = self.program.memory();
        for (name, value) in settings {
            let place = self.program.place(name);
            memory.set(place.unwrap_or_else(|error| panic!("{error}")), *value);
        }
        memory.keep_time(SIMULATION.play.beat);
        Legs {
            walking: self,
            memory,
            looked: None,
            seen: [SIMULATION.zones.endless; 4],
            clearing: Clearing::default(),
            has_begun: false,
            cooled: None,
            turned: None,
        }
    }
}

/// From where a bot looks, and which way is ahead of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stand {
    /// The middle of the part of its body that looks.
    pub middle: Point,
    /// The directions ahead and to the right.
    pub front: [[f64; 2]; 2],
    /// How far it looks up or down.
    pub(crate) lean: Lean,
    /// How far its body is from the player now.
    pub player: f64,
    /// The body of the player, if that is a wall for it.
    pub guest: Option<Capsule>,
}

/// Returns how far the middle of a bot is from that of the player, in numbers of 32 bits (`EnvironmentCheck` 67489 to 67609 in `AB_M_BOT`, 0x1431ae2c9 to 0x1431ae2f0).
pub fn apart(bot: Point, player: Point) -> f64 {
    let ([x, y, z], [aside, along, up]) = (bot.axes(), player.axes());
    let way = |from: f64, to: f64| from as f32 - to as f32;
    let [x, y, z] = [way(x, aside), way(y, along), way(z, up)];
    f64::from((y * y + x * x + z * z).sqrt())
}

impl Stand {
    /// Returns that of a bot that stands upright, looks along the x axis and does not collide with the player, who is so far away.
    pub fn upright(middle: Point, player: f64) -> Self {
        Self {
            middle,
            front: [[1.0, 0.0], [0.0, 1.0]],
            lean: Lean::default(),
            player,
            guest: None,
        }
    }
}

/// How a bot walks.
#[derive(Debug, Clone)]
pub struct Legs {
    /// The rules for that.
    walking: &'static Walking,
    /// What these know about it.
    memory: Memory,
    /// From where and in which directions it looked for walls.
    looked: Option<(Point, [[f64; 2]; 2])>,
    /// How far the walls are from there: to the left, to the right, ahead and back.
    seen: [f64; 4],
    /// The last box around it that it knows about.
    clearing: Clearing,
    /// Whether it has taken its first directions.
    has_begun: bool,
    /// The axis that has just taken a new direction, with the time by which that delays the others.
    pub cooled: Option<(Axis, f64)>,
    /// The number of the delay that begins once all is done that its last turn has led to.
    pub(super) turned: Option<usize>,
}

impl Legs {
    /// Takes over what the bot knows from its last life. A pause between two directions goes on, and until it is over the bot takes no
    /// other direction (`Swap Pause LR Timer Finished` in `AB_M_BOT`, 54738). So the time of an old direction goes on beside it, but else the first choice of the new life ends that. The delays that have begun since its death go on too: `Reset Bot Variables` only
    /// opens what they lock (1092 and 1176), so the same one does not begin again before (0x142a14cf0).
    pub fn keep(&mut self, last: &Self) {
        for place in &self.walking.kept {
            self.memory.set(*place, last.memory.get(*place));
        }
        for place in &self.walking.nexts {
            self.memory.set(*place, last.memory.get(*place));
        }
        for (rule, place) in self.walking.timers.iter().zip(self.walking.active) {
            self.memory.take(&last.memory, place, *rule);
        }
        self.memory.take_delays(&last.memory, &self.walking.delays);
    }

    /// Returns what is left of its walk if the bot comes back as one without a movement of its own. The timers that have begun since its death each decide once more by the old
    /// settings, and nothing begins a new time or looks around (`UpdateNextMovementTimeLR` 2655 and `UpdateNextMovementTimeFB` 2999 in `AB_M_BOT`). Only how it
    /// chooses after a rest, and how one axis delays the other, depends on its new file.
    pub fn left(&self, leftover: Leftover, now: f64, dice: &mut Dice) -> Self {
        let mut left = Self {
            looked: None,
            has_begun: true,
            cooled: None,
            ..self.clone()
        };
        left.memory.set(self.walking.is_blind, 1.0);
        let Leftover {
            draws_from_rest,
            cools,
            cooldown,
            joins,
        } = leftover;
        let is = |value: bool| f64::from(u8::from(value));
        let values = [
            is(draws_from_rest),
            is(cools),
            cooldown.min,
            cooldown.max,
            is(joins),
        ];
        for (place, value) in self.walking.leftover.into_iter().zip(values) {
            left.memory.set(place, value);
        }
        left.run(self.walking.stays, now, dice);
        left
    }

    /// Returns it for a life that begins without any settings, so that only timers lead it on that have begun since its death (`Load Bot Config` 34 in `AB_M_BOT`).
    pub fn revived(&self, now: f64, dice: &mut Dice) -> Self {
        let mut legs = Self {
            looked: None,
            has_begun: true,
            cooled: None,
            ..self.clone()
        };
        legs.run(self.walking.reset, now, dice);
        legs
    }

    /// Ends what a death ends (`Disable Bot` 636 in `AB_M_BOT`).
    pub fn die(&mut self, now: f64, dice: &mut Dice) {
        self.run(self.walking.lives[0], now, dice);
    }

    /// Goes on with the timers that have begun since it died.
    pub fn rest(&mut self, now: f64, dice: &mut Dice) {
        self.run(self.walking.lives[1], now, dice);
    }

    /// Returns when it is time for something next.
    pub fn next(&self) -> f64 {
        self.memory.next()
    }

    /// Lets the times begin anew after a time.
    pub fn pass(&mut self, time: f64) {
        self.memory.pass(time);
    }

    /// Takes the settings of another movement profile.
    pub fn change(&mut self, other: &Self) {
        for place in &self.walking.profile {
            self.memory.set(*place, other.memory.get(*place));
        }
    }

    /// Tells whether it ends its way before it takes another direction with another movement profile (`Finish Dodge Before Swap?`).
    pub fn finishes(&self) -> bool {
        self.memory.get(self.walking.finishes) != 0.0
    }

    /// Tells whether it has not taken its first directions yet, and that only once.
    pub fn begins(&mut self) -> bool {
        !mem::replace(&mut self.has_begun, true)
    }

    /// Returns the steps of something that it does. It does not look for anything if its settings say so (`CheckWallDistance`, 76240 in `AB_M_BOT`).
    pub fn steps(&self, part: Part) -> &'static [Rule] {
        let is_blind = self.memory.get(self.walking.is_blind) != 0.0;
        match part {
            Part::Begin => &self.walking.begin,
            Part::Live => &self.walking.lives_on,
            Part::Change => &self.walking.change,
            Part::Look if is_blind => &[],
            Part::Look => &self.walking.looks,
            Part::Steer => &self.walking.steer,
        }
    }

    /// Tells which of its delays wait.
    pub(super) fn delayed(&self) -> [Since; DELAYS.len()] {
        self.memory.delayed(&self.walking.delays)
    }

    /// Lets a frame pass for its delays, and tells which of them are over. Those that begin while it looks around already lose the frame in which it does so.
    pub fn count_down(&mut self, frame: f64) -> [bool; DELAYS.len()] {
        self.memory.count_down(&self.walking.delays, frame)
    }

    /// Forgets some of its delays, as if they had never begun.
    pub(super) fn halt(&mut self, which: [bool; DELAYS.len()]) {
        self.memory.halt(&self.walking.delays, which);
    }

    /// Does what it has waited for with a delay.
    pub fn go_on(&mut self, number: usize, now: f64, dice: &mut Dice) {
        self.run(self.walking.delays[number], now, dice);
    }

    /// Returns when its timers end.
    pub fn ends(&self) -> [f64; TIMERS.len()] {
        self.memory.ends(&self.walking.timers)
    }

    /// Does what a timer wants that is over.
    pub fn end_timer(&mut self, number: usize, now: f64, dice: &mut Dice) {
        self.memory.end(self.walking.timers[number]);
        self.run(self.walking.timers[number], now, dice);
    }

    /// Ends the time or the pause after which a timer has let it go on. That counts as active until everything is done that came of its end, unless another one has begun
    /// (0x142a180e0 and 0x14306d5e0).
    pub fn end_time(&mut self, number: usize) {
        if self.memory.finish(self.walking.timers[number]) {
            self.memory.set(self.walking.active[number], 0.0);
        }
    }

    /// Returns which of its timers belongs to the rule with a number, if there is one.
    pub(super) fn timer(&self, rule: usize) -> Option<usize> {
        let mut timers = self.walking.timers.iter();
        timers.position(|timer| timer.number() == rule)
    }

    /// Returns what its rules remember, which knows the clock of its timers.
    pub(super) fn memory(&mut self) -> &mut Memory {
        &mut self.memory
    }

    /// Begins the delay with a number after which it can turn away from the same side again.
    pub(super) fn wait(&mut self, number: usize, now: f64, dice: &mut Dice) {
        self.run(self.walking.waits.0[number], now, dice);
    }

    /// Does what is left of its last turn if nothing else answers to new directions.
    pub fn settle(&mut self, now: f64, dice: &mut Dice) {
        if let Some(number) = self.turned.take() {
            self.wait(number, now, dice);
        }
    }

    /// Notes which axis has just taken a new direction, and what still has to be done after a turn.
    fn note(&mut self) {
        let (_, tells) = &self.walking.waits;
        if let Some(number) = tells.iter().position(|tell| self.memory.has_told(*tell)) {
            self.turned = Some(number);
        }
        let axes = [Axis::Aside, Axis::Along]
            .into_iter()
            .zip(self.walking.cooled);
        if let Some((axis, _)) = axes
            .into_iter()
            .find(|(_, tell)| self.memory.has_told(*tell))
        {
            self.cooled = Some((axis, self.memory.get(self.walking.cooldown)));
        }
    }

    /// Takes the directions of a recording: to the sides, and ahead or back.
    pub fn take(&mut self, sides: Option<Half>, ends: Option<Half>) {
        let way = |half: Option<Half>| match half {
            Some(Half::There) => 1.0,
            Some(Half::Back) => -1.0,
            None => 0.0,
        };
        let [aside, along] = self.walking.directions;
        self.memory.set(aside, -way(sides));
        self.memory.set(along, way(ends));
    }

    /// Turns around because an event wants that.
    pub fn switch(&mut self, axis: Axis, now: f64, dice: &mut Dice) {
        self.run(self.walking.switches[axis as usize], now, dice);
    }

    /// Notes the direction of a blink in which it goes on: to the right and ahead.
    pub fn aim(&mut self, ways: [f64; 2]) {
        for (place, way) in self.walking.steered.iter().zip(ways) {
            self.memory.set(*place, way);
        }
    }

    /// Delays its next direction on an axis by a time, or takes it at once, if that is soon and its game does so (`Add Movement Dodge Cooldowns`
    /// in `AB_M_BOT`).
    pub fn cool(&mut self, axis: Axis, time: f64, now: f64, dice: &mut Dice) {
        self.memory.set(self.walking.asked, time);
        self.run(self.walking.cools[axis as usize], now, dice);
    }

    /// Tells whether a chain of new directions that delay each other at once can end at an axis, now or after more of them, because a delay leads to no new direction there. That
    /// plays what a delay does with a copy, for the shortest one, and for each draw with the lowest and the highest number. What does not depend on that stays the same in such a
    /// chain, so each state has to be looked at only once.
    pub fn can_end(&self, axis: Axis, now: f64) -> bool {
        let Walking {
            program,
            cools,
            cooled,
            chains,
            leftover,
            asked,
            ..
        } = self.walking;
        let (rule, tell, places) = (
            cools[axis as usize],
            cooled[axis as usize],
            chains[axis as usize],
        );
        let mut first = self.memory.clone();
        first.write_to(Ledger::default());
        let [_, _, one, other, _] = leftover.map(|place| first.get(place));
        first.set(*asked, one.min(other));
        let mut seen = [false; STATES];
        let mut found = [const { None }; STATES];
        let own = state(&first, places);
        found[own] = Some(first);
        while let Some(from) = found.iter_mut().find_map(Option::take) {
            seen[state(&from, places)] = true;
            let mut path = 0_u32;
            loop {
                let (mut memory, mut count) = (from.clone(), 0);
                program.run(rule, &mut memory, now, &mut || {
                    count += 1;
                    f64::from(path >> (count - 1) & 1)
                });
                if !memory.has_told(tell) {
                    return true;
                }
                let mut later = memory.clone();
                program.run(rule, &mut later, now, &mut || 0.0);
                if !later.has_told(tell) {
                    return true;
                }
                let next = state(&memory, places);
                if !seen[next] {
                    found[next].get_or_insert(memory);
                }
                let Some(place) = (0..count).rev().find(|place| path >> place & 1 == 0) else {
                    break;
                };
                path = path & ((1 << place) - 1) | 1 << place;
            }
        }
        false
    }

    /// Returns where it goes: to the left or back to the right, and ahead or back.
    pub fn halves(&self) -> [Option<Half>; 2] {
        let [sides, ends] = self.walking.directions.map(|place| self.memory.get(place));
        let half = |way: f64| {
            let half = if way > 0.0 { Half::There } else { Half::Back };
            (way != 0.0).then_some(half)
        };
        [half(-sides), half(ends)]
    }

    /// Tells whether a wall is close to the left, to the right, ahead and back.
    pub fn close(&self) -> [bool; 4] {
        self.walking
            .close
            .map(|place| self.memory.get(place) != 0.0)
    }

    /// Tells its rules how far its sides, and its front and back, are from its middle now.
    pub fn measure(&mut self, reach: [f64; 2]) {
        let Walking {
            marks,
            sights,
            share,
            ..
        } = self.walking;
        if marks.map(|place| self.memory.get(place)) == reach.map(single) {
            return;
        }
        self.looked = None;
        for (place, size) in marks.iter().zip(reach) {
            self.memory.set(*place, size);
        }
        for (number, place) in sights.iter().enumerate() {
            see(&mut self.memory, *place, *share, reach[number / 2]);
        }
    }

    /// Tells its rules how far the player and the walls are.
    pub fn look(&mut self, stand: Stand, obstacles: &Obstacles) {
        let is = |place: usize| self.memory.get(place) != 0.0;
        if is(self.walking.is_blind) {
            return;
        }
        let count = if is(self.walking.keeps_distance) {
            2
        } else {
            4
        };
        self.memory.set(self.walking.player, stand.player);
        let [front, right] = stand.front;
        let (ahead, right) = (stand.lean.ahead(front), Point::new(right[0], right[1], 0.0));
        let directions = [right * -1.0, right, ahead, ahead * -1.0];
        let place = (stand.middle, stand.front);
        if self.looked != Some(place) || obstacles.can_change() {
            self.looked = Some(place);
            self.search(stand.middle, &directions[..count], obstacles);
        }
        let marks = self.walking.marks.map(|place| self.memory.get(place));
        let ways = self.walking.ways.into_iter().zip(self.seen);
        for (number, ((place, seen), way)) in ways.zip(directions).take(count).enumerate() {
            let mark = marks[number / 2];
            let guest = stand
                .guest
                .and_then(|guest| guest.way(stand.middle + way * mark, way));
            let seen = seen.min(guest.unwrap_or(f64::INFINITY));
            self.memory.set(place, seen.max(0.0));
        }
    }

    /// Returns how far away a wall can be at most in a direction so that its rules still count it. They compare both in numbers of 32 bits, so this is the
    /// next one of those after its sight.
    fn limit(&self, direction: usize) -> f64 {
        let sight = self.memory.get(self.walking.sights[direction]) as f32;
        f64::from(sight.max(0.0).next_up())
    }

    /// Tells whether nothing is on the way of any of its looks, from its marks on and up to their limits.
    fn is_clear(
        &mut self,
        middle: Point,
        directions: &[Point],
        (marks, limits): ([f64; 2], [f64; 4]),
        obstacles: &Obstacles,
    ) -> bool {
        let line = |direction: usize| {
            let way = directions[direction.min(directions.len() - 1)];
            let start = middle + way * marks[direction / 2];
            [start, start + way * limits[direction]]
        };
        let lines = [0, 1, 2, 3].map(line);
        let room = f64::midpoint(0.0, marks[0]);
        self.clearing
            .is_clear(&lines[..directions.len()], room, obstacles)
    }

    /// Looks for walls in some directions, as far as its rules want to know.
    fn search(&mut self, middle: Point, directions: &[Point], obstacles: &Obstacles) {
        let marks = self.walking.marks.map(|place| self.memory.get(place));
        let limits = [0, 1, 2, 3].map(|direction| self.limit(direction));
        if self.is_clear(middle, directions, (marks, limits), obstacles) {
            self.seen[..directions.len()].fill(SIMULATION.zones.endless);
            return;
        }
        for (number, (seen, way)) in self
            .seen
            .iter_mut()
            .zip(directions.iter().copied())
            .enumerate()
        {
            let start = middle + way * marks[number / 2];
            *seen = if obstacles.contains(start) {
                0.0
            } else {
                let far = obstacles.way_within(start, way, limits[number]);
                far.unwrap_or(SIMULATION.zones.endless)
            };
        }
    }

    /// Runs a rule.
    pub fn run(&mut self, rule: Rule, now: f64, dice: &mut Dice) {
        let program = &self.walking.program;
        program.run(rule, &mut self.memory, now, &mut || dice.roll());
        self.note();
    }
}

#[cfg(test)]
mod tests;
