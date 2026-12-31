//! Counts what a game gives for how the player moves (`AB_C_Trainer` 39084 to 44410, `T_HUD` 40457 to 44442 and 48556 to 50261).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::alarms::{STRIDES, end};
use crate::SIMULATION;
use logic::beats::{Timer, Watch};

/// What gives points for how the player moves, or takes them away.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pace {
    /// From which part of the full speed on the player counts as moving.
    pub least: f64,
    /// What the player gets for that.
    pub gains: Gains,
}

/// What the player gets for moving. All times are those of the game.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gains {
    /// Nothing.
    Nothing,
    /// Points for each second of moving.
    Distance {
        /// The points for a second.
        rate: f64,
        /// The most points, if there is a limit.
        most: Option<f64>,
    },
    /// Points for moving on along an axis, again and again.
    Swings {
        /// Whether the axis leads ahead and back, and not to the sides.
        is_ahead: bool,
        /// After which time they begin, and at which they are over.
        range: [f64; 2],
        /// Up to which times they are how high.
        tiers: [[f64; 2]; 4],
        /// The time between them.
        every: f64,
    },
    /// Points for moving in the direction that belongs to that of the last bot that was hit.
    Mirror {
        /// The directions for a bot that goes back, not at all and ahead, and within each to the left, not at all and to the right.
        wanted: [[Wanted; 3]; 3],
        /// The points.
        gain: f64,
        /// The time between them.
        every: f64,
    },
    /// Points that are lost for moving too shortly, too long or not just to a side.
    Penalty {
        /// After which time a move is long enough, and at which it is too long.
        range: [f64; 2],
        /// For how long a move may be too short, and for how long it may not just lead to a side.
        patience: [f64; 2],
        /// The points that are lost.
        loss: f64,
        /// The time between two losses.
        every: f64,
        /// The time between two looks at the move.
        look: f64,
    },
}

/// Which direction of the player gives points.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Wanted {
    /// None does.
    #[default]
    Nothing,
    /// Each one does.
    Any,
    /// Only this one does, as parts ahead and to the right.
    Way([i8; 2]),
}

/// How the player and the last bot that was hit move now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    /// Seconds of the frame.
    pub beat: f64,
    /// The speed of the player over the ground, and the full one.
    pub speed: [f64; 2],
    /// Where the last bot that was hit goes: ahead and to the right. Before the first hit and once the game has destroyed that bot, it is as if it stood still
    /// (AB_C_Trainer 42711, 42742 and 42682).
    pub mate: [i8; 2],
    /// How often the player has died.
    pub deaths: u32,
}

/// The timers that count how the player moves, in the order in which a run sets them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bell {
    /// It shows the present move to the score (`UpdateInfo`). It takes as long as a frame, so it comes twice in every second frame (AB_C_Trainer 42806).
    News,
    /// It counts the time of the move, a part of a frame after its begin, and begins anew each time (AB_C_Trainer 43549 to 43643).
    Count,
    /// It looks at the move (`T_HUD` `StartScoringTimers`).
    Look,
    /// It takes points away, while it runs.
    Fine,
}

impl Bell {
    /// All of them.
    const ALL: [Self; STRIDES] = [Self::News, Self::Count, Self::Look, Self::Fine];
}

/// What the game shows about the move, which its timers go by.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Shown {
    /// Where the keys lead: ahead and to the right.
    way: [i8; 2],
    /// For how long the player has moved.
    time: f32,
    /// The points for all moves.
    distance: f32,
    /// Where the last bot that was hit goes.
    mate: [i8; 2],
}

/// How the player has moved in a run so far.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Strides {
    /// The points for that.
    extra: f64,
    /// Whether the keys are held that lead ahead, back, to the left and to the right.
    held: [bool; 4],
    /// What counts now.
    now: Shown,
    /// What the game shows of that.
    shown: Shown,
    /// Whether it has shown that just now.
    has_shown: bool,
    /// Whether the player was too slow the last time.
    was_slow: bool,
    /// The clock of the timers.
    watch: Watch,
    /// Its timers, in the order of [`Bell::ALL`].
    timers: [Timer; STRIDES],
    /// The direction that gives points until the next look.
    wanted: Wanted,
    /// For how long the moves are too short already.
    short: f32,
    /// For how long they do not just lead to a side.
    astray: f32,
}

