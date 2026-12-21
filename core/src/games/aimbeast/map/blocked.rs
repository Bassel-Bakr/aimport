//! Applies the rule of a scenario for bots that would appear inside a block
//! (docs/porting-followup.md, C-063).

use super::read::ground;
use crate::model::map::{Capsule, Obstacles};
use crate::model::space::Point;

/// Reason for spawn points that are moved out of a block.
pub(super) const MOVED: &str = "spawn points where a bot would start inside a block are moved out of it, \
                                about as Aimbeast does";

/// Reason for bots of which every spawn point is inside a block.
pub(super) const NOWHERE: &str = "a bot would start inside a block at each of its spawn points, so it does \
                                  not appear in Aimbeast, but here it does";

/// What a scenario does with a bot that would appear inside a block, unless it ignores that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::games::aimbeast) enum Rule {
    /// The bot moves out of it, and appears inside if that does not work.
    Adjust,
    /// The bot moves out of it, and does not appear if that does not work.
    AdjustOrDrop,
    /// The bot does not appear.
    Drop,
}

impl Rule {
    /// Reads the rule from its name. Any unknown one ignores the blocks.
    pub fn read(name: &str) -> Option<Self> {
        match name.to_ascii_uppercase().as_str() {
            "TRY TO ADJUST LOCATION,  BUT ALWAYS SPAWN" => Some(Self::Adjust),
            "TRY TO ADJUST LOCATION,  DON'T SPAWN IF STILL COLLIDING" => Some(Self::AdjustOrDrop),
            "DO NOT SPAWN" => Some(Self::Drop),
            _ => None,
        }
    }
}

/// The body of a bot that a scenario keeps out of blocks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::games::aimbeast) struct Body {
    /// What happens to a bot inside a block.
    pub rule: Rule,
    /// Radius of its capsule.
    pub radius: f64,
    /// Half of the height of its capsule.
    pub half: f64,
    /// How far the middle of the capsule is above the ground below the spawn point, or nothing if it is
    /// at that point.
    pub rise: Option<f64>,
}

impl Body {
    /// Returns how far the bot moves from a spawn point to appear there, or nothing if it does not. The
    /// engine first tries to move it up or down, then sideways, and then both.
    pub fn step(&self, point: Point, obstacles: &Obstacles) -> Option<Point> {
        let mut middle = point;
        if let Some(rise) = self.rise {
            middle.z = ground(point, obstacles) + rise;
        }
        let ways_out = |step: Point| {
            obstacles.ways_out(&Capsule {
                middle: middle + step,
                radius: self.radius,
                half: self.half,
            })
        };
        let none = Point::default();
        let ways = ways_out(none);
        if ways.is_empty() {
            return Some(none);
        }
        if self.rule == Rule::Drop {
            return None;
        }
        let all = ways.into_iter().fold(none, |sum, way| sum + way);
        let upright = Point::new(0.0, 0.0, all.z);
        let mut tries = [upright, all - upright, all].into_iter();
        let free = tries.find(|step| ways_out(*step).is_empty());
        free.or((self.rule == Rule::Adjust).then_some(none))
    }
}
