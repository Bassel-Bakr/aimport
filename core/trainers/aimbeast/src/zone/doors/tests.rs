//! Tests for doors that open after some kills (docs/porting-followup.md, C-120).

use super::*;
use contracts::scenario::map::Passage;

/// A door fills the place of the bot, and a way out stands behind the player who arrives, with a block around it that nobody sees.
#[test]
fn doors_and_ways_out_are_in_their_places() {
    let place = Point::new(100.0, 200.0, 300.0);
    let size = Point::new(50.0, 50.0, 180.0);
    let own = Door {
        place,
        size,
        kills: 5,
    };
    let gate = door(&own);
    let middle = |block: &Block, kind: crate::common::blocks::Kind| {
        let solid = kind.solid(block);
        (solid.position, solid.size)
    };
    let (found, wide) = middle(&gate.block, CUBE);
    assert!((found - place).length() < 1e-6 && (wide - size).length() < 1e-6);
    assert_eq!((gate.kills, gate.is_seen), (5, true));
    let passage = Passage {
        place: Point::new(-900.0, 0.0, 100.0),
        rise: 1.0,
        rotation: Rotation::default(),
        delay: 0.0,
    };
    let way = Way {
        place,
        rotation: Rotation::from_degrees(0.0, 0.0, 180.0),
        passage,
        kills: 26,
    };
    let out = exit(&way, 85.0);
    let (found, wide) = middle(&out.portals[0], PORTAL);
    let behind = AIMBEAST.zone_doors.behind;
    assert!((found - place - Point::new(behind, 0.0, 0.0)).length() < 1e-6);
    let (around, larger) = middle(&out.gate.block, INVISIBLE);
    assert!((around - found).length() < 1e-6);
    assert!(larger.x > wide.x && larger.y > wide.y && larger.z > wide.z);
    assert_eq!((out.gate.kills, out.gate.is_seen), (26, false));
}
