//! What a bot does by itself at certain moments, each thing with its own timer, chance and strength (docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::glide::frame;
use crate::SIMULATION;
use contracts::scenario::profiles::Range;
use physics::heights::dice::Dice;
use std::array::from_fn;

/// Something that a bot does by itself at certain moments.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Act {
    /// When it may do that.
    pub cue: Cue,
    /// How likely it does so then.
    pub chance: f64,
    /// What it does.
    pub deed: Deed,
}

/// What lets a bot do something.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cue {
    /// Its timer, which takes another one of these times whenever it ends.
    Timer(Range),
    /// It appears.
    Spawn,
    /// A hit that does not kill it.
    Hit,
    /// It jumps by its keys.
    Jump,
    /// It lands on a floor.
    Land,
    /// One of its dashes ends.
    Dash,
    /// It leaps.
    Leap,
    /// It touches a wall or a ceiling.
    Touch,
    /// It changes between left, right and neither.
    Aside,
    /// It changes between ahead, back and neither.
    Along,
    /// It changes between up, down and neither.
    Upright,
}

/// What a bot does, with the strengths between which chance decides.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Deed {
    /// It gets a speed up or down instead of its own.
    Push {
        /// The speed.
        speed: Range,
        /// Whether it does not have to stand for that.
        in_air: bool,
        /// Room above its body that it needs.
        room: f64,
    },
    /// Its target flies a way up or down.
    Glide(Range),
    /// It gets a multiple of its speed until something else changes that.
    Pace(Range),
    /// It gets a multiple of its speeds up and down.
    Lift(Range),
    /// It stops for a time, and then has its own speed again.
    Stop(Range),
    /// It takes the opposite direction.
    Turn(Axis),
}

/// Two opposite directions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// Left and right.
    Aside,
    /// Ahead and back.
    Along,
}

/// What a bot does now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Done {
    /// It gets this speed up instead of its own.
    Push(f64),
    /// Its target flies this way up.
    Glide(f64),
    /// It takes the opposite direction.
    Turn(Axis),
    /// It gets this multiple of its speed.
    Pace(f64),
    /// It gets this multiple of its speeds up and down.
    Lift(f64),
    /// It stops for this time.
    Stop(f64),
    /// Nothing, because chance did not want it to, or because it was in the air or too close to the ceiling.
    Nothing,
}

/// The most acts that a bot has.
pub const MOST: usize = 5;

/// One of the acts of a bot.
#[derive(Debug)]
struct Due {
    /// The act.
    act: Act,
    /// When it is time for it.
    next: f64,
    /// From when on it can come again after a wall that the bot has touched.
    ready: f64,
    /// When the bot moves again after this has stopped it.
    resumes: f64,
    /// Its chance.
    dice: Dice,
}

impl Due {
    /// Begins with an act.
    fn new(act: Act, mut dice: Dice) -> Self {
        let next = match act.cue {
            Cue::Timer(pause) => ending(dice.within(pause)),
            Cue::Spawn => frame(),
            _ => f64::INFINITY,
        };
        Self {
            act,
            next,
            ready: 0.0,
            resumes: f64::INFINITY,
            dice,
        }
    }

    /// Decides when it comes again. Its timer begins anew at the moment that notices its end.
    fn renew(&mut self, now: f64) {
        if self.act.cue == Cue::Touch {
            self.ready = now + SIMULATION.zones_acts.touch_pause;
        }
        self.next = match self.act.cue {
            Cue::Timer(pause) => now + ending(self.dice.within(pause)),
            _ => f64::INFINITY,
        };
    }
}

/// Returns after which time a timer ends. One without a time never does.
pub(super) fn ending(time: f64) -> f64 {
    if time > 0.0 { time } else { f64::INFINITY }
}

/// The acts of a bot during one of its lives, and what they have changed.
#[derive(Debug)]
pub struct Acts {
    /// The acts.
    all: [Option<Due>; MOST],
    /// Its speed as a multiple of its own.
    pub pace: f64,
    /// Whether this has changed since it last crouched or stood up.
    is_paced: bool,
    /// Its speeds up and down as multiples of its own.
    pub lift: f64,
}

impl Acts {
    /// Begins a life with some acts.
    pub fn new(acts: &[Act], dice: &mut Dice) -> Self {
        assert!(acts.len() <= MOST, "a bot has too many acts");
        let mut begin = |act: &Act| Due::new(*act, Dice(dice.roll().to_bits()));
        Self {
            all: from_fn(|number| acts.get(number).map(&mut begin)),
            pace: 1.0,
            is_paced: false,
            lift: 1.0,
        }
    }

    /// Tells whether there are none.
    pub fn is_empty(&self) -> bool {
        self.all.iter().flatten().next().is_none()
    }

    /// Tells it that something has happened.
    pub fn hear(&mut self, cue: Cue, now: f64) {
        let all = self.all.iter_mut().flatten();
        for due in all.filter(|due| due.act.cue == cue && now >= due.ready) {
            due.next = due.next.min(now);
        }
    }

    /// Takes the next thing that the bot does until a moment, if there is one. It may stand on a floor, and has some room
    /// above its body.
    pub fn next(&mut self, now: f64, stands: bool, above: f64) -> Option<Done> {
        let all = self.all.iter_mut().flatten();
        for due in all.filter(|due| now >= due.resumes) {
            due.resumes = f64::INFINITY;
            self.pace = 1.0;
            self.is_paced = true;
        }
        let mut all = self.all.iter_mut().flatten();
        let due = all.find(|due| due.next <= now)?;
        let dice = &mut due.dice;
        let is_lucky = dice.roll() < due.act.chance;
        let done = match due.act.deed {
            _ if !is_lucky => Done::Nothing,
            Deed::Push { in_air, .. } if !stands && !in_air => Done::Nothing,
            Deed::Push { room, .. } if above < room => Done::Nothing,
            Deed::Push { speed, .. } => Done::Push(dice.within(speed)),
            Deed::Glide(way) => Done::Glide(dice.within(way)),
            Deed::Turn(axis) => Done::Turn(axis),
            Deed::Pace(factor) => Done::Pace(dice.within(factor)),
            Deed::Lift(factor) => Done::Lift(dice.within(factor)),
            Deed::Stop(time) => Done::Stop(dice.within(time)),
        };
        due.renew(now);
        if let Done::Stop(time) = done {
            due.resumes = now + time;
        }
        self.is_paced |= matches!(done, Done::Pace(_) | Done::Stop(_));
        self.change(done);
        Some(done)
    }

    /// Changes the speeds of the bot if it does that now.
    fn change(&mut self, done: Done) {
        match done {
            Done::Pace(factor) => self.pace = factor,
            Done::Lift(factor) => self.lift = factor,
            Done::Stop(_) => self.pace = 0.0,
            Done::Push(_) | Done::Glide(_) | Done::Turn(_) | Done::Nothing => {}
        }
    }

    /// Gives the bot its own speed again.
    pub fn recover(&mut self) {
        self.pace = 1.0;
        self.is_paced = false;
    }

    /// Returns its speed as a multiple of its own one, with that of the way in which it crouches or stands. The last change
    /// of both counts (docs/porting-followup.md, C-066).
    pub fn speed(&self, crouched: f64) -> f64 {
        if self.is_paced {
            self.pace.max(0.0)
        } else {
            crouched
        }
    }
}

#[cfg(test)]
mod tests;
