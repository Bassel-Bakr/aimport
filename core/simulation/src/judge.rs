//! Compares how a bot looks to the player with how it looks if it turns around in another way
//! (docs/porting-followup.md, C-084).
//!
//! The runs are played like those of the app, with every floor, ledge and first direction of the map. That takes
//! longer than the runs in `walls.rs`, so it is only for a few choices.

use crate::SIMULATION;
use geometry::maths::Maths;
use physics::PHYSICS;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::{fmt, ops};

use crate::zones::actor::{Actor, Height, Manner, Manners};
use crate::zones::role::Role;
use contracts::scenario::map::Map;
use contracts::scenario::profiles::{Bot, Pattern, Swing};
use contracts::scenario::{BotKind, Sourced};
use physics::distances::Rise;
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
    pub fn new(runs: &[Vec<f64>]) -> Option<Self> {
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
                ((one + SIMULATION.judge.least).logarithm()
                    - (other + SIMULATION.judge.least).logarithm())
                .abs()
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
    let squares = angles.iter().map(|angle| (angle - mean).whole_power(2));
    (squares.sum::<f64>() / count).sqrt()
}

/// A map in which bots are judged.
pub struct Place {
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
    pub fn new(room: &Room) -> Self {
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
                places: Vec::new(),
                profile: Some(Sourced::unsourced(Bot {
                    patterns: vec![Sourced::unsourced((*pattern).clone())],
                    patterns_once: Vec::new(),
                    ..bot.clone()
                })),
            },
            place: Arc::clone(&place),
        });
        judges.collect()
    }

    /// Returns a judge for a bot with all of its patterns.
    pub fn of(kind: &BotKind, place: Arc<Place>) -> Self {
        let kind = BotKind {
            places: Vec::new(),
            ..kind.clone()
        };
        Self { kind, place }
    }

    /// Returns the same bot with only one of its patterns, if it has that.
    pub fn with_pattern(mut self, number: usize) -> Option<Self> {
        let bot = &mut self.kind.profile.as_mut()?.value;
        let pattern = bot.patterns.get(number)?.clone();
        (bot.patterns, bot.patterns_once) = (vec![pattern], Vec::new());
        Some(self)
    }

    /// Returns the angles in which the player sees the bot in some runs, while it moves in the manner of its game.
    pub fn played<R: Rule>(
        &self,
        manners: Manners<R>,
        runs: ops::Range<u64>,
    ) -> Option<Vec<Vec<f64>>> {
        self.angles(&self.kind, manners, runs)
    }

    /// Returns how far from the player the target of the bot is at fixed times of some long runs, while it moves in the manner of its game.
    pub fn played_far<R: Rule>(
        &self,
        manners: Manners<R>,
        runs: ops::Range<u64>,
    ) -> Option<Vec<Vec<f32>>> {
        self.long(&self.kind, manners, runs)
    }

    /// Returns the angles in which the player sees a bot in the same place, for each run.
    fn angles<R: Rule>(
        &self,
        kind: &BotKind,
        manners: Manners<R>,
        runs: ops::Range<u64>,
    ) -> Option<Vec<Vec<f64>>> {
        self.watch(kind, runs, manners, |player, begin, run| {
            angles(begin(run), player)
        })
    }

    /// Returns the angles in which the player sees the bot by itself, for each run.
    pub fn own(&self) -> Option<Vec<Vec<f64>>> {
        let bot = &self.kind.profile.as_ref()?.value;
        let pattern = &bot.patterns.first()?.value;
        if let Some(observed) = &pattern.observed {
            return Some(observed.angles.to_vec());
        }
        let speed = bot.character.movement.speed;
        let manners =
            |_: &Bot, _: Option<&Pattern>| plain(Turning::pair(pattern.walls, speed), None);
        self.angles(&self.kind, &manners, SIMULATION.judge.runs.clone())
    }

    /// Returns how far from the player the bot is by itself at fixed times of some long runs.
    pub fn distances(&self) -> Option<Vec<Vec<f32>>> {
        let bot = &self.kind.profile.as_ref()?.value;
        let pattern = &bot.patterns.first()?.value;
        let observed = pattern.observed.as_ref();
        if let Some(observed) = observed.filter(|observed| !observed.distances.is_empty()) {
            return Some(observed.distances.to_vec());
        }
        let speed = bot.character.movement.speed;
        let manners =
            |_: &Bot, _: Option<&Pattern>| plain(Turning::pair(pattern.walls, speed), None);
        self.long(&self.kind, &manners, SIMULATION.judge.long_runs.clone())
    }

    /// Returns how far from the player the bot is at fixed times of all long runs with some changes, one run after the other, and another way to keep its distance.
    pub fn changed_distances(
        &self,
        change: impl FnOnce(&mut Bot),
        sweep: Option<Sweep>,
    ) -> Option<Vec<f32>> {
        let runs = SIMULATION.judge.long_runs.clone();
        Some(self.changed_far(change, sweep, runs)?.concat())
    }

    /// Returns the same for each of some long runs.
    pub fn changed_far(
        &self,
        change: impl FnOnce(&mut Bot),
        sweep: Option<Sweep>,
        runs: ops::Range<u64>,
    ) -> Option<Vec<Vec<f32>>> {
        let mut kind = self.kind.clone();
        let sweep = adapt(&mut kind, change, sweep)?;
        let bot = &kind.profile.as_ref()?.value;
        let walls = bot.patterns.first()?.value.walls;
        let speed = bot.character.movement.speed;
        let manners = |_: &Bot, _: Option<&Pattern>| plain(Turning::pair(walls, speed), sweep);
        self.long(&kind, &manners, runs)
    }

    /// Returns the same for the target of the bot, which moves in the manner of its game.
    pub fn played_distances<R: Rule>(&self, manners: Manners<R>) -> Option<Vec<f32>> {
        self.long_distances(&self.kind, manners)
    }

    /// Returns how far from the player the target of a bot is at fixed times of some long runs.
    fn long_distances<R: Rule>(&self, kind: &BotKind, manners: Manners<R>) -> Option<Vec<f32>> {
        let runs = self.long(kind, manners, SIMULATION.judge.long_runs.clone())?;
        Some(runs.concat())
    }

    /// Returns the same for each of some of these runs.
    fn long<R: Rule>(
        &self,
        kind: &BotKind,
        manners: Manners<R>,
        runs: ops::Range<u64>,
    ) -> Option<Vec<Vec<f32>>> {
        let all = &SIMULATION.judge.long_runs;
        let count = all.end - all.start;
        self.watch(kind, runs, manners, |_, begin, run| {
            distances(|life| begin(run + life * count))
        })
    }

    /// Returns where the bot is in each frame of some long runs while it moves from one end of its distance to the other.
    pub fn rises(&self, runs: ops::Range<u64>) -> Option<Vec<Vec<Rise>>> {
        let bot = &self.kind.profile.as_ref()?.value;
        let pattern = &bot.patterns.first()?.value;
        let speed = bot.character.movement.speed;
        let sweep = Sweep::of(pattern);
        let manners =
            |_: &Bot, _: Option<&Pattern>| plain(Turning::pair(pattern.walls, speed), sweep);
        let count = runs.end - runs.start;
        self.watch(&self.kind, runs, &manners, |_, begin, run| {
            let mut rises = Vec::with_capacity(PHYSICS.clock.frames);
            live(
                |life| begin(run + life * count),
                |_, actor| rises.push(actor.stand()),
            );
            rises
        })
    }

    /// Returns the angles in which the player sees it in some runs with some changes, other rules by which it turns around, and another way to keep its
    /// distance, if it keeps one.
    pub fn changed<R: Rule>(
        &self,
        change: impl FnOnce(&mut Bot),
        rules: impl Fn() -> [R; 2],
        sweep: Option<Sweep>,
        runs: ops::Range<u64>,
    ) -> Option<Vec<Vec<f64>>> {
        let mut kind = self.kind.clone();
        let sweep = adapt(&mut kind, change, sweep)?;
        let manners = |_: &Bot, _: Option<&Pattern>| plain(rules(), sweep);
        self.angles(&kind, &manners, runs)
    }

    /// Plays some runs of a bot, and returns what is seen in each: from the place of the player, with something that begins a life
    /// for a seed, and the seed of the run.
    fn watch<R: Rule, T>(
        &self,
        kind: &BotKind,
        runs: ops::Range<u64>,
        manners: Manners<R>,
        see: impl for<'a> Fn([f64; 2], &dyn Fn(u64) -> Actor<'a, R>, u64) -> T,
    ) -> Option<Vec<T>> {
        let Place {
            map,
            obstacles,
            pushers,
            ..
        } = &*self.place;
        let role = Role::pushed(kind, pushers.clone(), map, obstacles)?;
        let player = map.player_spawns.first()?.position;
        let begin = |seed: u64| Actor::new(&role, seed, manners, false, None);
        let runs = runs.map(|run| see([player.x, player.y], &begin, run));
        Some(runs.collect())
    }
}

