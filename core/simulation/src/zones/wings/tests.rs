//! Tests of flights by the rules of Aimbeast. Whole flights are compared with the game where its files are read.

use super::*;
use constants::Numbers;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::Rotation;
use serde_json::{from_value, json};

/// The rules.
static FLIGHT: Numbers<Flying> = Numbers::new("aimbeast/flight");

/// Returns a bot whose ends are 50 cm from its middle, and that begins to fly with 300 cm/s in one direction after 0.15 s. It reaches that speed at once.
fn flier(direction: &str) -> Wings {
    let weight = format!("{direction}.weight");
    let own = [
        (weight.as_str(), 1.0),
        ("is_scaled", 1.0),
        ("up.mark", 50.0),
        ("down.mark", 50.0),
        ("ceiling.sight", 10.0),
    ];
    let both = ["up", "down"].map(|name| {
        let parts = [
            ("time.min", 100.0),
            ("time.max", 100.0),
            ("speed.min", 300.0),
            ("acceleration", 1e6),
            ("deceleration", 1e6),
        ];
        parts.map(|(part, value)| (format!("{name}.{part}"), value))
    });
    let both = both
        .as_flattened()
        .iter()
        .map(|(name, value)| (name.as_str(), *value));
    let mut wings = FLIGHT.wings(&own.into_iter().chain(both).collect::<Vec<_>>());
    wings.begin(0.0, &mut Dice(1));
    wings
}

/// Returns how high a bot is after each of some frames.
fn fly(wings: &mut Wings, obstacles: &Obstacles, start: f64, frames: usize) -> Vec<f64> {
    let (mut height, mut dice) = (start, Dice(1));
    let mut step = |number: usize| {
        let middle = Point::new(0.0, 0.0, height);
        height = wings.step(
            obstacles,
            middle,
            number as f64 * SIMULATION.play.beat,
            &mut dice,
        );
        height
    };
    (1..=frames).map(&mut step).collect()
}

/// A bot flies where the rules lead it, after the delay before its first choice, which ends in frame 36. An event sends it the other way until it has flown that, which is
/// after 480 frames.
#[test]
fn bots_fly_by_rules() {
    let (mut wings, sky) = (flier("down"), Obstacles::default());
    let heights = fly(&mut wings, &sky, 0.0, 276);
    assert_eq!([heights[0], heights[34]], [0.0; 2]);
    let way = 300.0 * SIMULATION.play.beat;
    assert!((heights[35] + way).abs() < 1e-6, "{}", heights[35]);
    assert!(
        (heights[275] + 300.0 + way).abs() < 1e-6,
        "{}",
        heights[275]
    );
    assert!(wings.direction() < 0.0);
    wings.send(600.0, 0.0, &mut Dice(1));
    let heights = fly(&mut wings, &sky, 0.0, 960);
    let highest = heights.iter().copied().fold(0.0, f64::max);
    assert!((heights[239] - 300.0).abs() < 1e-6, "{}", heights[239]);
    assert!(
        (600.0 - 1e-6..600.0 + 1.5 * way).contains(&highest),
        "{highest}"
    );
    assert!((heights[959] - heights[719] + 300.0).abs() < 1e-6);
}

/// Something that changes the speed of a bot changes that of its flight.
#[test]
fn flights_have_a_factor() {
    let mut wings = flier("down");
    fly(&mut wings, &Obstacles::default(), 0.0, 36);
    for lift in [1.0, 0.5, 2.0] {
        wings.begin_frame();
        let height = wings.fly(0.0, lift, 1.0, &mut Dice(1));
        let height = height.expect("it flies");
        assert!(
            (height + 300.0 * lift * SIMULATION.play.beat).abs() < 1e-6,
            "{lift}: {height}"
        );
        assert_eq!(wings.fly(0.0, lift, 1.0, &mut Dice(1)), None);
    }
}

/// A bot whose upper end is in a ceiling is pushed down again in each frame, although it does not move to the side. The look begins inside of the ceiling and ends there,
/// so each frame brings the bot 2 cm lower, until it is 2 cm below the ceiling. The game looks after it has flown. So the frame in which the bot begins to fly already knows the
/// ceiling, and the next one still goes by the same look.
#[test]
fn ceilings_push_bots_out_in_each_frame() {
    let ceiling = Solid {
        shape: Shape::Box,
        position: Point::new(0.0, 0.0, 200.0),
        rotation: Rotation::default(),
        size: Point::new(1000.0, 1000.0, 200.0),
        surface: Surface::Wall,
    };
    let heights = fly(&mut flier("up"), &Obstacles::new(&[ceiling]), 80.0, 100);
    assert_eq!(heights[34], 80.0);
    assert_eq!(
        [heights[35], heights[36], heights[45], heights[99]],
        [78.0, 78.0, 60.0, 48.0]
    );
}

/// Rules without something that the simulation needs are a mistake. A program with compiled rules already stops because they are not its own ones.
#[test]
fn missing_rules_are_mistakes() {
    let rules = json!({ "inputs": [], "values": {}, "state": {}, "rules": { "begin": [] } });
    let error = from_value::<Flying>(rules).expect_err("a rule is missing");
    let reason = if cfg!(feature = "compiled-rules") {
        "these rules are not those that were compiled"
    } else {
        "\"find_shares\" is missing"
    };
    assert!(error.to_string().contains(reason), "{error}");
}
