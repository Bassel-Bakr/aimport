//! Plays how a bot steers along the waypoints of its path, frame by frame (docs/porting-followup.md,
//! C-051).
//!
//! A bot heads for its waypoint from the middle of its body and reaches it with a point below that,
//! within twice its radius, or three times that while it climbs. Each frame it presses one key, ahead,
//! right, left or back, by the angle of its waypoint from where it faces, and the key adds its
//! acceleration to its speed.

use std::f64::consts::PI;

use crate::model::space::Point;

/// Time of a frame in seconds.
const FRAME: f64 = 1.0 / 240.0;

/// Frames from one kept point to the next, so that a point is kept each 1/60 s.
const KEPT: usize = 4;

/// Angle in degrees above the level from which a bot that flies climbs.
const CLIMB: f64 = 30.0;

/// Factor of the reach while a bot climbs.
const CLIMB_REACH: f64 = 3.0;

/// Widest angle in degrees between a waypoint and where a bot faces at which it presses ahead.
const AHEAD: f64 = 45.0;

/// Widest angle in degrees at which it presses right or left. Beyond that it presses back.
const SIDEWAYS: f64 = 135.0;

/// Rounds of time within which a bot has to come round.
const ROUNDS_OF_TIME: f64 = 4.0;

/// Share of its highest speed from which the slowest speed of a bot counts.
pub(super) const FULL: f64 = 0.9;

/// How a bot moves along a path.
#[derive(Debug, Clone, Copy)]
pub(super) struct Steering {
    /// Highest speed in centimetres a second.
    pub speed: f64,
    /// Acceleration in centimetres a second squared.
    pub acceleration: f64,
    /// Friction on the ground, which turns the speed of a bot that walks toward its key.
    pub friction: f64,
    /// How far below the middle of the body the point lies that reaches a waypoint.
    pub below: f64,
    /// Distance within which that point reaches a waypoint.
    pub reach: f64,
    /// Whether the bot flies, so that it moves up and down along where it faces.
    pub flies: bool,
    /// Where the bot faces.
    pub faces: Facing,
}

/// Where a bot faces while it follows a path.
#[derive(Debug, Clone, Copy)]
pub(super) enum Facing {
    /// At its waypoint, turning at most this many degrees a second.
    Waypoint(f64),
    /// At the player, who stands at this point.
    Player(Point),
}

/// A round that a bot went along a path.
#[derive(Debug, Clone)]
pub(super) struct Round {
    /// Places of the middle of its body, one each 1/60 s.
    pub points: Vec<Point>,
    /// Its lowest speed once it first had nine tenths of its highest speed, or its highest speed if it
    /// never had that.
    pub slowest: f64,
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
    /// Lets a bot go from its spawn point along waypoints that it follows in a loop. Returns its round
    /// after the first one, or the first one if a run ends before that is over, and nothing if it does
    /// not come round within a few rounds of time.
    pub fn play(&self, waypoints: &[Point], spawn: Point, run: Option<f64>) -> Option<Round> {
        let first = *waypoints.first()?;
        let mut through = waypoints.to_vec();
        through.insert(0, spawn);
        let time = ROUNDS_OF_TIME * round_length(&through) / self.speed;
        let moves = self.speed > 0.0 && self.acceleration > 0.0;
        let limit = moves.then_some((time / FRAME).ceil() as usize)?;
        let mut mover = Mover::new(spawn, first);
        let lap = self.lap(&mut mover, waypoints, limit)?;
        if run.is_some_and(|run| lap.time >= run) {
            return Some(lap.round());
        }
        Some(self.lap(&mut mover, waypoints, limit)?.round())
    }

    /// Lets a bot go until it heads for the first waypoint again, within a number of frames.
    fn lap(&self, mover: &mut Mover, waypoints: &[Point], limit: usize) -> Option<Lap> {
        let mut lap = Lap::new();
        for frame in 0..limit {
            if frame % KEPT == 0 {
                lap.points.push(mover.position);
            }
            lap.watch(mover, self.speed);
            if self.step(mover, waypoints) {
                lap.time = (frame + 1) as f64 * FRAME;
                return Some(lap);
            }
        }
        None
    }

    /// Moves a bot on by a frame, and tells whether it has just come round to the first waypoint.
    fn step(&self, mover: &mut Mover, waypoints: &[Point]) -> bool {
        let came_round =
            self.arrives(mover, waypoints[mover.target]) && mover.move_on(waypoints.len());
        let way = waypoints[mover.target] - mover.position;
        mover.climbs = self.flies && pitch(way) > CLIMB;
        mover.facing = self.turn(mover.facing, way, mover.position);
        let key = self.key(mover.facing, way);
        mover.velocity = self.accelerate(mover.velocity, key);
        mover.position = mover.position + mover.velocity * FRAME;
        came_round
    }

