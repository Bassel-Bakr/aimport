//! Tests for the pieces.

use super::*;
use crate::read::map as maps;
use geometry::space::Point;

/// A map with a cube, a volume for bots and a zone.
const JSON: &str = r#"{ "version": "1.0.0", "objects": [
        {"type":"brush","name":"Default","mesh":"Cube","location":"10.0, 20.0, 30.0",
         "rotation":"0.0, 0.0, 90.0","scale":"1.0, 2.0, 4.0","unknown":[1.50]},
        {"type":"gameObject","name":"SpawnVolume","location":"0.0, 0.0, 0.0",
         "rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0"},
        {"type":"gameObject","name":"Hurt","location":"5.0, 5.0, 5.0",
         "rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0","properties":[{"name":"Damage","value":9.0}]}
        ], "other": 1.0 }"#;

/// A map with a block and a spawn point.
const REFLEX: &str = "reflex map version 8\nglobal\n\tbrush\n\t\tvertices\n\
    \t\t\t0.0 0.0 0.0\n\t\t\t100.0 0.0 0.0\n\t\t\t0.0 50.0 0.0\n\t\t\t0.0 0.0 300.0\n\
    \t\tfaces\n\t\t\t0.0 0.0 1.0 1.0 0.0 0 1 2 0x00000000 \n\
    \tentity\n\t\ttype PlayerSpawn\n\t\tVector3 position 1.0 2.0 3.0\n\t\tBool8 teamB 0\n\
    \tentity\n\t\ttype CameraPath\nprefab a\n\tbrush\n";

/// Both maps.
fn maps() -> [Map<'static>; 2] {
    [Map::Json(JSON.into()), Map::Reflex(REFLEX.into())]
}

/// A map that nobody changes keeps its text.
#[test]
fn untouched_maps_stay_the_same() {
    for map in maps() {
        assert_eq!(Pieces::read(&map, 2.0).text(), map.text());
    }
}

/// Every item is where the reader has it.
#[test]
fn items_are_where_they_are_read() {
    for map in maps() {
        let layout = maps::read(&map, 1.0, "");
        let items = Pieces::read(&map, 1.0).items();
        let of = |kind| items.iter().filter(move |item| item.kind == kind);
        let is_near = |one: Point, other: [f64; 3]| (one - other.into()).length() < 1e-6;
        for (solid, item) in layout.solids.iter().zip(of("block")) {
            assert!(is_near(solid.position, item.middle), "{item:?}");
            assert!(is_near(solid.size, item.size), "{item:?}");
        }
        for (place, item) in layout.places.iter().zip(of("spawn")) {
            assert!(is_near(place.area.position, item.middle), "{item:?}");
        }
        for (zone, item) in layout.zones.iter().zip(of("zone")) {
            assert!(is_near(zone.position, item.middle), "{item:?}");
            assert!(is_near(zone.size, item.size), "{item:?}");
        }
        let counts = [layout.solids.len(), layout.places.len(), layout.zones.len()];
        assert_eq!(
            counts,
            ["block", "spawn", "zone"].map(|kind| of(kind).count())
        );
    }
}

