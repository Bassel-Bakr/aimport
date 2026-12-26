//! What lifts a bot again and again: the jumps of its movement profile, or its jetpack, which can also stand for a
//! jump key.

use crate::common::profiles::longest_used;
use crate::file::files::Profile;
use contracts::scenario::map::GRAVITY;
use contracts::scenario::profiles::{Bot, Held, Jetpack, Jumps, Range};
use physics::heights::pushed::Lift;

/// Number of jumps in the air from which on a bot never runs out of them. No known file has
/// a number between 10 and 1000.
const ENDLESS: u32 = 100;

/// Shortest time in seconds between two decisions to jump that a known file has.
pub(crate) const SHORTEST_JUMP: f64 = 0.05;

/// Largest difference between equal chances or times.
pub(crate) const ROUNDING: f64 = 1e-4;

/// What lets a bot jump in the game.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Way {
    /// Its movement profile does, as often as there are jumps until it lands.
    Tries,
    /// A jetpack without force does, and all jumps have this speed.
    Key(f64),
    /// Its own jetpack lifts it instead.
    Jetpack(Jetpack),
}

impl Way {
    /// Returns the way for a bot that jumps. Its own jetpack does not lift it if that would only keep it
    /// from jumping.
    pub fn new(bot: &Bot) -> Self {
        let movement = &bot.character.movement;
        let endless = movement.air_jumps.filter(|air| air.count >= ENDLESS);
        let jetpack = movement
            .jetpack
            .filter(|jetpack| !holds_down(bot, *jetpack));
        match (endless, jetpack) {
            (Some(air), _) => Self::Key(air.speed),
            (None, Some(jetpack)) => Self::Jetpack(jetpack),
            (None, None) => Self::Tries,
        }
    }
}

/// Tells whether a jetpack would keep a bot on the ground, because it is weaker than gravity and never off. While it
/// is on, the game forgets each jump (docs/porting-followup.md, C-097).
fn holds_down(bot: &Bot, jetpack: Jetpack) -> bool {
    let movement = &bot.character.movement;
    let mut jumps = bot.patterns.iter().map(|pattern| pattern.value.jumps);
    let is_weak = jetpack.acceleration <= movement.gravity * GRAVITY;
    let is_always_on = jumps.all(|jumps| jumps.is_some_and(|it| it.held == Held::ByChance(1.0)));
    movement.jump_speed.max > 0.0 && is_weak && is_always_on
}

/// Returns what lifts a new bot again and again in the air and when it does, if its most common
/// movement profile uses that.
pub(crate) fn used_lift(bot: &Bot) -> Option<(Lift, Jumps)> {
    let main = longest_used(bot, &bot.patterns)?;
    let jumps = main.value.jumps?;
    match Way::new(bot) {
        Way::Jetpack(jetpack) if jetpack.acceleration > 0.0 => {
            Some((Lift::Jetpack(jetpack), jumps))
        }
        Way::Key(speed) if speed > 0.0 => {
            let jetpack = bot.character.movement.jetpack;
            Some((Lift::Jumps { speed, jetpack }, jumps))
        }
        _ => None,
    }
}

/// When a jetpack is on and off.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rhythm {
    /// Time until it may start.
    pub interval: Range,
    /// Time until it may stop.
    pub duration: Range,
    /// Chance to start after each time.
    pub starts: f64,
    /// Chance to stop after each time.
    pub stops: f64,
}

impl Rhythm {
    /// Does what a bot does with its jump key. One in the neutral scenario that decides again after each
    /// interval whether its jetpack is on starts by that chance in the game, and else stops
    /// (docs/porting-open-questions.md, question 8). If it is on in turns, it always starts and
    /// always stops, and the pauses before and after the other key also pass until it starts.
    pub fn new(Jumps { interval, held }: Jumps) -> Self {
        let duration = Range {
            max: interval.max.max(SHORTEST_JUMP),
            ..interval
        };
        let (pause, [starts, stops]) = match held {
            Held::ByChance(chance) => (Range::default(), [chance, 1.0 - chance]),
            Held::InTurns { pause } => (pause.times(2.0), [1.0; 2]),
        };
        Self {
            interval: Range {
                min: duration.min + pause.min,
                max: duration.max + pause.max,
            },
            duration,
            starts,
            stops,
        }
    }

    /// Reads the times and the chances of a bot.
    pub fn read(bot: &Profile) -> Self {
        Self {
            interval: bot.switched_range(
                "JetpackRandomizeActivationInterval",
                "JetpackActivationIntervalMin",
                "JetpackActivationIntervalMax",
            ),
            duration: bot.range("JetpackForceDurationMin", "JetpackForceDurationMax"),
            starts: bot.number("JetpackActivationChance").min(1.0),
            stops: bot.number("JetpackDeactivationChance").min(1.0),
        }
    }

    /// Returns when a bot in the neutral scenario holds its key to have the same rhythm, if it can: by a
    /// chance, or in turns if the jetpack is not off for a shorter time than on.
    pub fn jumps(self) -> Option<Jumps> {
        let Self {
            interval, duration, ..
        } = self;
        let is_same = interval == duration;
        let pauses = [interval.min - duration.min, interval.max - duration.max];
        let held = if [self.starts, self.stops] == [1.0; 2] {
            let [min, max] = pauses.map(|time| time / 2.0);
            let pause = Range::new(min, max);
            (pause.min >= 0.0).then_some(Held::InTurns { pause })
        } else {
            let is_single = (self.starts + self.stops - 1.0).abs() < ROUNDING;
            (is_same && is_single && self.starts > 0.0).then_some(Held::ByChance(self.starts))
        };
        held.map(|held| Jumps {
            interval: duration,
            held,
        })
    }
}
