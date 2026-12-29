//! Tests for zones.

use super::*;
use crate::read::map as maps;
use geometry::space::{Point, Rotation};

/// Returns the fields of an object with some properties, which is 100 cm long at 0.
fn game_object(name: &str, properties: &str) -> String {
    format!(
        r#""type":"gameObject","name":"{name}","location":"0.0, 0.0, 0.0",
            "rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0","properties":[{properties}]"#
    )
}

/// Zones know how they hurt, and where their waypoints are. Such a waypoint is not left out.
#[test]
fn zones_are_read() {
    let target = r#"{"name":"Target","value":"a"}"#;
    let objects = [
        game_object(
            "Hurt",
            r#"{"name":"Damage","value":5.0},{"name":"Cooldown","value":2.0}"#,
        ),
        game_object(
            "Hurt",
            r#"{"name":"Damage","value":5.0},{"name":"Kill","value":true}"#,
        ),
        game_object("JumpPad", target),
        game_object("Teleporter", target),
        game_object("Waypoint", r#"{"name":"Name","value":"a"}"#)
            .replace("\"0.0, 0.0, 0.0\"", "\"0.0, 0.0, 90.0\""),
    ];
    let layout = maps::read_json(
        &format!(
            r#"{{"version":"1.0.0","objects":[{{{}}}]}}"#,
            objects.join("},{")
        ),
        1.0,
    );
    assert!(layout.left_out.is_empty(), "{:?}", layout.left_out);
    let middle = Point::new(50.0, 50.0, 50.0);
    assert!(layout.zones.iter().all(|zone| zone.position == middle));
    let place = Point::new(0.0, 0.0, 90.0);
    let harm = |damage, pause| {
        Effect::Hurt(Harm {
            damage,
            pause,
            spares_player: false,
        })
    };
    let passage = Passage {
        place,
        rise: 1.0,
        rotation: Rotation::from_degrees(0.0, 0.0, 90.0),
        delay: 0.0,
    };
    let expected = [
        harm(5.0, 2.0),
        harm(f64::INFINITY, 0.0),
        Effect::Throw(place),
        Effect::Move(passage),
    ];
    let effects: Vec<_> = layout.zones.iter().map(|zone| zone.effect).collect();
    assert_eq!(effects, expected);
}

/// The game itself moves the zones of maps before version 1.0.0 back by half of their size.
#[test]
fn old_zones_have_their_place_in_the_middle() {
    let zone = game_object("Hurt", r#"{"name":"Kill","value":true}"#)
        .replace(
            r#""location":"0.0, 0.0, 0.0""#,
            r#""location":"10.0, 20.0, 30.0""#,
        )
        .replace(
            r#""rotation":"0.0, 0.0, 0.0""#,
            r#""rotation":"0.0, 0.0, 90.0""#,
        )
        .replace("1.0, 1.0, 1.0", "2.0, 4.0, 6.0");
    for (version, middle) in [
        ("0.0.7", Point::new(10.0, 20.0, 30.0)),
        ("1.0.0", Point::new(-190.0, 120.0, 330.0)),
    ] {
        let map = format!(r#"{{"version":"{version}","objects":[{{{zone}}}]}}"#);
        let found = maps::read_json(&map, 1.0).zones[0].position;
        assert!((found - middle).length() < 1e-9, "{version}: {found:?}");
    }
}
