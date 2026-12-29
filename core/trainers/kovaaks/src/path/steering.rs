//! Plays how a bot steers along the waypoints of its path, frame by frame (docs/porting-followup.md,
//! C-051).
//!
//! A bot faces its waypoint from a point below the middle of its body and reaches it with that point,
//! within twice its radius, or three times that while it climbs. It only looks ten times a second whether
//! it has reached it. Each frame it presses one key, ahead, right, left or back, by the angle of its
//! waypoint from where it faces, and the key adds its acceleration to its speed.

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use geometry::maths::Maths;
use std::f64::consts::PI;

use geometry::space::Point;

/// How a bot moves along a path.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Steering {
    /// Highest speed in centimetres a second.
    pub(crate) speed: f64,
    /// Acceleration in centimetres a second squared.
    pub(crate) acceleration: f64,
    /// Friction on the ground, which turns the speed of a bot that walks toward its key.
    pub(crate) friction: f64,
    /// How far below the middle of the body the point lies that reaches a waypoint.
    pub(crate) below: f64,
    /// Distance within which that point reaches a waypoint.
    pub(crate) reach: f64,
    /// Whether the bot flies. If its flight obeys its pitch, it moves up and down along where it faces.
    pub(crate) flies: bool,
    /// Whether the bot rises with its jump key to a waypoint high above it, because its flight does not obey its
    /// pitch.
    pub(crate) climbs: bool,
    /// Where the bot faces.
    pub(crate) faces: Facing,
}

/// Where a bot faces while it follows a path.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Facing {
    /// At its waypoint, turning at most this many degrees a second.
    Waypoint(f64),
    /// At the player, who stands at this point.
    Player(Point),
}

/// A round that a bot went along a path.
#[derive(Debug, Clone)]
pub(crate) struct Round {
    /// Places of the middle of its body, one each 1/60 s.
    pub(crate) points: Vec<Point>,
    /// Its lowest speed once it first had nine tenths of its highest speed, or its highest speed if it
    /// never had that.
    pub(crate) slowest: f64,
}

/// A bot on its way.
struct Mover {
    /// Place of the middle of its body.
    position: Point,
    /// Speed.
    velocity: Point,
    /// Direction where it faces, of length 1.
    facing: Point,
    /// Index of the waypoint that it heads for.
    target: usize,
    /// Whether it climbs.
    climbs: bool,
    /// Frames since it appeared.
    frame: usize,
    /// Whether it has had nine tenths of its highest speed.
    sped: bool,
}

/// What a bot did in one round.
struct Lap {
    /// Kept places of the middle of its body.
    points: Vec<Point>,
    /// Its lowest speed once it was fast.
    slowest: f64,
    /// Its highest speed.
    fastest: f64,
    /// Time of the round in seconds.
    time: f64,
}

impl Steering {
    /// Lets a bot go from its spawn point along waypoints that it follows in a loop. Returns the round that it goes
    /// once it has settled, or the one in which a run ends before that, and nothing if it does not come round
    /// within a few rounds of time.
    pub(crate) fn play(
        &self,
        waypoints: &[Point],
        spawn: Point,
        run: Option<f64>,
    ) -> Option<Round> {
        let first = *waypoints.first()?;
        let mut through = waypoints.to_vec();
        through.insert(0, spawn);
        let time = KOVAAKS.path_steering.rounds_of_time * round_length(&through) / self.speed;
        let moves = self.speed > 0.0 && self.acceleration > 0.0;
        let limit = moves.then_some((time / KOVAAKS.path_steering.frame).ceil() as usize)?;
        let mut mover = Mover::new(spawn, first);
        let mut lap = self.lap(&mut mover, waypoints, limit)?;
        let mut played = lap.time;
        for _ in 1..KOVAAKS.path_steering.settled {
            if run.is_some_and(|run| played >= run) {
                break;
            }
            lap = self.lap(&mut mover, waypoints, limit)?;
            played += lap.time;
        }
        Some(lap.round())
    }

    /// Lets a bot go until it heads for the first waypoint again, within a number of frames.
    fn lap(&self, mover: &mut Mover, waypoints: &[Point], limit: usize) -> Option<Lap> {
        let mut lap = Lap::new();
        for frame in 0..limit {
            if frame % KOVAAKS.path_steering.kept == 0 {
                lap.points.push(mover.position);
            }
            lap.watch(mover, self.speed);
            self.step(mover, waypoints[mover.target]);
            mover.frame += 1;
            if mover.frame.is_multiple_of(KOVAAKS.path_steering.checked)
                && self.arrives(mover, waypoints[mover.target])
                && mover.move_on(waypoints.len())
            {
                lap.time = (frame + 1) as f64 * KOVAAKS.path_steering.frame;
                return Some(lap);
            }
        }
        None
    }

    /// Moves a bot on by a frame toward its waypoint. It turns after its key has moved it.
    fn step(&self, mover: &mut Mover, target: Point) {
        let way = target - mover.position;
        mover.climbs = self.climbs && pitch(way) > KOVAAKS.path_steering.climb;
        let key = self.key(mover, way);
        let below = way + Point::new(0.0, 0.0, self.below);
        mover.facing = self.turn(mover.facing, below, mover.position);
        mover.velocity = self.accelerate(mover.velocity, key);
        mover.position = mover.position + mover.velocity * KOVAAKS.path_steering.frame;
    }

