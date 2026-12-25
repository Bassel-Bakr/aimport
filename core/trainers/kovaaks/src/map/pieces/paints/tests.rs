//! Tests for the surfaces.

use super::*;
use crate::file::format::Map;

/// A map with two groups of two surfaces and a third one, and a brush for each of these surfaces.
fn map(used: &[(usize, &str)]) -> Map<'static> {
    let group =
        r#"{"ground":{"material":"A","pack":"Default"},"wall":{"material":"B","pack":"Default"}}"#;
    let brushes = used.iter().map(|(group, surface)| {
        format!(
            r#"{{"type":"brush","name":"Default","mesh":"Cube","materialSets":[{{"group":{group},"surface":"{surface}"}}]}}"#
        )
    });
    let brushes = brushes.collect::<Vec<_>>().join(",");
    let text = format!(r#"{{"materialSets":[{group},{group},{group}],"objects":[{brushes}]}}"#);
    Map::Json(text.into())
}

/// Only the first two groups count, and only what no brush uses.
#[test]
fn free_surfaces_are_counted() {
    assert_eq!(Pieces::read(&map(&[]), 1.0).free_colours(), Some(4));
    let used = [(0, "wall"), (0, "wall"), (1, "ground")];
    assert_eq!(Pieces::read(&map(&used), 1.0).free_colours(), Some(2));
}

/// Nobody sees a clip, so its surface is free.
#[test]
fn clips_use_no_surface() {
    let map = map(&[(0, "wall")])
        .text()
        .replace("Default\",\"mesh", "Clip\",\"mesh");
    let map = Map::Json(map.into());
    assert_eq!(Pieces::read(&map, 1.0).free_colours(), Some(4));
}

/// A colour changes only the text of its surface.
#[test]
fn colours_take_free_surfaces() {
    let map = map(&[(0, "wall"), (1, "wall")]);
    let mut pieces = Pieces::read(&map, 1.0);
    let paints = pieces
        .paint(&[("ff8800", false)])
        .expect("a surface is free");
    assert_eq!((paints[0].group, paints[0].surface.as_str()), (0, "ground"));
    let new: serde_json::Value = serde_json::from_str(&pieces.text()).expect("it is JSON");
    let mut old: serde_json::Value = serde_json::from_str(map.text()).expect("it is JSON");
    old["materialSets"][0]["ground"] = flat("ff8800", false);
    assert_eq!(new, old);
}

/// The same colour has one surface, and two have different ones.
#[test]
fn colours_share_surfaces() {
    let map = map(&[(0, "wall"), (1, "wall")]);
    let mut pieces = Pieces::read(&map, 1.0);
    let paints = pieces.paint(&[("ff8800", false), ("0088ff", false), ("ff8800", false)]);
    let paints = paints.expect("two surfaces are free");
    assert_eq!(paints[0], paints[2]);
    assert_ne!(paints[0], paints[1]);
    assert_eq!(
        pieces.paint(&[("0088ff", false)]),
        Ok(vec![paints[1].clone()])
    );
}

/// Without a free surface, nothing changes.
#[test]
fn full_maps_say_so() {
    let map = map(&[(0, "wall"), (0, "ground"), (1, "wall"), (1, "ground")]);
    let mut pieces = Pieces::read(&map, 1.0);
    assert_eq!(pieces.paint(&[("ff8800", false)]), Err(FULL));
    assert_eq!(pieces.text(), map.text());
}
