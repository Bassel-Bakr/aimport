//! Tests of flights by rules.

use super::*;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::Rotation;
use serde_json::{from_value, json};
use std::sync::LazyLock;

/// Rules of a bot that sinks, turns 100 cm above the floor, and goes where it is sent.
static SINKING: LazyLock<Flying> = LazyLock::new(|| {
    let rules = json!({
        "inputs": ["frame", "height", "floor.height", "ceiling.height", "lift", "asked", "up.mark", "down.mark"],
        "values": { "near": 100.0, "fast": 300.0 },
        "state": { "place": 0.0, "speed": 0.0, "direction": 0.0, "drain": 0.0 },
        "tells": ["turned"],
        "rules": {
            "begin": ["speed = -fast"],
            "frame": [
                { "if": "speed < 0 and height - down.mark - floor.height < near", "then": ["speed = fast", "tell turned"] },
                "place = height + speed * lift * frame"
            ],
            "send": ["speed = asked"]
        }
    });
    from_value(rules).expect("they are right")
});

/// A bot flies where the rules lead it, and tells once that it turns.
#[test]
fn bots_fly_by_rules() {
    let mut wings = SINKING.wings(&[("down.mark", 50.0), ("up.mark", 50.0)]);
    let (mut dice, obstacles) = (Dice(1), Obstacles::default());
    let mut height = 0.0;
    wings.begin(0.0, &mut dice);
    let mut fly = |wings: &mut Wings, frames: usize, lift: f64| {
        let mut turns = 0;
        for _ in 0..frames {
            wings.look(&obstacles, Point::new(0.0, 0.0, height));
            let flown = wings.step(height, lift, 0.0, &mut dice);
            height = flown.height;
            turns += usize::from(flown.has_turned);
        }
        (height, turns)
    };
    let second = (1.0 / frame()).round() as usize;
    let (low, turns) = fly(&mut wings, second, 1.0);
    assert!((low + 300.0).abs() < 1e-6 && turns == 0, "{low}");
    let (low, _) = fly(&mut wings, second, 0.5);
    assert!((low + 450.0).abs() < 1e-6, "{low}");
    assert!(!wings.send(600.0, 0.0, &mut Dice(1)));
    let (high, _) = fly(&mut wings, second, 1.0);
    assert!((high - 150.0).abs() < 1e-6, "{high}");
}

/// Rules of a bot that stays 2 cm below the ceiling.
static HELD: LazyLock<Flying> = LazyLock::new(|| {
    let rules = json!({
        "inputs": ["frame", "height", "floor.height", "ceiling.height", "lift", "asked", "up.mark", "down.mark"],
        "values": { "gap": 2.0 },
        "state": { "place": 0.0, "direction": 0.0, "drain": 0.0 },
        "tells": ["turned"],
        "rules": {
            "begin": [],
            "frame": ["place = min(height, ceiling.height - up.mark - gap)"],
            "send": []
        }
    });
    from_value(rules).expect("they are right")
});

/// A bot whose upper end is in a ceiling is pushed down again in each frame, although it does not move to the side.
#[test]
fn ceilings_push_bots_out_in_each_frame() {
    let ceiling = Solid {
        shape: Shape::Box,
        position: Point::new(0.0, 0.0, 200.0),
        rotation: Rotation::default(),
        size: Point::new(1000.0, 1000.0, 200.0),
        surface: Surface::Wall,
    };
    let obstacles = Obstacles::new(&[ceiling]);
    let mut wings = HELD.wings(&[("down.mark", 50.0), ("up.mark", 50.0)]);
    let mut push = |height: f64, _| {
        wings.look(&obstacles, Point::new(0.0, 0.0, height));
        wings.step(height, 1.0, 0.0, &mut Dice(1)).height
    };
    assert_eq!((0..10).fold(80.0, &mut push), 60.0);
    assert_eq!((0..30).fold(80.0, &mut push), 48.0);
}

/// Rules without something that the simulation needs are a mistake.
#[test]
fn missing_rules_are_mistakes() {
    let rules =
        json!({ "inputs": [], "values": {}, "state": {}, "rules": { "begin": [], "frame": [] } });
    let error = from_value::<Flying>(rules).expect_err("a rule is missing");
    assert!(error.to_string().contains("\"send\" is missing"), "{error}");
}