    /// Tells whether a bot reaches its waypoint.
    fn arrives(&self, mover: &Mover, target: Point) -> bool {
        let gap = target - mover.position + Point::new(0.0, 0.0, self.below);
        let reach = if mover.climbs {
            self.reach * KOVAAKS.path_steering.climb_reach
        } else {
            self.reach
        };
        gap.length() <= reach || level(gap).length() <= reach / 2.0
    }

    /// Returns where a bot faces after a frame, from where it faced, the way to its waypoint and its
    /// place.
    fn turn(&self, facing: Point, way: Point, position: Point) -> Point {
        match self.faces {
            Facing::Waypoint(rate) => turn_toward(
                facing,
                way.unit(),
                (rate * KOVAAKS.path_steering.frame).to_radians(),
            ),
            Facing::Player(player) => turn_toward(facing, (player - position).unit(), PI),
        }
    }

    /// Returns the direction of the key that a bot presses, by the angle on the level of the way to its
    /// waypoint from where it faces.
    fn key(&self, mover: &Mover, way: Point) -> Point {
        let facing = mover.facing;
        let ahead = level(facing).unit();
        let right = right_of(facing);
        let is_tilted = self.flies && (!self.climbs || mover.climbs);
        let along = if is_tilted { facing } else { ahead };
        let angle = level(way)
            .dot(right)
            .arctangent_over(level(way).dot(ahead))
            .to_degrees();
        match angle.abs() {
            magnitude if magnitude <= KOVAAKS.path_steering.ahead => along,
            magnitude if magnitude <= KOVAAKS.path_steering.sideways => right * angle.signum(),
            _ => along * -1.0,
        }
    }

    /// Returns the speed of a bot after a frame in which it presses a key.
    fn accelerate(&self, velocity: Point, key: Point) -> Point {
        let (friction, drag) = if self.flies {
            (KOVAAKS.path_steering.drag, KOVAAKS.path_steering.drag)
        } else {
            (self.friction, 0.0)
        };
        let share = (KOVAAKS.path_steering.frame * friction).min(1.0);
        let turned = velocity - (velocity - key * velocity.length()) * share;
        let sped = turned * (1.0 - drag * KOVAAKS.path_steering.frame)
            + key * (self.acceleration * KOVAAKS.path_steering.frame);
        let sped = if self.flies { sped } else { level(sped) };
        if sped.length() > self.speed {
            sped.unit() * self.speed
        } else {
            sped
        }
    }
}

impl Mover {
    /// Places a bot at its spawn point, facing its first waypoint.
    fn new(spawn: Point, first: Point) -> Self {
        let facing = (first - spawn).unit();
        Self {
            position: spawn,
            velocity: Point::default(),
            facing: if facing.length() > 0.0 {
                facing
            } else {
                Point::new(1.0, 0.0, 0.0)
            },
            target: 0,
            climbs: false,
            frame: 0,
            sped: false,
        }
    }

    /// Lets a bot head for its next waypoint, and tells whether that is the first one again.
    fn move_on(&mut self, count: usize) -> bool {
        self.target = (self.target + 1) % count;
        self.target == 0
    }
}

impl Lap {
    /// Starts a round.
    fn new() -> Self {
        Self {
            points: Vec::new(),
            slowest: f64::INFINITY,
            fastest: 0.0,
            time: 0.0,
        }
    }

    /// Takes note of the speed of a bot.
    fn watch(&mut self, mover: &mut Mover, highest: f64) {
        let speed = mover.velocity.length();
        mover.sped |= speed >= KOVAAKS.path_steering.full * highest;
        self.fastest = self.fastest.max(speed);
        if mover.sped {
            self.slowest = self.slowest.min(speed);
        }
    }

    /// Ends a round.
    fn round(self) -> Round {
        Round {
            points: self.points,
            slowest: self.slowest.min(self.fastest),
        }
    }
}

/// Returns the length of a way along points that comes back to the first one.
pub(crate) fn round_length(points: &[Point]) -> f64 {
    let ends = points.iter().zip(points.iter().cycle().skip(1));
    ends.map(|(one, other)| (*other - *one).length()).sum()
}

/// Turns a direction toward another by at most an angle in radians. Without another, it stays.
fn turn_toward(from: Point, to: Point, most: f64) -> Point {
    if to.length() == 0.0 {
        return from;
    }
    let cosine = from.dot(to).clamp(-1.0, 1.0);
    if cosine.arccosine() <= most {
        return to;
    }
    let across = [to - from * cosine, right_of(from)]
        .into_iter()
        .map(Point::unit)
        .find(|across| across.length() > 0.0)
        .unwrap_or(Point::new(1.0, 0.0, 0.0));
    (from * most.cosine() + across * most.sine()).unit()
}

/// Returns the level direction to the right of a direction, or nothing if it points straight up or
/// down.
fn right_of(direction: Point) -> Point {
    let level = level(direction).unit();
    Point::new(-level.y, level.x, 0.0)
}

/// Returns the level part of a way.
pub(crate) fn level(way: Point) -> Point {
    Point::new(way.x, way.y, 0.0)
}

/// Returns the angle of a way above the level, in degrees.
pub(crate) fn pitch(way: Point) -> f64 {
    way.z.arctangent_over(level(way).length()).to_degrees()
}
