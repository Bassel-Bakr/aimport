//! How bots keep their distance from a player who stands still, and how to compare two of them.
//!
//! Runs are played frame by frame, because the speed of a bot changes in each, and several at once.
//! Their distances are written down at fixed times and compared like heights. All chance comes from
//! fixed seeds, so everything here gives the same result each time and on each computer.

pub mod crossing;

use std::{array, ops};

use crate::heights::dice::Dice;
use crate::heights::look::{Counts, Look, Scales};
use crate::heights::{LENGTH, STEP};
use contracts::scenario::profiles::{Movement, Pattern, Range, Swing};

/// Number of runs that are played at once.
const LANES: usize = 4;

/// Something for each of these runs.
type Lanes<T> = [T; LANES];

/// Number of frames between two distances that are written down.
pub const SAMPLE: usize = 12;

/// Seconds of a frame.
pub const FRAME: f64 = STEP / SAMPLE as f64;

/// Number of frames of a run.
pub const FRAMES: usize = LENGTH * SAMPLE;

/// Where the numbers of the dice of each run begin.
pub const SPREAD: u64 = 0xD1B5_4A32_D192_ED03;

/// Part of the distance that counts, from its near end. Bots rarely get farther if there is no end.
const DEEPEST: f64 = 1500.0;

/// Smallest size of a distance to which differences are compared.
const SMALLEST: f64 = 200.0;

/// How much room before and behind the distance is looked at, as a share of its size.
const MARGIN: f64 = 0.25;

/// Highest values that a first look at a bot tells apart: its speed and the time of a move.
const FIRST_SCALES: [f64; 2] = [3000.0, 60.0];

/// The same for all others, as multiples of the means in the first one.
const SCALES: [f64; 2] = [4.0, 5.0];

/// Shortest length, so that each has a direction.
const SHORTEST: f32 = 1e-3;

/// Where a bot moves by its keys for ahead and back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// To the player.
    Ahead,
    /// Neither ahead nor back.
    Level,
    /// Away from the player.
    Back,
}

impl Way {
    /// Returns the opposite way.
    pub fn opposite(self) -> Self {
        match self {
            Self::Ahead => Self::Back,
            Self::Level => Self::Level,
            Self::Back => Self::Ahead,
        }
    }
}

/// How a body moves on the ground or in the air, as in the Unreal Engine. The speeds are for each [`Way`].
#[derive(Debug, Clone, Copy)]
pub struct Body {
    /// Acceleration.
    pub acceleration: f64,
    /// Friction, which turns the speed to the direction of the keys.
    pub friction: f64,
    /// Friction without a key.
    pub braking: f64,
    /// Deceleration without a key.
    pub deceleration: f64,
    /// Highest speeds.
    pub speeds: [f64; 3],
    /// How far it moves ahead and back for each part sideways, if it does both at once.
    pub parts: [f64; 2],
}

impl Body {
    /// Returns the body of a bot with this highest speed, which may move to the sides as well.
    pub fn new(movement: &Movement, speed: f64, is_diagonal: bool) -> Self {
        let directions = movement.directions;
        let back = if is_diagonal {
            directions.back_sideways
        } else {
            directions.back
        };
        let speeds = [1.0, directions.sideways, back].map(|factor| speed * factor);
        let parts = [directions.ahead_part, directions.back_part];
        if movement.floats() {
            Self::in_air(movement, speeds, parts)
        } else {
            Self::on_ground(movement, speeds, parts)
        }
    }

    /// Returns the body of a bot that walks.
    fn on_ground(movement: &Movement, speeds: [f64; 3], parts: [f64; 2]) -> Self {
        Self {
            acceleration: movement.acceleration,
            friction: movement.friction,
            braking: movement.friction * movement.braking_friction,
            deceleration: movement.braking_deceleration,
            speeds,
            parts,
        }
    }

    /// Returns the body of a bot that is always in the air. If it flies, the friction there does not turn it.
    fn in_air(movement: &Movement, speeds: [f64; 3], parts: [f64; 2]) -> Self {
        let friction = movement.air_friction;
        Self {
            acceleration: movement.acceleration * movement.air_control,
            friction: movement.flight.map_or(friction, |_| 0.0),
            braking: friction * movement.braking_friction,
            deceleration: 0.0,
            speeds,
            parts,
        }
    }
}