impl Strides {
    /// Returns the points for the moves so far.
    pub(super) fn points(&self, pace: &Pace) -> f64 {
        match pace.gains {
            Gains::Distance { most, .. } => {
                f64::from(self.shown.distance).min(most.unwrap_or(f64::INFINITY))
            }
            _ => self.extra,
        }
    }

    /// Begins with the run, whose frames have some seconds.
    pub(super) fn begin(&mut self, pace: &Pace, beat: f64) {
        self.set(Bell::News, beat);
        self.set(Bell::Count, beat * SIMULATION.stage_strides.count);
        self.set(Bell::Look, pace.gains.every());
    }

    /// Stops the timers that look at the move and take points away. Those that count it go on (`T_HUD` 42096 to 42176 and 13949).
    pub(super) fn stop(&mut self) {
        [Bell::Look, Bell::Fine]
            .into_iter()
            .for_each(|bell| self.timers[bell as usize].clear());
    }

    /// Sets a timer anew.
    fn set(&mut self, bell: Bell, time: f64) {
        self.timers[bell as usize].set(&self.watch, time);
    }

    /// Returns when the timer with a number ends in a run whose frames have some seconds, since its begin.
    pub(super) fn end(&self, number: usize, beat: f64) -> f64 {
        end(&self.timers[number], beat)
    }

    /// Lets the clock of its timers go on for a frame of some seconds that begins. One that is set in it only begins at its end.
    pub(super) fn pass(&mut self, beat: f64) {
        self.watch.pass(beat);
    }

    /// Hears the keys that are held in a frame, which come before the player moves. The first frame comes before all timers begin, so the clock does not go on for that.
    pub(super) fn heed(&mut self, pace: &Pace, held: [bool; 4], step: &Step) {
        for (key, is_held) in held.into_iter().enumerate() {
            if self.held[key] != is_held {
                self.held[key] = is_held;
                self.press(pace, key, step);
            }
        }
    }

    /// Lets the timer with a number come, and returns how often the player loses points by that, and whether it goes on by itself.
    pub(super) fn ring(&mut self, number: usize, pace: &Pace, step: &Step) -> (u32, bool) {
        let bell = Bell::ALL[number];
        if bell == Bell::Count {
            self.count(pace, step);
            return (0, false);
        }
        let timer = &mut self.timers[number];
        let count = timer.due(&self.watch).map_or(0, |(_, count)| count);
        timer.go_on(count);
        match bell {
            Bell::News => self.show(step),
            Bell::Look => self.look(pace, count),
            Bell::Fine => return (count, true),
            Bell::Count => {}
        }
        (0, true)
    }

    /// Tells whether it has shown something to the score since the last time.
    pub(super) fn has_shown(&mut self) -> bool {
        std::mem::take(&mut self.has_shown)
    }

    /// Shows the present move to the score, which learns everything else at the same time (`UpdateInfo` 41494 to 41824).
    fn show(&mut self, step: &Step) {
        self.has_shown = true;
        self.now.mate = step.mate;
        self.shown = self.now;
    }

    /// Takes a key that goes down or up. Only some of them begin the time of the move anew, and count at once then (AB_C_Trainer 39117 to 39454, 42916 to 43548).
    fn press(&mut self, pace: &Pace, key: usize, step: &Step) {
        let [ahead, back, left, right] = self.held;
        self.now.way = [way(ahead, back), -way(left, right)];
        let is_new = match pace.gains {
            Gains::Mirror { .. } => true,
            Gains::Swings { is_ahead, .. } if self.held[key] && is_ahead == (key < 2) => true,
            _ => !self.held.contains(&true),
        };
        if is_new {
            self.now.time = 0.0;
            self.count(pace, step);
        }
    }

