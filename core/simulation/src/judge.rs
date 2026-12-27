//! Compares how a bot looks to the player with how it looks if it turns around in another way
//! (docs/porting-followup.md, C-084).
//!
//! The runs are played like those of the app, with every floor, ledge and first direction of the map. That takes
//! longer than the runs in `walls.rs`, so it is only for a few choices.

use crate::SIMULATION;
use physics::PHYSICS;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::{fmt, ops};

use crate::zones::actor::{Actor, Height, Manner};
use crate::zones::role::Role;
use contracts::scenario::map::Map;
use contracts::scenario::profiles::{Bot, Pattern, Swing};
use contracts::scenario::{BotKind, Sourced};
use physics::distances::crossing::Sweep;

use physics::obstacles::Obstacles;
use physics::pushing::Pushers;
use physics::walls::{Room, Rule, Turning};

/// How a bot looks to the player: how often it turns around in a second, how wide it moves in degrees, and
/// how fast in degrees per second.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Habit([f64; 3]);

impl Habit {
    /// Returns the habit that some runs show, each with the angles to the bot at fixed times.
    fn new(runs: &[Vec<f64>]) -> Option<Self> {
        let runs: Vec<_> = runs.iter().map(|angles| steps(angles)).collect();
        let time = runs.iter().map(Vec::len).sum::<usize>() as f64 * pause();
        let turns = runs.iter().map(|steps| turns(steps)).sum::<usize>() as f64;
        let way = runs.iter().flatten().map(|step| step.abs()).sum::<f64>();
        let width = runs.iter().map(|steps| width(steps)).sum::<f64>() / runs.len() as f64;
        (time > 0.0).then(|| Self([turns / time, width, way / time]))
    }

    /// Returns how far it is from another one.
    pub fn gap(&self, other: &Self) -> f64 {
        let pairs = self.0.iter().zip(other.0);
        pairs
            .map(|(one, other)| {
                ((one + SIMULATION.judge.least).ln() - (other + SIMULATION.judge.least).ln()).abs()
            })
            .sum()
    }
}

/// Returns how much an angle changes from each look to the next, without leaps.
fn steps(angles: &[f64]) -> Vec<f64> {
    let steps = angles
        .windows(2)
        .map(|pair| (pair[1] - pair[0] + 180.0).rem_euclid(360.0) - 180.0);
    steps
        .filter(|step| step.abs() <= SIMULATION.judge.leap)
        .collect()
}

/// Returns the seconds from one look at the bot to the next.
fn pause() -> f64 {
    SIMULATION.judge.look as f64 * PHYSICS.clock.frame
}

/// Returns how often steps turn around.
fn turns(steps: &[f64]) -> usize {
    let still = SIMULATION.judge.still * pause();
    let moves = steps.iter().filter(|step| step.abs() > still);
    let signs: Vec<_> = moves.map(|step| step.is_sign_positive()).collect();
    signs.windows(2).filter(|pair| pair[0] != pair[1]).count()
}

/// Returns the standard deviation of the angles to which steps lead.
fn width(steps: &[f64]) -> f64 {
    let mut angles = vec![0.0];
    angles.extend(steps.iter().scan(0.0, |angle, step| {
        *angle += step;
        Some(*angle)
    }));
    let count = angles.len() as f64;
    let mean = angles.iter().sum::<f64>() / count;
    let squares = angles.iter().map(|angle| (angle - mean).powi(2));
    (squares.sum::<f64>() / count).sqrt()
}

/// A map in which bots are judged.
struct Place {
    /// The map.
    map: Map,
    /// What is solid in it.
    obstacles: Obstacles,
    /// The bots that push the one that is judged.
    pushers: Pushers,
    /// A number that differs between maps, and between those who push.
    stamp: u64,
}

impl Place {
    /// Returns the place for a room.
    fn new(room: &Room) -> Self {
        let mut hasher = DefaultHasher::new();
        format!("{:?} {:?}", room.map, room.pushers).hash(&mut hasher);
        Self {
            map: room.map.clone(),
            obstacles: room.obstacles.clone(),
            pushers: room.pushers.clone(),
            stamp: hasher.finish(),
        }
    }
}

/// Plays a bot with one of its patterns in its map.
#[derive(Clone)]
pub struct Judge {
    /// The bot, which has no other patterns.
    kind: BotKind,
    /// Where it is.
    place: Arc<Place>,
}

impl fmt::Debug for Judge {
    /// Writes everything that a result depends on, with the number of the map instead of all of it.
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        write!(out, "{:?} {}", self.kind, self.place.stamp)
    }
}

impl Judge {
    /// Returns a judge for each of some patterns of a bot.
    pub fn all(name: &str, bot: &Bot, patterns: &[&Pattern], room: &Room) -> Vec<Self> {
        let place = Arc::new(Place::new(room));
        let judges = patterns.iter().map(|pattern| Self {
            kind: BotKind {
                name: name.to_owned(),
                weight: 1.0,
                profile: Some(Sourced::unsourced(Bot {
                    patterns: vec![Sourced::unsourced((*pattern).clone())],
                    ..bot.clone()
                })),
            },
            place: Arc::clone(&place),
        });
        judges.collect()
    }