/// A bot that keeps its distance, and moves ahead and back by itself.
#[derive(Debug, Clone, Copy)]
pub struct Keeper {
    /// Its body.
    pub body: Body,
    /// The distance.
    pub distance: Range,
    /// Its own movement ahead and back, which has no pauses.
    pub swing: Swing,
    /// Its own movement to the sides.
    pub sideways: Option<Swing>,
}

impl Keeper {
    /// Returns the bot for a movement pattern, if it is one.
    pub fn new(pattern: &Pattern, movement: &Movement) -> Option<Self> {
        let distance = pattern.distance?;
        let moves =
            |swing: &Swing| swing.there.max > 0.0 && swing.back.max > 0.0 && swing.pause.max == 0.0;
        let swing = pattern.forward.filter(moves)?;
        let speed = movement.speed * pattern.mean_speed();
        let body = Body::new(movement, speed, pattern.sideways.is_some());
        body.speeds
            .iter()
            .all(|speed| *speed > 0.0)
            .then_some(Self {
                body,
                distance,
                swing,
                sideways: pattern.sideways,
            })
    }
}

/// Decides in each frame where a bot moves.
pub trait Rule {
    /// Takes the number of the frame, its time and the distance from the player, and returns the way of
    /// the bot.
    fn way(&mut self, frame: usize, now: f64, away: f64) -> Way;
}

/// The rule of a bot that moves back to its distance while it is outside, and whose own times go on
/// there.
#[derive(Debug)]
pub struct Returning {
    /// The distance.
    distance: Range,
    /// Its own movement.
    swing: Swing,
    /// Its own way.
    way: Way,
    /// When the time for that is over.
    until: f64,
    /// The chance for the times.
    dice: Dice,
}

impl Returning {
    /// Begins a run.
    pub fn new(distance: Range, swing: Swing, mut dice: Dice) -> Self {
        let way = first_way(&mut dice);
        Self {
            distance,
            swing,
            way,
            until: draw(time_of(&swing, way), &mut dice),
            dice,
        }
    }
}

impl Rule for Returning {
    fn way(&mut self, _: usize, now: f64, away: f64) -> Way {
        if now >= self.until {
            self.way = self.way.opposite();
            self.until = now + draw(time_of(&self.swing, self.way), &mut self.dice);
        }
        if away > self.distance.max {
            Way::Ahead
        } else if away < self.distance.min {
            Way::Back
        } else {
            self.way
        }
    }
}

/// Returns the first way of a run.
pub fn first_way(dice: &mut Dice) -> Way {
    if dice.roll() < 0.5 {
        Way::Ahead
    } else {
        Way::Back
    }
}

/// Returns how long a bot moves one way.
pub fn time_of(swing: &Swing, way: Way) -> Range {
    if way == Way::Ahead {
        swing.there
    } else {
        swing.back
    }
}

/// Draws a time.
pub fn draw(time: Range, dice: &mut Dice) -> f64 {
    dice.span([time.min, time.max])
}

/// Some runs of a bot, for which only the rule and the body differ between those that are compared.
#[derive(Debug)]
pub struct Course {
    /// Where the numbers of the dice of each run begin, and how far from the player the bot starts in it.
    runs: Vec<(u64, f64)>,
    /// Which way to the side the bot moves in each frame of each group of runs: -1, 0 or 1.
    sides: Vec<Lanes<i8>>,
    /// How distances are looked at.
    gauge: Gauge,
    /// What the runs look like with the rule of the bot in the source.
    goal: View,
}

impl Course {
    /// Plays some runs, from a number on, for a bot that starts in this distance, or else anywhere in the
    /// one that it keeps. There is nothing to compare if it never turns around.
    pub fn new(keeper: &Keeper, start: Option<Range>, runs: ops::Range<u64>) -> Option<Self> {
        let rule = |dice| Returning::new(keeper.distance, keeper.swing, dice);
        Self::with(keeper, start, runs, rule)
    }