    /// Counts the time of a frame, in numbers of 32 bits, and begins the time until it does so again (AB_C_Trainer 43549 to 44351).
    fn count(&mut self, pace: &Pace, step: &Step) {
        self.set(Bell::Count, step.beat * SIMULATION.stage_strides.count);
        let beat = step.beat as f32;
        let [speed, top] = step.speed;
        self.now.time += beat;
        if (speed as f32) < top as f32 * pace.least as f32 {
            self.now.time = 0.0;
            self.was_slow = true;
            return;
        }
        if std::mem::take(&mut self.was_slow) {
            self.show(step);
        }
        if let Gains::Distance { rate, .. } = pace.gains {
            self.now.distance += beat * rate as f32;
        }
    }

    /// Looks at the move so often.
    fn look(&mut self, pace: &Pace, rings: u32) {
        match pace.gains {
            Gains::Nothing | Gains::Distance { .. } => {}
            Gains::Swings {
                is_ahead,
                range,
                tiers,
                ..
            } => {
                let has_way = (self.shown.way[1] == 0 && self.shown.way[0] != 0) == is_ahead;
                let [first, last] = range.map(|time| time as f32);
                let is_long = self.shown.time > first && self.shown.time < last;
                let tier = tiers.iter().find(|tier| self.shown.time <= tier[0] as f32);
                let gain = tier
                    .filter(|_| has_way && is_long)
                    .map_or(0.0, |tier| tier[1]);
                self.extra += gain * f64::from(rings);
            }
            Gains::Mirror { wanted, gain, .. } => {
                self.extra += gain * self.meets() * f64::from(rings);
                if rings > 0 {
                    let [ahead, aside] = self
                        .shown
                        .mate
                        .map(|way| usize::from(way > 0) + usize::from(way >= 0));
                    self.wanted = wanted[ahead][aside];
                }
            }
            Gains::Penalty {
                range,
                patience,
                every,
                look,
                ..
            } => {
                for _ in 0..rings {
                    match (
                        self.is_bad(range, patience, look),
                        self.timers[Bell::Fine as usize].runs(),
                    ) {
                        (true, false) => self.set(Bell::Fine, every),
                        (true, true) => {}
                        (false, _) => self.timers[Bell::Fine as usize].clear(),
                    }
                }
            }
        }
    }

    /// Returns 1 if the direction of the player gives points, and otherwise 0 (`T_HUD` 42181 to 42589).
    fn meets(&self) -> f64 {
        let way = self.shown.way;
        let is_right = match self.wanted {
            Wanted::Nothing => false,
            Wanted::Any => true,
            Wanted::Way(wanted) => way == wanted,
        };
        f64::from(is_right && way != [0; 2])
    }

    /// Looks at the move, and tells whether it takes points away (`T_HUD` 48615 to 49930).
    fn is_bad(&mut self, range: [f64; 2], patience: [f64; 2], look: f64) -> bool {
        let ([first, last], look) = (range.map(|time| time as f32), look as f32);
        if self.shown.time <= first {
            self.short += look;
            return self.short > patience[0] as f32;
        }
        self.short = 0.0;
        if self.shown.time >= last {
            return true;
        }
        let [ahead, aside] = self.shown.way;
        let leads_aside = ahead == 0 && aside != 0;
        self.astray = if leads_aside { 0.0 } else { self.astray + look };
        self.astray > patience[1] as f32
    }
}

impl Gains {
    /// Returns the time between two looks at the move, or 0 if there are none.
    fn every(&self) -> f64 {
        match *self {
            Self::Nothing | Self::Distance { .. } => 0.0,
            Self::Swings { every, .. } | Self::Mirror { every, .. } => every,
            Self::Penalty { look, .. } => look,
        }
    }
}

/// Returns where two keys lead that are opposite to each other: 1 with the first one, even if both are held, and -1 with the other one.
fn way(first: bool, other: bool) -> i8 {
    i8::from(first) - i8::from(!first && other)
}
