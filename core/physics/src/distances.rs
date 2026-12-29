//! How bots keep their distance from a player who stands still, and how to compare two of them.
//!
//! Runs are played frame by frame, because the speed of a bot changes in each, and several at once.
//! Their distances are written down at fixed times and compared like heights. All chance comes from
//! fixed seeds, so everything here gives the same result each time and on each computer.

pub mod crossing;
mod walkers;

use crate::PHYSICS;
use std::{array, ops};

use crate::heights::dice::Dice;
use crate::heights::look::{Counts, Look, Scales};

use contracts::scenario::profiles::{Movement, Pattern, Range, Swing};

/// Number of runs that are played at once.
const LANES: usize = 4;

/// Something for each of these runs.
type Lanes<T> = [T; LANES];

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
    /// How its speed changes while it falls.
    pub falling: Falling,
}

/// How the level speed of a body changes while it jumps and falls, as in the Unreal Engine.
#[derive(Debug, Clone, Copy)]
pub struct Falling {
    /// Acceleration by its keys.
    pub acceleration: f64,
    /// The same while it is slow.
    pub slow: f64,
    /// Friction. It only brakes a body that is faster than its keys make it.
    pub braking: f64,
}

impl Falling {
    /// Returns how a character falls.
    fn new(movement: &Movement) -> Self {
        let control = movement.air_control;
        let boosted = if movement.rules.keeps_control {
            control
        } else {
            (control * PHYSICS.walking.boost).clamp(control, 1.0_f64.max(control))
        };
        Self {
            acceleration: movement.acceleration * control,
            slow: movement.acceleration * boosted,
            braking: movement.air_friction * movement.braking_friction,
        }
    }
}

/// Where a bot is in a frame of a run while it jumps and falls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rise {
    /// How far its middle is above that of the player.
    pub above: f32,
    /// Whether it stands.
    pub stands: bool,
}

impl Rise {
    /// Where a bot is that never jumps.
    const NONE: Self = Self {
        above: 0.0,
        stands: true,
    };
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
            falling: Falling::new(movement),
        }
    }

    /// Returns the body of a bot that is always in the air.
    fn in_air(movement: &Movement, speeds: [f64; 3], parts: [f64; 2]) -> Self {
        let friction = movement.air_friction;
        Self {
            acceleration: movement.acceleration * movement.air_control,
            friction,
            braking: friction * movement.braking_friction,
            deceleration: 0.0,
            speeds,
            parts,
            falling: Falling::new(movement),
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
            until: draw(swing.first.unwrap_or(time_of(&swing, way)), &mut dice),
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
        if away < self.distance.min {
            Way::Back
        } else if away > self.distance.max {
            Way::Ahead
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
    /// Where the bot is in each frame of each group of runs while it jumps, if it does.
    rises: Vec<Lanes<Rise>>,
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
        Self::with(keeper, start, runs, &[], rule)
    }

    /// Does the same for a bot that moves ahead and back by another rule. If it jumps, it does so like in some other runs,
    /// which have where it is in each frame and are used in turns.
    pub fn with<R: Rule>(
        keeper: &Keeper,
        start: Option<Range>,
        runs: ops::Range<u64>,
        jumps: &[Vec<Rise>],
        rule: impl Fn(Dice) -> R,
    ) -> Option<Self> {
        let Range { min, max } = keeper.distance;
        let deepest = max.min(min + PHYSICS.distances.deepest);
        let start = start.unwrap_or(Range::new(min, deepest));
        let runs = runs.map(|run| {
            let seed = run.wrapping_mul(PHYSICS.distances.spread);
            (seed, draw(start, &mut Dice(seed ^ 1)))
        });
        let runs: Vec<_> = runs.collect();
        let sides = runs.as_chunks::<LANES>().0.iter().flat_map(|group| {
            let sides: Lanes<_> = array::from_fn(|lane| sides(keeper.sideways, group[lane].0 ^ 2));
            (0..PHYSICS.clock.frames).map(move |frame| array::from_fn(|lane| sides[lane][frame]))
        });
        let mut course = Self {
            sides: sides.collect(),
            rises: rises(jumps, runs.len()),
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
        let size = (max.min(min + PHYSICS.distances.deepest) - min).max(PHYSICS.distances.smallest);
        let [speed, time] = PHYSICS.distances.first_scales;
        let room = size * (1.0 + 2.0 * PHYSICS.distances.margin);
        Self {
            near: min,
            size,
            scales: Scales { room, speed, time },
        }
    }

    /// Returns the place from which distances are counted.
    fn offset(&self) -> f64 {
        self.near - PHYSICS.distances.margin * self.size
    }

    /// Adapts the scales to some distances, and returns what these look like. There is nothing to compare if the
    /// bot never turns around.
    fn adapted(&mut self, distances: &[f32]) -> Option<Look> {
        let [speed, way, time] = self.look(distances).means;
        self.scales.speed = PHYSICS.distances.scales[0] * speed;
        self.scales.time = PHYSICS.distances.scales[1] * time;
        (speed > 0.0 && way > 0.0).then(|| self.look(distances))
    }

    /// Returns what some distances look like.
    fn look(&self, distances: &[f32]) -> Look {
        let margin = PHYSICS.distances.margin * self.size;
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
        self.ways_aside / (self.distances.len() as f64 * PHYSICS.clock.step)
    }
}

/// Returns where a bot is in each frame of each group of this many runs if it jumps like in some others.
fn rises(jumps: &[Vec<Rise>], runs: usize) -> Vec<Lanes<Rise>> {
    let groups = if jumps.is_empty() { 0 } else { runs / LANES };
    let frames = (0..groups).flat_map(|group| {
        let runs: Lanes<_> = array::from_fn(|lane| &jumps[(group * LANES + lane) % jumps.len()]);
        (0..PHYSICS.clock.frames)
            .map(move |frame| runs.map(|run| run.get(frame).copied().unwrap_or(Rise::NONE)))
    });
    frames.collect()
}

/// Returns which way to the side a bot moves in each frame of a run.
fn sides(swing: Option<Swing>, seed: u64) -> Vec<i8> {
    let Some(swing) = swing else {
        return vec![0; PHYSICS.clock.frames];
    };
    let mut dice = Dice(seed);
    let mut side = if dice.roll() < 0.5 { 1 } else { -1 };
    let mut sides = Vec::with_capacity(PHYSICS.clock.frames);
    while sides.len() < PHYSICS.clock.frames {
        let time = if side > 0 { swing.there } else { swing.back };
        let [moves, rests] =
            [time, swing.pause].map(|time| draw(time, &mut dice) / PHYSICS.clock.frame);
        for (side, frames) in [(side, moves.max(1.0)), (0, rests)] {
            let end = sides.len() + frames.ceil() as usize;
            sides.resize(end.min(PHYSICS.clock.frames), side);
        }
        side = -side;
    }
    sides
}

#[cfg(test)]
mod tests;
