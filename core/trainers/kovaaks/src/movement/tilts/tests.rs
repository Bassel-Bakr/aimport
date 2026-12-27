//! Tests for tilted spawn points.

use super::*;
use contracts::scenario::profiles::{First, Range};
use physics::heights::pushed::samples::sphere;

/// Returns a bot that first flies to the right with 1000 cm/s, at a spawn point with some roll.
fn tilted(roll: f64) -> (Sourced<Bot>, Vec<Area>) {
    let mut bot = sphere();
    bot.keeps_view = true;
    bot.character.movement.speed = 1000.0;
    bot.character.movement.acceleration = 5000.0;
    let time = Range::new(99.0, 99.0);
    bot.patterns = vec![Sourced::unsourced(Pattern {
        weight: 1.0,
        sideways: Some(Swing {
            there: time,
            back: time,
            ..Swing::default()
        }),
        first: First {
            sideways: Some(Start {
                half: Half::Back,
                returns: false,
            }),
            ..First::default()
        },
        ..Pattern::default()
    })];
    let area = Area {
        rotation: Rotation::from_degrees(roll, 0.0, 30.0),
        ..Area::default()
    };
    let mut areas = vec![area];
    let mut bot = Sourced::unsourced(bot);
    split(&mut bot, &mut areas);
    (bot, areas)
}

/// A roll of 90 degrees leaves only the way up or down, and one of 30 degrees both parts.
#[test]
fn tilted_bots_fly_along_a_slope() {
    for (roll, level, height) in [
        (90.0, 0.0, 1000.0),
        (30.0, 866.0, 500.0),
        (150.0, 866.0, 500.0),
    ] {
        let right = Rotation::from_degrees(roll, 0.0, 30.0).axes()[1];
        let (bot, areas) = tilted(roll);
        let movement = &bot.value.character.movement;
        let flight = movement.flight.expect("it flies");
        assert!((movement.speed - level).abs() < 1.0, "{roll}");
        assert!((flight.up_speed - height).abs() < 1.0, "{roll}");
        let pattern = &bot.value.patterns[0].value;
        assert_eq!(pattern.sideways.is_some(), level > 0.0);
        let half = pattern.first.upward.expect("it is known").half;
        assert_eq!(half == Half::There, right.z > 0.0, "{roll}");
        assert_eq!(pattern.slope, Some(other(half)), "{roll}");
        let [_, now, up] = areas[0].rotation.axes();
        assert!((up.z - 1.0).abs() < 1e-9);
        assert!(
            level == 0.0 || now.dot(right) > 0.86,
            "{roll}: {now:?} {right:?}"
        );
        assert!(bot.caveats.is_empty());
    }
}

/// A bot that is faster back than ahead also flies faster in that direction.
#[test]
fn factors_of_directions_count_for_the_flight() {
    let mut bot = sphere();
    bot.character.movement.speed = 1000.0;
    bot.character.movement.directions.back = 2.0;
    for (rise, speeds) in [(0.5, [500.0, 1000.0]), (-0.5, [1000.0, 500.0])] {
        let mut bot = bot.clone();
        tilt(&mut bot, Axis::Forward, rise);
        let flight = bot.character.movement.flight.expect("it flies");
        assert_eq!([flight.up_speed, flight.down_speed], speeds);
    }
}

/// Nothing changes at a spawn point that stands upright.
#[test]
fn upright_bots_stay_the_same() {
    let (bot, _) = tilted(0.0);
    assert_eq!(bot.value.character.movement.speed, 1000.0);
    assert_eq!(bot.value.patterns[0].value.upward, None);
}

/// Returns a bot whose first direction is random or to its right, and the spawn points with some rolls.
fn rolled(is_random: bool, rolls: &[f64]) -> (Bot, Vec<Area>) {
    let mut bot = tilted(0.0).0.value;
    if is_random {
        bot.patterns[0].value.first = First::default();
    }
    let areas = rolls.iter().map(|roll| Area {
        rotation: Rotation::from_degrees(*roll, 0.0, 30.0),
        ..Area::default()
    });
    (bot, areas.collect())
}

