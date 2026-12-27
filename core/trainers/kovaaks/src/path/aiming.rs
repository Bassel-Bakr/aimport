//! Places waypoints so that a bot turns where its path does (docs/porting-followup.md, C-051).
//!
//! A bot flies with a point below the middle of its body straight to its waypoint, and arrives before it is there. So the
//! waypoint of a point lies as far below it, and farther along the same line. The game only looks ten times a second whether
//! the bot has arrived, so it turns up to that much later, and only takes one waypoint each time.

#[cfg(test)]
mod tests;

use crate::path::steering::{CHECK, level, pitch};
use contracts::scenario::profiles::Hitbox;
use geometry::space::Point;

/// Angle in degrees above or below the level of the steepest way. Half of its reach on the level is enough for a bot to arrive,
/// so along a steeper one it would do that much too early or too late.
const STEEPEST: f64 = 80.0;

/// Fewest checks of the game from one point of a path to the next.
const CHECKS: f64 = 1.2;

/// How a bot arrives at its waypoints.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Aim {
    /// How far below the middle of the body the point lies that reaches a waypoint.
    pub(crate) below: f64,
    /// Distance within which that point reaches a waypoint.
    pub(crate) reach: f64,
}

impl Aim {
    /// Returns how a bot with this body arrives.
    pub(crate) fn of(hitbox: &Hitbox) -> Self {
        let head = hitbox.head.map_or(0.0, |head| head.radius + head.offset);
        Self {
            below: hitbox.height / 2.0 + head,
            reach: 2.0 * hitbox.radius,
        }
    }

    /// Returns the waypoints of a bot that flies with a speed and turns at the points of a closed path.
    pub(crate) fn waypoints(self, points: &[Point], speed: f64) -> Vec<Point> {
        let turns = tilted(&apart(points, CHECKS * CHECK * speed));
        let before = turns.iter().cycle().skip(turns.len().saturating_sub(1));
        let ways = turns.iter().zip(before);
        let late = speed * CHECK / 2.0;
        ways.map(|(&turn, &before)| self.beyond(turn, (turn - before).unit(), late))
            .collect()
    }

    /// Returns the waypoint of a point to which a direction leads, for a bot that turns so much later on average than it
    /// arrives.
    fn beyond(self, turn: Point, way: Point, late: f64) -> Point {
        let below = Point::new(0.0, 0.0, self.below);
        let share = level(way).length().max(f64::MIN_POSITIVE);
        let early = self.reach * f64::max(1.0, 0.5 / share);
        turn - below + way * (early - late)
    }
}

/// Returns the points of a closed path without those that are too close to the last one that stays.
fn apart(points: &[Point], least: f64) -> Vec<Point> {
    let mut kept: Vec<Point> = Vec::new();
    for point in points {
        let last = kept.last();
        if last.is_none_or(|last| (*point - *last).length() >= least) {
            kept.push(*point);
        }
    }
    let closes = |kept: &[Point]| match kept {
        [first, .., last] => (*last - *first).length() < least,
        _ => false,
    };
    if closes(&kept) {
        kept.pop();
    }
    kept
}

/// Moves the points of a closed path to the side until no way between two of them is too steep.
fn tilted(points: &[Point]) -> Vec<Point> {
    let mut points = points.to_vec();
    let count = points.len();
    for index in 1..=count {
        let [before, next, after] = [index - 1, index, index + 1].map(|index| index % count);
        points[next] = aside(points[before], points[next], points[after]);
    }
    points
}

/// Moves a point to the side until the way to it is not too steep. If that leads straight up or down, it moves to
/// where the path goes on.
fn aside(before: Point, point: Point, after: Point) -> Point {
    let way = point - before;
    if pitch(way).abs() <= STEEPEST {
        return point;
    }
    let sides = [level(way), level(after - point), Point::new(1.0, 0.0, 0.0)];
    let side = sides.into_iter().find(|side| side.length() > 0.0);
    let far = way.z.abs() / STEEPEST.to_radians().tan();
    let place = level(before) + side.unwrap_or_default().unit() * far;
    Point::new(place.x, place.y, point.z)
}
