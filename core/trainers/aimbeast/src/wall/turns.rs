//! Decides how a new bot may turn around at walls, and lets [`search`](super::search) find what is most like
//! in the source.

#[cfg(test)]
mod tests;

use crate::common::profiles::PROFILES;
use crate::wall::read::{USUAL_RANGE, USUAL_SHARE};
use crate::wall::search::{Gait, Keeping, Settings, Target};
use crate::wall::write::Turns;
use contracts::Effort;
use contracts::scenario::profiles::{Bot, Half, Pattern, Start, WallTurn};
use contracts::trainer::Search;
use physics::walls::{Room, Walker};
use simulation::judge::Judge;

/// Range in which a bot looks for walls, as a share of its radius. A round body that moves ahead and to
/// the side at once is 0.41 of its radius from a wall when it touches the wall.
const RANGE: f64 = 0.5;

/// Other ranges that are tried, of which the last one is that of a bot by itself.
const OTHERS: [f64; 2] = [0.0, USUAL_RANGE * USUAL_SHARE];

/// More ranges for a bot that walls throw back in the source, and for a thorough search. They hardly help
/// any other bot and take three times as long.
const WIDE: [f64; 3] = [120.0, 200.0, 350.0];

/// The ranges to the sides, and those ahead and back, for a bot that others push away from walls.
const PUSHED: [f64; 8] = [0.0, 60.0, 120.0, 200.0, 350.0, 500.0, 750.0, 1000.0];

/// How many times stronger its control in the air can be.
const STRENGTHS: [f64; 4] = [1.0, 2.0, 4.0, 12.0];

/// How many times faster it can be if others push it.
const SPEEDS: [f64; 8] = [1.0, 1.2, 1.4, 1.6, 1.8, 2.0, 2.5, 3.0];

/// Number of runs with which settings are compared, and with which a thorough search does it.
const RUNS: [u64; 2] = [8, 16];

/// How a new bot turns around.
#[derive(Debug)]
pub(crate) struct NewTurns {
    /// When the one of the source does that at walls.
    walls: Option<WallTurn>,
    /// Whether walls throw that one back.
    is_thrown: bool,
    /// Whether other bots push that one to the side.
    is_pushed: bool,
    /// How far it looks for walls if nothing better is found.
    range: f64,
    /// Whether that one soon is on the other side than it begins, for each movement profile.
    begins_opposite: Vec<bool>,
    /// The bot in its room, if something better than the formula can be found.
    target: Option<Target>,
}

impl NewTurns {
    /// Returns the turns for a bot with some movement profiles, one of which it uses most. Its room is
    /// only there if it is known.
    pub fn new(
        name: &str,
        bot: &Bot,
        patterns: &[&Pattern],
        main: usize,
        room: Option<&Room>,
        effort: Effort,
    ) -> Self {
        let room = room.filter(|_| effort != Effort::Quick);
        let walls = patterns.get(main).and_then(|pattern| pattern.walls);
        let walker = |pattern: &&Pattern| {
            let is_late = pattern.walls.is_none_or(|walls| walls.gap == 0.0);
            let walker = Walker::new(name, bot, pattern, room?);
            walker.filter(|_| is_late)
        };
        let radius = bot.character.hitbox.radius;
        let range = walls.map_or(0.0, |_| RANGE * radius);
        let is_thrown = is_thrown_back(bot);
        let strengths = if is_thrown {
            &STRENGTHS[..]
        } else {
            &STRENGTHS[..1]
        };
        let is_wide = is_thrown || effort == Effort::Thorough;
        let wider = if is_wide { &WIDE[..] } else { &[] };
        let is_pushed = room.is_some_and(|room| room.pushers.push_aside());
        let usual = [RANGE * radius];
        let usual = usual.iter().chain(&OTHERS).chain(wider);
        let sides = match walls {
            _ if is_pushed => PUSHED.to_vec(),
            None if !is_thrown => vec![0.0],
            _ => usual.copied().collect(),
        };
        let moves_ahead = patterns.get(main).is_some_and(|it| it.forward.is_some());
        let ends = if is_pushed && moves_ahead {
            &PUSHED[..]
        } else {
            &PUSHED[..1]
        };
        let speeds = if is_pushed { &SPEEDS[1..] } else { &[] };
        let strengths = strengths.iter().map(|strength| (*strength, 1.0));
        let gaits = strengths.chain(speeds.iter().map(|speed| (1.0, *speed)));
        let gaits = gaits.map(|(strength, speed)| Gait::new(bot, strength, speed));
        let runs = RUNS[usize::from(effort == Effort::Thorough)];
        let walkers: Vec<_> = patterns.iter().map(walker).collect();
        let pairs = patterns.iter().zip(&walkers);
        let begins = pairs.map(|(pattern, walker)| {
            let is_slow = pattern.walls.is_some_and(|walls| walls.speed.is_some());
            let walker = walker.as_ref().filter(|_| is_slow);
            let mut starts = starts(pattern);
            walker.is_some_and(|walker| starts.all(|start| walker.begins_opposite(start)))
        });
        let begins_opposite = begins.collect();
        let has_target = walkers.iter().any(Option::is_some);
        let judged = room.filter(|_| has_target);
        let target = has_target.then(|| Target {
            walkers,
            judges: judged.map_or(Vec::new(), |room| Judge::all(name, bot, patterns, room)),
            main,
            gaits: gaits.collect(),
            sides,
            ends: ends.to_vec(),
            keeping: None,
            in_turn: is_pushed,
            runs,
        });
        Self {
            walls,
            is_thrown,
            is_pushed,
            range,
            begins_opposite,
            target,
        }
    }

    /// Lets the bot keep a distance to the player while it is judged.
    pub fn keep(&mut self, keeping: Option<Keeping>) {
        if let Some(target) = &mut self.target {
            target.keeping = keeping;
        }
    }

    /// Returns the search for something better, if there is one.
    pub fn search(self) -> Option<Search> {
        let target = self.target?;
        Some(Search {
            key: target.key(),
            run: Box::new(move || _ = target.find()),
        })
    }

    /// Returns how the bot turns around.
    pub fn settle(&self) -> Turns {
        let usual = Settings {
            strength: 1.0,
            speed: 1.0,
            ranges: [self.range, 0.0],
            sideways: [None; PROFILES.len()],
        };
        let settings = self.target.as_ref().map_or(usual, Target::find);
        Turns {
            walls: self.walls,
            is_thrown: self.is_thrown,
            is_pushed: self.is_pushed,
            begins_opposite: self.begins_opposite.clone(),
            settings,
        }
    }
}

/// Returns the first directions to the sides that a bot can take with a movement profile.
fn starts(pattern: &Pattern) -> impl Iterator<Item = Start> + use<> {
    let known = pattern.first.sideways;
    let any = [Half::There, Half::Back].map(|half| Start {
        half,
        returns: true,
    });
    let any = any.into_iter().filter(move |_| known.is_none());
    known.into_iter().chain(any)
}

/// Tells whether walls throw a bot back because it is in the air while it moves.
fn is_thrown_back(bot: &Bot) -> bool {
    let movement = &bot.character.movement;
    movement.bounces && movement.speed > 0.0 && is_in_air(bot)
}

/// Tells whether a bot is ever in the air: if it flies, floats, jumps or is pushed.
fn is_in_air(bot: &Bot) -> bool {
    let movement = &bot.character.movement;
    let jumps = bot.patterns.iter().any(|it| it.value.jumps.is_some());
    movement.floats() || bot.character.knockback != 0.0 || jumps
}