/// Returns the kinds into which such a bot is divided, with their spawn points.
fn divided(is_random: bool, rolls: &[f64]) -> Option<(Vec<BotKind>, Vec<SpawnGroup>)> {
    let (bot, areas) = rolled(is_random, rolls);
    let kind = BotKind {
        name: "Bot".to_owned(),
        weight: 4.0,
        places: Vec::new(),
        profile: Some(Sourced::unsourced(bot.clone())),
    };
    Slopes::of(&bot, &areas).map(|slopes| slopes.divide(&kind))
}

/// Returns the first direction of a kind from one of its spawn points, with its speed in cm/s.
fn first_way(kind: &BotKind, area: &Area) -> Point {
    let bot = &kind.profile.as_ref().expect("it has a profile").value;
    let first = bot.patterns[0].value.first;
    let movement = &bot.character.movement;
    let side = |start: Option<Start>, there: f64| match start.map(|start| start.half) {
        Some(Half::There) => there,
        Some(Half::Back) => -there,
        None => 0.0,
    };
    let up = movement.flight.map_or(0.0, |flight| flight.up_speed);
    let level = area.rotation.axes()[1] * (side(first.sideways, -1.0) * movement.speed);
    level + Point::new(0.0, 0.0, side(first.upward, 1.0) * up)
}

/// Bots with several tilts become one kind for each angle, which appears as often as before.
#[test]
fn several_tilts_make_several_kinds() {
    let (kinds, groups) = divided(false, &[20.0, 0.0, 20.0, -40.0]).expect("it has slopes");
    let names: Vec<_> = kinds.iter().map(|kind| kind.name.as_str()).collect();
    assert_eq!(
        names,
        ["Bot (slope 40 up)", "Bot (slope 0)", "Bot (slope 20 down)"]
    );
    let weights: Vec<_> = kinds.iter().map(|kind| kind.weight).collect();
    assert_eq!(weights, [1.0, 1.0, 2.0]);
    for (kind, group) in kinds.iter().zip(&groups) {
        assert_eq!(group.bots, [kind.name.as_str()]);
        assert_eq!(group.areas.len() as f64, kind.weight);
        let up = first_way(kind, &group.areas[0]).z;
        assert_eq!(kind.name.ends_with("up)"), up > 1.0, "{} {up}", kind.name);
    }
}

/// If the first direction is random, a kind begins at each spawn point along both of its ways.
#[test]
fn random_starts_make_a_kind_for_each_way() {
    let (kinds, groups) = divided(true, &[20.0, -20.0, 90.0]).expect("it has slopes");
    let places = kinds.iter().zip(&groups);
    let ways = places.flat_map(|(kind, group)| {
        let areas = group.areas.iter();
        areas.map(|area| first_way(kind, area)).collect::<Vec<_>>()
    });
    let ways: Vec<_> = ways.collect();
    assert_eq!(ways.len(), 6);
    assert_eq!(kinds.len(), 4);
    for roll in [20.0, -20.0, 90.0] {
        let right = Rotation::from_degrees(roll, 0.0, 30.0).axes()[1] * 1000.0;
        for wanted in [right, right * -1.0] {
            let found = ways.iter().any(|way| (*way - wanted).length() < 1.0);
            assert!(found, "{roll}: {wanted:?} {ways:?}");
        }
    }
}

/// A bot with one slope and a known first direction stays one kind, as does one whose random halves
/// differ.
#[test]
fn single_slopes_are_not_divided() {
    assert!(divided(false, &[20.0, 20.0]).is_none());
    assert!(divided(true, &[0.0, 0.0]).is_none());
    let (mut bot, areas) = rolled(true, &[20.0, 40.0]);
    let swing = bot.patterns[0].value.sideways.as_mut();
    swing.expect("it moves").there = Range::new(1.0, 1.0);
    assert_eq!(Slopes::of(&bot, &areas), None);
}

/// Many angles are rounded, so that there are never too many kinds.
#[test]
fn many_tilts_are_rounded() {
    let rolls: Vec<_> = (-90..=90).map(f64::from).collect();
    let (bot, areas) = rolled(false, &rolls);
    let slopes = Slopes::of(&bot, &areas).expect("it has slopes");
    assert_eq!(slopes.all.len(), 37);
    assert!(slopes.is_rough);
}
