//! Tests for the new map. The reader has its own tests for the shapes of meshes.

use super::*;
use crate::file::format;
use crate::read::map as maps;
use crate::write::map::build;
use crate::zone::write::Frame;

/// Writes a map without bots, and returns it with the number of reasons.
fn write_map(map: &Map) -> (String, usize) {
    let mut reasons = Vec::new();
    let player = Frame {
        half: 85.0,
        gravity: 800.0,
        moves: true,
    };
    (build(map, player, &[], &mut reasons).text, reasons.len())
}

/// Returns the corners of a body that is lower on the right and ahead.
fn wedge() -> Vec<Point> {
    let outline = [(-0.5, -0.5), (0.5, -0.5), (0.1, 0.5), (-0.5, 0.5)];
    let top = |x: f64, y: f64| if y < 0.0 { 0.5 } else { -0.2 * x };
    let corners = outline.map(|(x, y)| [Point::new(x, y, -0.5), Point::new(x, y, top(x, y))]);
    corners.concat()
}

/// Builds a solid that is turned around all axes.
fn solid(shape: Shape) -> Solid {
    Solid {
        shape,
        position: Point::new(300.0, -200.0, 500.0),
        rotation: Rotation::from_degrees(25.0, -35.0, 50.0),
        size: Point::new(400.0, 300.0, 200.0),
        surface: Surface::Wall,
    }
}

/// Every shape fills the same space after it was written and read again.
#[test]
fn shapes_are_kept() {
    for shape in [
        Shape::Box,
        Shape::Convex(wedge()),
        Shape::Cylinder,
        Shape::Tube(0.75),
        Shape::Tube(0.3),
        Shape::Dome(0.9),
        Shape::Cone,
        Shape::Ball,
        Shape::Quarter,
        Shape::Cove,
    ] {
        let map = Map {
            solids: vec![solid(shape)],
            ..Map::default()
        };
        let text = write_map(&map).0;
        let read = Map {
            solids: maps::read(&format::Map::Json(text.into()), 1.0, "").solids,
            ..Map::default()
        };
        let [before, after] = [&map, &read].map(Obstacles::of);
        let height = |solids: &physics::obstacles::Obstacles, x: i32, y: i32| -> f64 {
            let column = solids.column(f64::from(x), f64::from(y)).into_iter();
            column.map(|range| range.max - range.min).sum()
        };
        for x in (50..550).step_by(37) {
            for y in (-450..50).step_by(31) {
                let step = (height(&before, x, y) - height(&after, x, y)).abs();
                assert!(step < 25.0, "{:?} at {x} {y}: {step}", map.solids[0].shape);
            }
        }
    }
}

/// Other surfaces have other names, and shapes that the game has stay one
/// brush.
#[test]
fn brushes_have_names() {
    let surfaces = [
        (Surface::Wall, "Default"),
        (Surface::Glass, "FullClip"),
        (Surface::CharacterClip, "Clip"),
        (Surface::ShotClip, "WeaponClip"),
        (Surface::Scenery, "DefaultNoCollision"),
    ];
    for (surface, name) in surfaces {
        let ball = Solid {
            surface,
            ..solid(Shape::Ball)
        };
        let found = brushes(&ball, &known_meshes(), side, 1.0);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0]["mesh"], "Sphere");
        assert_eq!(found[0]["name"], name);
        assert_eq!(found[0]["materialSets"].as_array().map(Vec::len), Some(4));
    }
    let cut = brushes(&solid(Shape::Convex(wedge())), &known_meshes(), side, 1.0);
    assert_eq!(cut.len(), 1);
    assert_eq!(cut[0]["mesh"], "Cube");
    let sides = cut[0]["procedural"].as_array().map(Vec::len);
    assert_eq!(sides, Some(7));
    assert_eq!(cut[0]["materialSets"].as_array().map(Vec::len), sides);
}

/// The text has the layout of the game, and an empty map gets what it needs.
#[test]
fn empty_maps_are_completed() {
    let (text, reasons) = write_map(&Map::default());
    assert_eq!(reasons, 3);
    for part in [
        "{\r\n    \"materialSets\": [\r\n        {\r\n            \"ceiling\": {",
        "\r\n            \"location\": \"0.000000, 0.000000, 87.000000\",",
        "\r\n            \"location\": \"1000.000000, 0.000000, 87.000000\",",
        "        }\r\n    ],\r\n    \"version\": \"1.0.0\"\r\n}",
    ] {
        assert!(text.contains(part), "{part}");
    }
    assert!(!text.replace("\r\n", "").contains(['\r', '\n']));
    let layout = maps::read(&format::Map::Json(text.into()), 1.0, "");
    assert_eq!(layout.solids.len(), 1);
}