/// An item that somebody moves, turns and stretches is there afterwards, and nothing else changes. A Reflex
/// block that is turned has another box, so that is not here.
#[test]
fn items_can_be_moved() {
    let place = |yaw| [[100.0, 200.0, 300.0], [40.0, 50.0, 60.0], [0.0, 0.0, yaw]];
    for (map, wanted) in maps().iter().zip([place(30.0), place(0.0)]) {
        let old = Pieces::read(map, 2.0).items();
        let mut pieces = Pieces::read(map, 2.0);
        pieces.place(&old[0].id, wanted).expect("it is movable");
        let items = pieces.items();
        let middle = Point::from(items[0].middle) - wanted[0].into();
        assert!(middle.length() < 1e-3, "{:?}", items[0]);
        assert_eq!(items[1..], old[1..]);
        assert!(pieces.place("99", wanted).is_err());
    }
    let map = &maps()[0];
    let mut pieces = Pieces::read(map, 1.0);
    pieces.place("0", place(30.0)).expect("it is movable");
    assert!(
        pieces
            .text()
            .contains(r#""scale":"0.400000, 0.500000, 0.600000","unknown":[1.50]}"#)
    );
}

/// A copy is next to its original, and can be taken away again.
#[test]
fn items_can_be_copied_and_removed() {
    for map in maps() {
        let mut pieces = Pieces::read(&map, 1.0);
        let old = pieces.items();
        pieces.copy(&old[0].id).expect("it can be copied");
        let copied = Map::parse_again(&map, pieces.text());
        let mut pieces = Pieces::read(&copied, 1.0);
        let items = pieces.items();
        assert_eq!(items.len(), old.len() + 1);
        let copy = items.last().expect("there are items");
        assert_eq!(copy.size.map(f64::round), old[0].size.map(f64::round));
        assert_ne!(copy.middle, old[0].middle);
        pieces.remove(&copy.id).expect("it can be removed");
        assert_eq!(pieces.items(), old);
        pieces.remove(&old[0].id).expect("it can be removed");
        let left = Map::parse_again(&map, pieces.text());
        assert_eq!(Pieces::read(&left, 1.0).items().len(), old.len() - 1);
    }
}

/// Something new is where it is wanted, and for the team that it is meant for.
#[test]
fn items_are_added() {
    let empty = Map::Json(r#"{"objects": [ ], "version": "1.0.0"}"#.into());
    let [json, reflex] = maps();
    for (map, count) in [(json, 7), (reflex, 4), (empty, 7)] {
        let mut pieces = Pieces::read(&map, 2.0);
        let (old, kinds) = (pieces.items().len(), pieces.kinds());
        assert_eq!(kinds.len(), count);
        for kind in &kinds {
            let added = pieces.add(kind.id, [100.0, 200.0, 300.0], ["1", "0"]);
            added.expect("it is one of the kinds");
        }
        assert!(pieces.add("tree", [0.0; 3], ["1", "2"]).is_err());
        let new = Map::parse_again(&map, pieces.text());
        let items = Pieces::read(&new, 2.0).items();
        assert_eq!(items.len(), old + count);
        for item in &items[old..] {
            let away = Point::from(item.middle) - Point::new(100.0, 200.0, 300.0);
            assert!(away.length() < 1e-3, "{item:?}");
            assert!(!item.can_size || item.size.iter().all(|size| (size - 100.0).abs() < 1e-3));
        }
        let layout = maps::read(&new, 1.0, "");
        let teams: Vec<_> = layout.places.iter().map(|place| place.teams).collect();
        assert!(teams.ends_with(&[Teams(0b10), Teams(0b01)]), "{teams:?}");
    }
    let damaged = Map::Json("{".into());
    let mut damaged = Pieces::read(&damaged, 1.0);
    assert!(damaged.kinds().is_empty());
    assert!(damaged.add("cube", [0.0; 3], ["1", "2"]).is_err());
}

impl Map<'_> {
    /// Builds a map of the same kind with another text.
    fn parse_again(&self, text: String) -> Map<'static> {
        match self {
            Self::Json(_) => Map::Json(text.into()),
            Self::Reflex(_) => Map::Reflex(text.into()),
        }
    }
}

/// Only "Invisible walls" shows a zone that hurts, so nothing else lets somebody select it.
#[test]
fn zones_that_hurt_are_hidden() {
    let map = Map::Json(JSON.into());
    let items = Pieces::read(&map, 1.0).items();
    let hidden: Vec<_> = items.iter().filter(|item| item.is_hidden).collect();
    assert_eq!(hidden.len(), 1);
    assert_eq!(hidden[0].kind, "zone");
}
