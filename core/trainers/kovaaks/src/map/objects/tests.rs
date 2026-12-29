//! Tests for what the game takes from the objects of a map.

use super::*;
use crate::map::read::Layout;
use crate::read::map as maps;
use geometry::solid::Shape;
use geometry::space::Point;

/// Returns a map of a version with one object after the game took what it does from it, in a scenario with this scale.
fn settled(object: &'static str, scale: f64) -> Value<'static> {
    let mut map = Value::Object(vec![(
        "objects".into(),
        Value::List(vec![serde_json::from_str(object).expect("it is an object")]),
    )]);
    settle(&mut map, scale);
    map
}

/// Reads a map with this version and a block.
fn read(version: &str, block: &str) -> Layout {
    maps::read_json(&format!(r#"{{{version}"objects":[{block}]}}"#), 1.0)
}

/// Names count in any case, and an object without a usable place is in the middle of the map, with a size that the scale of the map does not
/// change.
#[test]
fn objects_have_a_name_and_a_place() {
    let block = r#"{"type":"brush","name":"weaponclip","mesh":"cube","location":"1.0, 2.0","rotation":7,"scale":"1.0, 2.0, 3.0,"}"#;
    let map = settled(block, 2.0);
    let object = &map["objects"].items()[0];
    let text = |key| object[key].as_str();
    assert_eq!(text("name"), Some("WeaponClip"));
    assert_eq!(text("mesh"), Some("Cube"));
    assert_eq!(text("location"), Some("0, 0, 0"));
    assert_eq!(text("rotation"), Some("0, 0, 0"));
    assert_eq!(text("scale"), Some("1.0, 2.0, 3.0,"));
    let map = settled(r#"{"type":"brush","name":"Default","mesh":"Cube"}"#, 2.0);
    assert_eq!(
        map["objects"].items()[0]["scale"].as_str(),
        Some("0.5, 0.5, 0.5")
    );
}

/// An object only has the properties of its kind. The last value that fits counts, and a number with a fraction must be written as one.
#[test]
fn properties_are_those_of_the_game() {
    let hurt = r#"{"type":"gameObject","name":"Hurt","properties":[{"name":"damage","value":3.0},{"name":"Damage","value":4},
        {"name":"DoNotKillPlayer","value":true},{"name":"Cooldown","value":2},{"name":"Kill","value":1}]}"#;
    let map = settled(hurt, 1.0);
    let properties = map["objects"].items()[0]["properties"].items();
    let found: Vec<_> = properties
        .iter()
        .map(|it| (it["name"].as_str(), &it["value"]))
        .collect();
    let number = |value: &Value| value.as_f64();
    assert_eq!(found.len(), 3);
    assert_eq!(
        (found[0].0, found[0].1.as_bool()),
        (Some("Kill"), Some(false))
    );
    assert_eq!(
        (found[1].0, number(found[1].1)),
        (Some("Damage"), Some(3.0))
    );
    assert_eq!(
        (found[2].0, number(found[2].1)),
        (Some("Cooldown"), Some(0.0))
    );
}

/// The game only loads maps from version 0.0.7 to 1.0.0.
#[test]
fn versions_decide_whether_a_map_loads() {
    let block = r#"{"type":"brush","name":"Default","mesh":"Cube"}"#;
    let count = |version: &str| read(version, block).solids.len();
    for (version, blocks) in [
        ("0.0.7", 1),
        ("1.0.0", 1),
        ("1.0", 1),
        ("0.0.6", 0),
        ("1.0.1", 0),
        ("new", 0),
    ] {
        assert_eq!(
            count(&format!(r#""version":"{version}","#)),
            blocks,
            "{version}"
        );
    }
    assert_eq!(count(""), 0);
    assert_eq!(count(r#""version":1,"#), 0);
}

/// A scale below 0 mirrors a block along its axis, so a ramp leads the other way.
#[test]
fn blocks_can_be_mirrored() {
    let block = |mesh: &str, scale: &str| {
        let block =
            format!(r#"{{"type":"brush","name":"Default","mesh":"{mesh}","scale":"{scale}"}}"#);
        read(r#""version":"1.0.0","#, &block).solids.remove(0)
    };
    let cube = block("Cube", "-1.0, 1.0, 1.0");
    assert_eq!(
        (cube.position, cube.shape),
        (Point::new(-50.0, 50.0, 50.0), Shape::Box)
    );
    let corners = |scale: &str| {
        let ramp = block("Ramp", scale);
        ramp.bodies().concat()
    };
    let mirrored = corners("-1.0, 1.0, 1.0");
    for corner in corners("1.0, 1.0, 1.0") {
        let wanted = Point::new(-corner.x, corner.y, corner.z);
        assert!(
            mirrored
                .iter()
                .any(|found| (*found - wanted).length() < 1e-9),
            "{wanted:?}"
        );
    }
}