    /// Tells whether a bot reaches its waypoint.
    fn arrives(&self, mover: &Mover, target: Point) -> bool {
        let gap = target - mover.position + Point::new(0.0, 0.0, self.below);
        let reach = if mover.climbs {
            self.reach * CLIMB_REACH
        } else {
            self.reach
        };
        gap.length() < reach || (!self.flies && level(gap).length() < reach / 2.0)
    }

    /// Returns where a bot faces after a frame, from where it faced, the way to its waypoint and its
    /// place.
    fn turn(&self, facing: Point, way: Point, position: Point) -> Point {
        match self.faces {
            Facing::Waypoint(rate) => turn_toward(facing, way.unit(), (rate * FRAME).to_radians()),
            Facing::Player(player) => turn_toward(facing, (player - position).unit(), PI),
        }
    }

    /// Returns the direction of the key that a bot presses, by the angle on the level of the way to its
    /// waypoint from where it faces.
    fn key(&self, facing: Point, way: Point) -> Point {
        let ahead = level(facing).unit();
        let right = right_of(facing);
        let along = if self.flies { facing } else { ahead };
        let angle = level(way)
            .dot(right)
            .atan2(level(way).dot(ahead))
            .to_degrees();
        match angle.abs() {
            magnitude if magnitude <= AHEAD => along,
            magnitude if magnitude <= SIDEWAYS => right * angle.signum(),
            _ => along * -1.0,
        }
    }