/// Returns the manner of a bot with rules for turns, and with a way to keep its distance.
fn plain<R>(turns: [R; 2], sweep: Option<(Sweep, Swing)>) -> Manner<R> {
    Manner {
        turns,
        height: Height::Stopped,
        wings: None,
        legs: None,
        bursts: None,
        beat: PHYSICS.clock.frame,
        sweep,
        growth: None,
        acts: Arc::default(),
        glider: None,
        hops: None,
        is_raised: false,
        gait: None,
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

/// Plays a long run. Returns how far from the player the bot is at fixed times.
fn distances<'a, R: Rule + 'a>(begin: impl Fn(u64) -> Actor<'a, R>) -> Vec<f32> {
    let clock = &PHYSICS.clock;
    let mut distances = Vec::with_capacity(clock.frames / clock.sample);
    live(begin, |frame, actor| {
        if frame % clock.sample == 0 {
            distances.push(actor.target_away() as f32);
        }
    });
    distances
}

/// Plays a long run, in which another life follows if the bot dies, and shows the bot in each frame.
fn live<'a, R: Rule + 'a>(
    begin: impl Fn(u64) -> Actor<'a, R>,
    mut see: impl FnMut(usize, &Actor<'a, R>),
) {
    let clock = &PHYSICS.clock;
    let (mut life, mut age) = (0, 0);
    let mut actor = begin(life);
    for frame in 0..clock.frames {
        see(frame, &actor);
        age += 1;
        if actor.step((age - 1) as f64 * clock.frame) {
            (life, age) = (life + 1, 0);
            actor = begin(life);
        }
    }
}

/// Plays a run until the bot dies. Returns the angles in degrees in which the player sees it at each look.
fn angles<R: Rule>(mut actor: Actor<R>, player: [f64; 2]) -> Vec<f64> {
    let (time, look) = (PHYSICS.clock.frame, SIMULATION.judge.look);
    let frames = (SIMULATION.judge.time / time) as usize;
    let mut angles = Vec::with_capacity(frames.div_ceil(look));
    for start in (0..frames).step_by(look) {
        let place = actor.middle();
        let angle = (place.y - player[1]).arctangent_over(place.x - player[0]);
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
