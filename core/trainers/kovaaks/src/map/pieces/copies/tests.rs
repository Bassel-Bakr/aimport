//! Tests for copies of objects.

use super::*;
use crate::file::format::Map;

/// Teams of the player and of a bot.
const TEAMS: [&str; 2] = ["1", "2"];

/// A map with a cube that has something unusual.
const JSON: &str = r#"{ "version": "1.0.0", "objects": [
        {"type":"brush","name":"Default","mesh":"Cube","location":"10.0, 20.0, 30.0",
         "rotation":"0.0, 0.0, 90.0","scale":"1.0, 2.0, 4.0","unknown":[1.50]}
        ], "other": 1.0 }"#;

/// Two places with sizes and turns.
const PLACES: [[[f64; 3]; 3]; 2] = [
    [[0.0, 0.0, 50.0], [100.0, 200.0, 300.0], [0.0, 0.0, 0.0]],
    [[500.0, 0.0, 50.0], [100.0, 200.0, 300.0], [0.0, 0.0, 45.0]],
];

/// Makes copies as the change at a position.
fn copy(pieces: &mut Pieces, position: usize, of: &Model) -> Result<(), String> {
    pieces.change = Some(position);
    pieces.learn(of, TEAMS)?;
    pieces.multiply(&PLACES)
}

/// Copies are where somebody wants them, keep everything else of the original, and go away with their change.
#[test]
fn copies_stand_at_their_places() {
    let map = Map::Json(JSON.into());
    let mut pieces = Pieces::read(&map, 1.0);
    copy(&mut pieces, 0, &Model::Item("0".to_owned())).expect("there is a cube");
    let items = pieces.items();
    assert_eq!(items.len(), 3);
    for (item, [middle, size, _]) in items[1..].iter().zip(PLACES) {
        let far = (0..3).map(|axis| (item.middle[axis] - middle[axis]).abs());
        assert!(far.fold(0.0, f64::max) < 1e-6, "{item:?}");
        let far = (0..3).map(|axis| (item.size[axis] - size[axis]).abs());
        assert!(far.fold(0.0, f64::max) < 1e-6, "{item:?}");
        assert_eq!(item.change, Some(0));
    }
    assert_eq!(pieces.text().matches("\"unknown\"").count(), 3);
    pieces.take_back(0);
    assert_eq!(pieces.text(), JSON);
}

/// A later change copies what an earlier one has copied, also when the original is gone and the copies too.
#[test]
fn a_later_change_copies_the_same() {
    let map = Map::Json(JSON.into());
    let mut pieces = Pieces::read(&map, 1.0);
    copy(&mut pieces, 0, &Model::Item("0".to_owned())).expect("there is a cube");
    pieces.take_back(0);
    pieces.remove("0").expect("it is still there");
    copy(&mut pieces, 3, &Model::Change(0)).expect("the first change is known");
    assert_eq!(pieces.items().len(), 2);
    assert_eq!(pieces.text().matches("\"unknown\"").count(), 2);
    for wrong in [
        Model::Change(1),
        Model::Item("9".to_owned()),
        Model::Kind("tree".to_owned()),
    ] {
        assert!(copy(&mut pieces, 4, &wrong).is_err(), "{wrong:?}");
    }
}

/// Something new can stand in a shape too.
#[test]
fn new_objects_stand_in_a_shape() {
    let map = Map::Json(JSON.into());
    let mut pieces = Pieces::read(&map, 1.0);
    copy(&mut pieces, 0, &Model::Kind("ball".to_owned())).expect("there are balls");
    copy(&mut pieces, 1, &Model::Kind("player".to_owned())).expect("there are spawn points");
    let kinds: Vec<_> = pieces.items().iter().map(|item| item.kind).collect();
    assert_eq!(kinds, ["block", "block", "block", "spawn", "spawn"]);
}
