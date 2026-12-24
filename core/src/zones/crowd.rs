//! Bodies that cannot move through each other (docs/porting-followup.md, C-074).

use crate::model::map::Outline;
use crate::model::profiles::Hitbox;
use crate::model::space::Point;

/// How far two bodies can be in each other and still block each other. Those that are deeper in each other let each
/// other out.
const OVERLAP: f64 = 1.0;

/// A body that others cannot move through. Its ends are round.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blocker {
    /// Where its middle is.
    middle: Point,
    /// Its radius.
    radius: f64,
    /// How far its round ends begin above and below its middle.
    straight: f64,
}

impl Blocker {
    /// Returns the body of a character whose middle is at a point.
    pub fn new(hitbox: &Hitbox, middle: Point) -> Self {
        Self {
            middle,
            radius: hitbox.radius,
            straight: (hitbox.height / 2.0 - hitbox.radius).max(0.0),
        }
    }

    /// Returns the wall that this body is for another one, unless that one can pass above or below, or is already
    /// in it.
    pub fn wall_for(&self, other: &Self) -> Option<Outline> {
        let way = other.middle - self.middle;
        let gap = (way.z.abs() - self.straight - other.straight).max(0.0);
        let both = self.radius + other.radius;
        let reach = (both * both - gap * gap).max(0.0).sqrt();
        let far = way.x.hypot(way.y);
        (reach > 0.0 && far >= reach - OVERLAP).then(|| {
            let out = [way.x / far, way.y / far];
            let middle = self.middle.x * out[0] + self.middle.y * out[1];
            vec![(out, middle + reach - other.radius)]
        })
    }
}

/// Tests for bodies that block each other.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::walking::distance;
    use crate::zones::tests::runner;

    /// Returns how far a ball with a radius of 50 cm can get to the one at the origin along the x axis, from a height.
    fn reach(height: f64) -> Option<f64> {
        let hitbox = runner().character.hitbox;
        let other = Blocker::new(&hitbox, Point::new(500.0, 0.0, height));
        let wall = Blocker::new(&hitbox, Point::default()).wall_for(&other)?;
        Some(500.0 - distance(&wall, [500.0, 0.0]).0 + 50.0)
    }

    /// Two balls stop each other where they touch, and one that is high enough passes above.
    #[test]
    fn balls_block_each_other() {
        assert_eq!(reach(0.0), Some(100.0));
        assert!((reach(60.0).expect("they touch") - 80.0).abs() < 1e-9);
        assert_eq!(reach(100.0), None);
    }

    /// Bodies that are in each other do not block each other.
    #[test]
    fn bodies_get_out_of_each_other() {
        let hitbox = runner().character.hitbox;
        let [one, other] = [0.0, 60.0].map(|x| Blocker::new(&hitbox, Point::new(x, 0.0, 0.0)));
        assert_eq!(one.wall_for(&other), None);
    }
}