    /// Does the same for a bot that moves ahead and back by another rule.
    pub fn with<R: Rule>(
        keeper: &Keeper,
        start: Option<Range>,
        runs: ops::Range<u64>,
        rule: impl Fn(Dice) -> R,
    ) -> Option<Self> {
        let Range { min, max } = keeper.distance;
        let deepest = max.min(min + DEEPEST);
        let start = start.unwrap_or(Range::new(min, deepest));
        let runs = runs.map(|run| {
            let seed = run.wrapping_mul(SPREAD);
            (seed, draw(start, &mut Dice(seed ^ 1)))
        });
        let runs: Vec<_> = runs.collect();
        let sides = runs.as_chunks::<LANES>().0.iter().flat_map(|group| {
            let sides: Lanes<_> = array::from_fn(|lane| sides(keeper.sideways, group[lane].0 ^ 2));
            (0..FRAMES).map(move |frame| array::from_fn(|lane| sides[lane][frame]))
        });
        let mut course = Self {
            sides: sides.collect(),
            runs,
            gauge: Gauge::new(keeper.distance),
            goal: View::default(),
        };
        let mut tape = Tape::default();
        course.play(&mut tape, &keeper.body, 0..course.groups(), rule);
        let look = course.gauge.adapted(&tape.distances)?;
        course.goal = View {
            look: Some(look),
            aside: tape.aside(),
        };
        Some(course)
    }

    /// Returns the number of groups of runs.
    pub fn groups(&self) -> usize {
        self.runs.len() / LANES
    }

    /// Returns how far the runs on a tape are from those of the bot with its own rule, as a share. It is
    /// the mean of all differences that heights have, and of that between the speeds to the sides.
    pub fn gap(&self, tape: &Tape) -> f64 {
        let goal = self.goal.look.as_ref().expect("the bot has been played");
        let aside = (tape.aside() - self.goal.aside).abs() / self.goal.aside.max(1.0);
        (self.gauge.gap(&tape.distances, goal) + aside) / 8.0
    }

    /// Plays some groups of runs, each with a new rule, and writes them to a tape.
    pub fn play<R: Rule>(
        &self,
        tape: &mut Tape,
        body: &Body,
        groups: ops::Range<usize>,
        rule: impl Fn(Dice) -> R,
    ) {
        let offset = self.gauge.offset() as f32;
        for group in groups {
            let runs: Lanes<_> = array::from_fn(|lane| self.runs[group * LANES + lane]);
            let mut rules = runs.map(|(seed, _)| rule(Dice(seed)));
            let mut walkers = Walkers::new(body, runs.map(|(_, start)| start as f32));
            let first = tape.distances.len();
            tape.distances.resize(first + LANES * LENGTH, 0.0);
            for (frame, sides) in self.sides[group * FRAMES..][..FRAMES].iter().enumerate() {
                if frame.is_multiple_of(SAMPLE) {
                    for (lane, away) in walkers.away.iter().enumerate() {
                        let place = first + lane * LENGTH + frame / SAMPLE;
                        tape.distances[place] = away - offset;
                    }
                }
                let now = frame as f64 * FRAME;
                let ways = array::from_fn(|lane| {
                    let away = f64::from(walkers.away[lane]);
                    rules[lane].way(frame, now, away)
                });
                walkers.step(ways, *sides);
            }
            tape.ways_aside += walkers
                .ways_aside
                .iter()
                .copied()
                .map(f64::from)
                .sum::<f64>();
        }
    }

    /// Returns a place from its share of the size, counted from the near end.
    pub fn place(&self, share: f64) -> f64 {
        (self.gauge.near + share * self.gauge.size).max(0.0)
    }

    /// Returns the share of the size at which a place is.
    pub fn share(&self, place: f64) -> f64 {
        (place - self.gauge.near) / self.gauge.size
    }
}

/// How distances are looked at. They are counted from some place before the near end.
#[derive(Debug)]
struct Gauge {
    /// The near end of the distance.
    near: f64,
    /// Size of the distance.
    size: f64,
    /// The highest values that are told apart.
    scales: Scales,
}

impl Gauge {
    /// Returns the one for a bot that keeps a distance.
    fn new(distance: Range) -> Self {
        let Range { min, max } = distance;
        let size = (max.min(min + DEEPEST) - min).max(SMALLEST);
        let [speed, time] = FIRST_SCALES;
        let room = size * (1.0 + 2.0 * MARGIN);
        Self {
            near: min,
            size,
            scales: Scales { room, speed, time },
        }
    }