    /// Returns how the bot looks by itself.
    pub fn own(&self) -> Option<Habit> {
        let bot = &self.kind.profile.as_ref()?.value;
        let walls = bot.patterns.first()?.value.walls;
        let speed = bot.character.movement.speed;
        let rules = || Turning::pair(walls, speed);
        Habit::new(&self.watch(
            &self.kind,
            SIMULATION.judge.runs.clone(),
            rules,
            None,
            angles,
        )?)
    }

    /// Returns how far from the player the bot is by itself at fixed times of some runs, one after the other. There
    /// is nothing if a run ends early.
    pub fn distances(&self) -> Option<Vec<f32>> {
        self.changed_distances(|_| (), None)
    }

    /// Returns the same with some changes, and another way to keep its distance.
    pub fn changed_distances(
        &self,
        change: impl FnOnce(&mut Bot),
        sweep: Option<Sweep>,
    ) -> Option<Vec<f32>> {
        let mut kind = self.kind.clone();
        let sweep = adapt(&mut kind, change, sweep)?;
        let bot = &kind.profile.as_ref()?.value;
        let walls = bot.patterns.first()?.value.walls;
        let speed = bot.character.movement.speed;
        let rules = || Turning::pair(walls, speed);
        let runs = self.watch(
            &kind,
            SIMULATION.judge.long_runs.clone(),
            rules,
            sweep,
            |actor, _| distances(actor),
        )?;
        let runs: Option<Vec<_>> = runs.into_iter().collect();
        Some(runs?.concat())
    }

    /// Returns how it looks with some changes, other rules by which it turns around, and another way to keep its
    /// distance, if it keeps one.
    pub fn changed<R: Rule>(
        &self,
        change: impl FnOnce(&mut Bot),
        rules: impl Fn() -> [R; 2],
        sweep: Option<Sweep>,
    ) -> Option<Habit> {
        let mut kind = self.kind.clone();
        let sweep = adapt(&mut kind, change, sweep)?;
        Habit::new(&self.watch(&kind, SIMULATION.judge.runs.clone(), rules, sweep, angles)?)
    }

    /// Plays some runs of a bot, and returns what is seen in each.
    fn watch<R: Rule, T>(
        &self,
        kind: &BotKind,
        runs: ops::Range<u64>,
        rules: impl Fn() -> [R; 2],
        sweep: Option<(Sweep, Swing)>,
        see: impl Fn(Actor<R>, [f64; 2]) -> T,
    ) -> Option<Vec<T>> {
        let Place {
            map,
            obstacles,
            pushers,
            ..
        } = &*self.place;
        let role = Role::pushed(kind, pushers.clone(), map, obstacles)?;
        let player = map.player_spawns.first()?.position;
        let manners = |_: &Bot, _: Option<&Pattern>| Manner {
            turns: rules(),
            height: Height::Stopped,
            wings: None,
            legs: None,
            sweep,
            growth: None,
            acts: Arc::default(),
            glider: None,
            hops: None,
            is_raised: false,
        };
        let runs = runs.map(|run| {
            let actor = Actor::new(&role, run, &manners, false, None);
            see(actor, [player.x, player.y])
        });
        Some(runs.collect())
    }
}

/// Changes a bot with one pattern, also how it keeps its distance, if it keeps one. Returns how it does that.
fn adapt(
    kind: &mut BotKind,
    change: impl FnOnce(&mut Bot),
    sweep: Option<Sweep>,
) -> Option<Option<(Sweep, Swing)>> {
    let bot = &mut kind.profile.as_mut()?.value;
    change(bot);
    let pattern = &mut bot.patterns.first_mut()?.value;
    let sweep = sweep.filter(|_| pattern.distance.is_some());
    pattern.distance = sweep.map(|sweep| sweep.ends).or(pattern.distance);
    Some(sweep.zip(pattern.forward))
}

/// Plays a long run. Returns how far from the player the bot is at fixed times, unless it dies before the end.
fn distances<R: Rule>(mut actor: Actor<R>) -> Option<Vec<f32>> {
    let clock = &PHYSICS.clock;
    let mut distances = Vec::with_capacity(clock.frames / clock.sample);
    for start in (0..clock.frames).step_by(clock.sample) {
        distances.push(actor.away() as f32);
        for frame in start..clock.frames.min(start + clock.sample) {
            if actor.step(frame as f64 * clock.frame) {
                return None;
            }
        }
    }
    Some(distances)
}

/// Plays a run until the bot dies. Returns the angles in degrees in which the player sees it at each look.
fn angles<R: Rule>(mut actor: Actor<R>, player: [f64; 2]) -> Vec<f64> {
    let (time, look) = (PHYSICS.clock.frame, SIMULATION.judge.look);
    let frames = (SIMULATION.judge.time / time) as usize;
    let mut angles = Vec::with_capacity(frames.div_ceil(look));
    for start in (0..frames).step_by(look) {
        let place = actor.middle();
        let angle = (place.y - player[1]).atan2(place.x - player[0]);
        angles.push(angle.to_degrees());
        for frame in start..frames.min(start + look) {
            if actor.step(frame as f64 * time) {
                return angles;
            }
        }
    }
    angles
}

#[cfg(test)]
mod tests;
