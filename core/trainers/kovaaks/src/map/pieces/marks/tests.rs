//! Tests for what is known about meshes.

use super::*;
use crate::file::format::Map;
use crate::map::write::{new_brush, show_map};
use contracts::draft::Coat;
use geometry::solid::Surface;

/// A map with a wall.
fn walled() -> Map<'static> {
    let wall = new_brush("Cube", Surface::Wall).expect("it can be written");
    Map::Json(show_map(&[wall]).into())
}

/// A triangle in a colour.
fn triangle(colour: &str) -> Coat {
    Coat {
        colour: colour.to_owned(),
        corners: vec![[500.0, 0.0, 0.0], [500.0, 90.0, 0.0], [500.0, 0.0, 60.0]],
        triangles: vec![[0, 1, 2]],
        light: Vec::new(),
    }
}

/// A block that a shape replaces is not seen any more, but still stops bodies and shots at the same place.
#[test]
fn hidden_walls_stop_everything() {
    let map = walled();
    let mut pieces = Pieces::read(&map, 2.0);
    let old = pieces.items();
    assert!(old[0].can_hide);
    assert_eq!(pieces.hide(&old[0].id), Ok(()));
    let new = pieces.items();
    let names: Vec<_> = new.iter().map(|item| item.name.as_str()).collect();
    assert_eq!(names, ["Cube (Clip)", "Cube (WeaponClip)"]);
    for item in &new {
        assert_eq!((item.middle, item.size), (old[0].middle, old[0].size));
        assert!(item.is_hidden && !item.can_hide);
    }
}

/// Going back takes away what a change has made, but neither what was there before nor what was copied from it.
#[test]
fn changes_can_be_taken_back() {
    let map = walled();
    let mut pieces = Pieces::read(&map, 1.0);
    pieces.change = Some(3);
    let shape = pieces.shape(&[triangle("ff8800")], None, Some("mine"));
    assert_eq!(shape, Ok(()));
    pieces.change = None;
    assert_eq!(pieces.copy("1"), Ok(()));
    pieces.take_back(3);
    let items = pieces.items();
    let found: Vec<_> = items.iter().map(|item| item.change).collect();
    assert_eq!(found, [None, Some(3)]);
    let mesh = items[1].mesh.as_ref().expect("it is a mesh");
    assert_eq!((mesh.corners, mesh.note.as_deref()), (3, Some("mine")));
    assert_eq!(mesh.colours, ["ff8800"]);
}

/// A shape that was moved, stretched and turned is there at once.
#[test]
fn shapes_can_be_somewhere_else() {
    let map = walled();
    let mut pieces = Pieces::read(&map, 2.5);
    let place = [[10.0, -200.0, 300.0], [0.0, 180.0, 30.0], [0.0, 0.0, 90.0]];
    let shape = pieces.shape(&[triangle("ff8800")], Some(place), None);
    assert_eq!(shape, Ok(()));
    let item = pieces.items().pop().expect("it is there");
    let is = [item.middle, item.size, item.turn];
    let pairs = is.as_flattened().iter().zip(place.as_flattened());
    assert!(
        pairs.clone().all(|(is, wanted)| (is - wanted).abs() < 0.1),
        "{is:?}"
    );
}

/// Settings belong to a mesh as long as it has the same place and the same count of corners.
#[test]
fn settings_stay_with_their_mesh() {
    let map = walled();
    let mut pieces = Pieces::read(&map, 1.0);
    assert_eq!(
        pieces.shape(&[triangle("ff8800")], None, Some("mine")),
        Ok(())
    );
    let marks = pieces.marks();
    let text = pieces.text();
    let map = Map::Json(text.into());
    let read = |marks: Vec<Mark>| {
        let mut pieces = Pieces::read(&map, 1.0);
        pieces.annotate(marks);
        pieces.marks()
    };
    assert_eq!(read(marks.clone()), marks);
    let other = Mark {
        corners: 4,
        ..marks[0].clone()
    };
    let nothing = Mark {
        at: 9,
        ..marks[0].clone()
    };
    assert_eq!(read(vec![other, nothing]), []);
}