    /// Returns the place from which distances are counted.
    fn offset(&self) -> f64 {
        self.near - MARGIN * self.size
    }

    /// Adapts the scales to some distances, and returns what these look like. There is nothing to compare if the
    /// bot never turns around.
    fn adapted(&mut self, distances: &[f32]) -> Option<Look> {
        let [speed, way, time] = self.look(distances).means;
        self.scales.speed = SCALES[0] * speed;
        self.scales.time = SCALES[1] * time;
        (speed > 0.0 && way > 0.0).then(|| self.look(distances))
    }

    /// Returns what some distances look like.
    fn look(&self, distances: &[f32]) -> Look {
        let margin = MARGIN * self.size;
        let mut counts = Counts::new();
        counts.add(distances, [margin, margin + self.size], &self.scales);
        counts.look()
    }

    /// Returns how far some distances are from others.
    fn gap(&self, distances: &[f32], goal: &Look) -> f64 {
        self.look(distances).gap(goal, &self.scales)
    }
}

/// Compares the distances of a bot in runs that something else has played, such as in its room. Each run has
/// [`LENGTH`] distances, with [`STEP`] seconds between them.
#[derive(Debug)]
pub struct Yardstick {
    /// How the distances are looked at.
    gauge: Gauge,
    /// What those of the bot look like by itself.
    goal: Look,
}

impl Yardstick {
    /// Returns the one for a bot that keeps a distance and is in these distances by itself, if it turns around.
    pub fn new(distance: Range, own: &[f32]) -> Option<Self> {
        let mut gauge = Gauge::new(distance);
        let goal = gauge.adapted(&counted(own, &gauge))?;
        Some(Self { gauge, goal })
    }

    /// Returns how far other distances are from those, as a share.
    pub fn gap(&self, distances: &[f32]) -> f64 {
        self.gauge.gap(&counted(distances, &self.gauge), &self.goal) / 7.0
    }
}

/// Returns distances as a gauge counts them.
fn counted(distances: &[f32], gauge: &Gauge) -> Vec<f32> {
    let offset = gauge.offset() as f32;
    distances.iter().map(|away| away - offset).collect()
}

/// What some runs look like.
#[derive(Debug, Default)]
struct View {
    /// Their distances, if they have been played.
    look: Option<Look>,
    /// The mean speed to the sides.
    aside: f64,
}

/// What is written down of some runs.
#[derive(Debug, Default)]
pub struct Tape {
    /// The distances of each run, counted from some place before the near end.
    distances: Vec<f32>,
    /// The sum of the ways to the sides of all runs.
    ways_aside: f64,
}

impl Tape {
    /// Returns the mean speed to the sides.
    fn aside(&self) -> f64 {
        self.ways_aside / (self.distances.len() as f64 * STEP)
    }
}

/// Returns which way to the side a bot moves in each frame of a run.
fn sides(swing: Option<Swing>, seed: u64) -> Vec<i8> {
    let Some(swing) = swing else {
        return vec![0; FRAMES];
    };
    let mut dice = Dice(seed);
    let mut side = if dice.roll() < 0.5 { 1 } else { -1 };
    let mut sides = Vec::with_capacity(FRAMES);
    while sides.len() < FRAMES {
        let time = if side > 0 { swing.there } else { swing.back };
        let [moves, rests] = [time, swing.pause].map(|time| draw(time, &mut dice) / FRAME);
        for (side, frames) in [(side, moves.max(1.0)), (0, rests)] {
            let end = sides.len() + frames.ceil() as usize;
            sides.resize(end.min(FRAMES), side);
        }
        side = -side;
    }
    sides
}

/// The bodies of a group of runs, which move around the player. The direction away from the player is the
/// first one of their own, and that to the side is the second one.
#[derive(Debug)]
struct Walkers {
    /// Their distances from the player.
    away: Lanes<f32>,
    /// Their speeds in both directions.
    speed: [Lanes<f32>; 2],
    /// How far they have moved to the sides.
    ways_aside: Lanes<f32>,
    /// The direction of the keys for each [`Way`], with the one side, none, and the other one.
    keys: [[[f32; 2]; 3]; 3],
    /// The highest speed for each [`Way`].
    speeds: [f32; 3],
    /// The speed that they gain in a frame.
    gain: f32,
    /// The share of their speed that friction turns in a frame.
    turned: f32,
    /// The share of their speed that is left after a frame without a key.
    kept: f32,
    /// The speed that they lose besides in such a frame.
    lost: f32,
}

