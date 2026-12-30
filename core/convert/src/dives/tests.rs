//! Tests for divers who have to walk (docs/porting-followup.md, C-121).

use super::*;

/// The bodies of a player and of a fish.
const BODIES: Bodies = Bodies {
    body: Figure {
        height: 170.0,
        eyes: 160.0,
        radius: 26.0,
    },
    radius: 50.0,
};

/// Returns a way that goes ahead on the level and then up at an angle in degrees.
fn way(climb: f64) -> Vec<Point> {
    let up = climb.to_radians();
    let ahead = Point::new(up.cosine(), 0.0, up.sine());
    let start = Point::new(400.0, 0.0, 0.0);
    vec![Point::default(), start, start + ahead * 1000.0]
}

/// The player touches a bot in front on the level, but meets it from below on a steep climb, which the game takes for a floor. Lower ones in the same place are met earlier, at the side.
#[test]
fn nobody_is_touched_from_below() {
    CONVERT.load();
    for (climb, touches) in [(0.0, true), (30.0, true), (70.0, false)] {
        let line = way(climb);
        let ahead = (line[2] - line[1]) * 0.001;
        let beside = Beside {
            part: 1,
            place: (line[1] + line[2]) * 0.5,
            aside: 0.0,
            ahead,
        };
        assert_eq!(is_met(&line, &beside, 20.0, BODIES), touches, "{climb}");
    }
}

/// Where the way turns on a slope, no edge between two plates is a higher step than the player takes. On the level, no plate is needed in between.
#[test]
fn fans_have_low_edges() {
    CONVERT.load();
    let numbers = &CONVERT.dives;
    let turned = |up: f64, turn: f64| {
        let [up, turn] = [up, turn].map(f64::to_radians);
        Point::new(
            up.cosine() * turn.cosine(),
            up.cosine() * turn.sine(),
            up.sine(),
        )
    };
    for up in [-70.0, -30.0, 45.0, 70.0] {
        let ways = [turned(up, 0.0), turned(up, 40.0)];
        let count = fan(Point::default(), ways, BODIES.body).len() + 1;
        let each = (40.0 / count as f64).to_radians().sine();
        let edge = numbers.plate[0] / 2.0 * up.abs().to_radians().tangent() * each;
        assert!(edge <= numbers.step + 1e-6, "{up}: {edge}");
    }
    let level = [turned(0.0, 0.0), turned(0.0, 40.0)];
    assert!(fan(Point::default(), level, BODIES.body).is_empty());
}

/// A recording that only leads ahead may have a short moment without a key, but no other way.
#[test]
fn only_ways_ahead_are_replaced() {
    CONVERT.load();
    let step = |forward, sideways, time| Step {
        forward,
        sideways,
        time,
    };
    let ahead = step(Some(Half::There), None, 2.0);
    let recording = |more: Step| Recording {
        steps: vec![more, ahead],
        run: 1,
    };
    assert!(leads_ahead(&recording(step(None, None, 0.01))));
    assert!(!leads_ahead(&recording(step(None, None, 1.0))));
    assert!(!leads_ahead(&recording(step(None, Some(Half::Back), 0.01))));
}
