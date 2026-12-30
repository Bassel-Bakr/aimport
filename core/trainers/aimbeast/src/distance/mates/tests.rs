//! Tests for bots that always go back because of others (docs/porting-followup.md, C-071).

use super::*;
use crate::recorded::{read_weapon, scenario as sample};
use crate::spawn::samples::kind;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::Range;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::{Point, Rotation};

/// Returns a scenario in a box of 30 by 40 m whose bot keeps a distance to others of its team.
fn scenario(mates: Range) -> Scenario {
    let mut bot = kind("Bot", 0.0).profile.expect("it has one").value;
    bot.patterns = vec![Sourced::unsourced(Pattern {
        mate_distance: Some(mates),
        ..Pattern::default()
    })];
    let mut scenario = sample(bot, read_weapon(Vec::new()).value);
    scenario.geometry = Some(Sourced::unsourced(Map {
        solids: vec![Solid {
            shape: Shape::Box,
            position: Point::default(),
            rotation: Rotation::default(),
            size: Point::new(3000.0, 4000.0, 0.0),
            surface: Surface::Wall,
        }],
        ..Map::default()
    }));
    scenario
}

/// No place in the box is farther than 50 m from another one. So a bot that wants to be 51 m away from the others always goes back, and one that wants to be 49 m away does not.
#[test]
fn only_endless_distances_count_for_the_player() {
    let new = retreat(&scenario(Range::new(5100.0, 5100.0))).expect("it always goes back");
    let bot = new.bots.value.kinds[0].profile.as_ref();
    let pattern = &bot.expect("it has one").value.patterns[0].value;
    assert_eq!(pattern.distance, Some(Range::new(5100.0, 5100.0)));
    assert_eq!(pattern.mate_distance, None);
    assert!(retreat(&scenario(Range::new(4900.0, 100_000.0))).is_none());
}