impl Walkers {
    /// Returns bodies that start without speed.
    fn new(body: &Body, away: Lanes<f32>) -> Self {
        let [ahead, back] = body.parts;
        let keys = [(-1.0, ahead), (0.0, 1.0), (1.0, back)].map(|(way, part)| {
            let part = way * part;
            let length = part.hypot(1.0);
            let keys = [
                [part / length, -1.0 / length],
                [way, 0.0],
                [part / length, 1.0 / length],
            ];
            keys.map(|keys| keys.map(|key| key as f32))
        });
        Self {
            away,
            speed: [[0.0; LANES]; 2],
            ways_aside: [0.0; LANES],
            keys,
            speeds: body.speeds.map(|speed| speed as f32),
            gain: (body.acceleration * FRAME) as f32,
            turned: (body.friction * FRAME).min(1.0) as f32,
            kept: (1.0 - body.braking * FRAME).max(0.0) as f32,
            lost: (body.deceleration * FRAME) as f32,
        }
    }

    /// Moves for a frame. Each step is worked out for all runs, so the compiler can do that at once.
    #[inline]
    fn step(&mut self, ways: Lanes<Way>, sides: Lanes<i8>) {
        let frame = FRAME as f32;
        let keys = each(|lane| self.keys[ways[lane] as usize][(sides[lane] + 1) as usize]);
        let most = each(|lane| self.speeds[ways[lane] as usize]);
        let [along, aside] = [0, 1].map(|part| each(|lane| keys[lane][part]));
        let [out, round] = self.speed;
        let old = lengths(&out, &round);
        let slowed = each(|lane| (old[lane] * self.kept - self.lost).max(0.0) / old[lane]);
        let pull = |speed: &Lanes<f32>, key: &Lanes<f32>| {
            each(|lane| {
                let turned = (speed[lane] - key[lane] * old[lane]) * self.turned;
                speed[lane] - turned + key[lane] * self.gain
            })
        };
        let rests = each(|lane| along[lane] == 0.0 && aside[lane] == 0.0);
        let [pulled_out, pulled_round] = [pull(&out, &along), pull(&round, &aside)];
        let out = each(|lane| {
            if rests[lane] {
                out[lane] * slowed[lane]
            } else {
                pulled_out[lane]
            }
        });
        let round = each(|lane| {
            if rests[lane] {
                round[lane] * slowed[lane]
            } else {
                pulled_round[lane]
            }
        });
        let new = lengths(&out, &round);
        let scale = each(|lane| (most[lane] / new[lane]).min(1.0));
        let [out, round] = [
            each(|lane| out[lane] * scale[lane]),
            each(|lane| round[lane] * scale[lane]),
        ];
        let [ahead, beside] = [
            each(|lane| self.away[lane] + out[lane] * frame),
            each(|lane| round[lane] * frame),
        ];
        self.away = lengths(&ahead, &beside);
        let [cos, sin] = [
            each(|lane| ahead[lane] / self.away[lane]),
            each(|lane| beside[lane] / self.away[lane]),
        ];
        self.speed = [
            each(|lane| out[lane] * cos[lane] + round[lane] * sin[lane]),
            each(|lane| round[lane] * cos[lane] - out[lane] * sin[lane]),
        ];
        self.ways_aside = each(|lane| self.ways_aside[lane] + beside[lane].abs());
    }
}

/// Works out something for each run that is played at once.
#[inline(always)]
fn each<T>(work: impl Fn(usize) -> T) -> Lanes<T> {
    array::from_fn(work)
}

/// Returns the lengths of ways with two parts, which are never 0.
#[inline(always)]
fn lengths(one: &Lanes<f32>, other: &Lanes<f32>) -> Lanes<f32> {
    each(|lane| {
        let square = one[lane] * one[lane] + other[lane] * other[lane];
        square.max(SHORTEST * SHORTEST).sqrt()
    })
}

#[cfg(test)]
mod tests;
