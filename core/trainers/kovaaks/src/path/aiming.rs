//! Places waypoints so that a bot turns where its path does (docs/porting-followup.md, C-051).
//!
//! A bot heads straight for its waypoint and arrives before it is there. So the waypoint of a point lies
//! farther along the same line, by as much as the bot arrives early.

#[cfg(test)]
mod tests;

use crate::path::steering::{CLIMB, CLIMB_REACH, level, pitch};
use contracts::scenario::profiles::Hitbox;
use geometry::space::Point;

/// Angle in degrees by which a way stays away from the limit above which a bot climbs, because its reach
/// depends on that.
const MARGIN: f64 = 1.0;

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

    /// Tells whether the bot reaches a waypoint at its own height while it flies.
    pub(crate) fn can_fly(self) -> bool {
        self.below < self.reach
    }

    /// Returns the waypoints of a bot that turns at the points of a closed path. One that can fly along it does,
    /// and any other walks at the height of the first point.
    pub(crate) fn waypoints(self, points: &[Point]) -> Vec<Point> {
        let turns = if self.can_fly() {
            clear(points)
        } else {
            flat(points)
        };
        let before = turns.iter().cycle().skip(turns.len().saturating_sub(1));
        let ways = turns.iter().zip(before);
        ways.map(|(&turn, &before)| self.beyond(turn, (turn - before).unit()))
            .collect()
    }

    /// Returns the waypoint of a point to which a direction leads.
    fn beyond(self, turn: Point, way: Point) -> Point {
        if !self.can_fly() {
            return turn + way * self.reach - Point::new(0.0, 0.0, self.below);
        }
        let reach = if pitch(way) > CLIMB {
            self.reach * CLIMB_REACH
        } else {
            self.reach
        };
        let aside = self.below * self.below * (1.0 - way.z * way.z);
        turn + way * ((reach * reach - aside).sqrt() - self.below * way.z)
    }
}

/// Returns points at the height of the first one, without those at the same place as the one before.
fn flat(points: &[Point]) -> Vec<Point> {
    let height = points.first().map_or(0.0, |first| first.z);
    let points = points.iter();
    let mut points: Vec<_> = points
        .map(|point| level(*point) + Point::new(0.0, 0.0, height))
        .collect();
    points.dedup();
    points
}

/// Moves the points of a closed path up or down until no way between two of them is near the limit above which a
/// bot climbs.
fn clear(points: &[Point]) -> Vec<Point> {
    let mut points = points.to_vec();
    for index in 1..=points.len() {
        let next = index % points.len();
        points[next] = away(points[index - 1], points[next]);
    }
    points
}

/// Moves a point up or down until the way to it is not near the limit above which a bot climbs.
fn away(before: Point, point: Point) -> Point {
    let way = point - before;
    let above = pitch(way) - CLIMB;
    if above.abs() >= MARGIN {
        return point;
    }
    let angle = CLIMB + MARGIN.copysign(above);
    let height = level(way).length() * angle.to_radians().tan();
    Point::new(point.x, point.y, before.z + height)
}