    /// Returns the speed of a bot after a frame in which it presses a key.
    fn accelerate(&self, velocity: Point, key: Point) -> Point {
        let turned = if self.flies {
            velocity
        } else {
            let share = (FRAME * self.friction).min(1.0);
            velocity - (velocity - key * velocity.length()) * share
        };
        let sped = turned + key * (self.acceleration * FRAME);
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
        mover.sped |= speed >= FULL * highest;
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
pub(super) fn round_length(points: &[Point]) -> f64 {
    let ends = points.iter().zip(points.iter().cycle().skip(1));
    ends.map(|(one, other)| (*other - *one).length()).sum()
}

/// Turns a direction toward another by at most an angle in radians. Without another, it stays.
fn turn_toward(from: Point, to: Point, most: f64) -> Point {
    if to.length() == 0.0 {
        return from;
    }
    let cosine = from.dot(to).clamp(-1.0, 1.0);
    if cosine.acos() <= most {
        return to;
    }
    let across = [to - from * cosine, right_of(from)]
        .into_iter()
        .map(Point::unit)
        .find(|across| across.length() > 0.0)
        .unwrap_or(Point::new(1.0, 0.0, 0.0));
    (from * most.cos() + across * most.sin()).unit()
}

/// Returns the level direction to the right of a direction, or nothing if it points straight up or
/// down.
fn right_of(direction: Point) -> Point {
    let level = level(direction).unit();
    Point::new(-level.y, level.x, 0.0)
}

/// Returns the level part of a way.
fn level(way: Point) -> Point {
    Point::new(way.x, way.y, 0.0)
}

/// Returns the angle of a way above the level, in degrees.
fn pitch(way: Point) -> f64 {
    way.z.atan2(level(way).length()).to_degrees()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a bot that flies, a ball of a radius, with a speed and an acceleration, that faces each
    /// waypoint at once.
    fn ball(radius: f64, speed: f64, acceleration: f64) -> Steering {
        Steering {
            speed,
            acceleration,
            friction: 0.0,
            below: radius,
            reach: 2.0 * radius,
            flies: true,
            faces: Facing::Waypoint(100_000.0),
        }
    }

    /// Returns waypoints about a distance apart along the sides of a loop through corners.
    fn along(corners: &[Point], apart: f64) -> Vec<Point> {
        let sides = corners.iter().zip(corners.iter().cycle().skip(1));
        let side = |(one, other): (&Point, &Point)| {
            let (one, other) = (*one, *other);
            let steps = ((other - one).length() / apart).round().max(1.0) as usize;
            (0..steps).map(move |step| one + (other - one) * (step as f64 / steps as f64))
        };
        sides.flat_map(side).collect()
    }

    /// Returns the corners of a level square with sides of a length.
    fn square(side: f64) -> [Point; 4] {
        [
            Point::new(0.0, 0.0, 0.0),
            Point::new(side, 0.0, 0.0),
            Point::new(side, side, 0.0),
            Point::new(0.0, side, 0.0),
        ]
    }

    /// Returns the distance from a point to the nearest point of a round.
    fn nearest(round: &Round, point: Point) -> f64 {
        let distances = round.points.iter().map(|it| (*it - point).length());
        distances.fold(f64::INFINITY, f64::min)
    }

    /// Plays a loop of waypoints from the first one, without an end of the run.
    fn play(steering: Steering, waypoints: &[Point]) -> Round {
        steering.play(waypoints, waypoints[0], None).unwrap()
    }

    /// A bot that flies heads the middle of its body for each waypoint, so that the middle stays on a
    /// level way.
    #[test]
    fn flyers_keep_their_middle_on_the_way() {
        let waypoints = along(&square(1000.0), 50.0);
        let round = play(ball(30.0, 500.0, 1e6), &waypoints);
        assert!(nearest(&round, Point::new(500.0, 0.0, 0.0)) < 5.0);
        assert!(round.points.iter().all(|point| point.z.abs() < 1.0));
    }

    /// A bot heads for the first waypoint beyond its reach, so that a larger one cuts corners more.
    #[test]
    fn bigger_bots_cut_corners_more() {
        let waypoints = along(&square(1000.0), 20.0);
        let corner = Point::new(1000.0, 0.0, 0.0);
        let cut = |radius| nearest(&play(ball(radius, 500.0, 1e6), &waypoints), corner);
        assert!(cut(2.0) < 10.0, "{}", cut(2.0));
        assert!(cut(50.0) > 20.0, "{}", cut(50.0));
    }

    /// A bot that flies up steeply reaches three times as far, so that it cuts the corner at the top
    /// of a climb more than one after a descent.
    #[test]
    fn climbs_cut_corners_more() {
        let corners = [
            Point::new(0.0, 0.0, 0.0),
            Point::new(1000.0, 0.0, 0.0),
            Point::new(1000.0, 0.0, 1000.0),
            Point::new(0.0, 0.0, 1000.0),
        ];
        let round = play(ball(20.0, 500.0, 1e6), &along(&corners, 20.0));
        let (top, bottom) = (nearest(&round, corners[2]), nearest(&round, corners[0]));
        assert!(top > 1.5 * bottom, "{top} {bottom}");
    }

    /// A bot that walks stays at its height, and reaches a waypoint far below once it is within half
    /// its reach on the level.
    #[test]
    fn walkers_reach_waypoints_on_the_level() {
        let lower = |point: Point| point + Point::new(0.0, 0.0, -500.0);
        let waypoints = Vec::from_iter(along(&square(1000.0), 50.0).into_iter().map(lower));
        let walker = Steering {
            friction: 8.0,
            flies: false,
            ..ball(30.0, 500.0, 1e6)
        };
        let round = walker.play(&waypoints, Point::default(), None).unwrap();
        assert!(round.points.iter().all(|point| point.z == 0.0));
        assert!(nearest(&round, Point::new(500.0, 0.0, 0.0)) < 5.0);
    }

    /// A bot that flies and whose point below lies as far below its middle as its reach never reaches
    /// a waypoint at its own height.
    #[test]
    fn high_flyers_never_come_round() {
        let waypoints = along(&square(1000.0), 50.0);
        let high = Steering {
            below: 100.0,
            ..ball(30.0, 500.0, 1e6)
        };
        assert!(high.play(&waypoints, waypoints[0], None).is_none());
    }

    /// A bot keeps its speed through gentle turns, and loses it in a turn back.
    #[test]
    fn turns_back_slow_bots_down() {
        let gentle = play(ball(15.0, 500.0, 1e6), &along(&square(1000.0), 20.0));
        let corners = [
            Point::new(0.0, 0.0, 0.0),
            Point::new(1000.0, 0.0, 0.0),
            Point::new(1000.0, 20.0, 0.0),
            Point::new(0.0, 20.0, 0.0),
        ];
        let back = play(ball(15.0, 500.0, 20_000.0), &corners);
        assert!(gentle.slowest > 0.99 * 500.0, "{}", gentle.slowest);
        assert!(back.slowest < 0.9 * 500.0, "{}", back.slowest);
    }

    /// A run that ends before the first round is over keeps that round, from the spawn point.
    #[test]
    fn short_runs_keep_the_first_round() {
        let waypoints = along(&square(1000.0), 50.0);
        let spawn = Point::new(500.0, -300.0, 0.0);
        let steering = ball(30.0, 500.0, 1e6);
        let short = steering.play(&waypoints, spawn, Some(1.0)).unwrap();
        let long = steering.play(&waypoints, spawn, None).unwrap();
        assert_eq!(short.points[0], spawn);
        assert!((long.points[0] - spawn).length() > 100.0);
    }
}
