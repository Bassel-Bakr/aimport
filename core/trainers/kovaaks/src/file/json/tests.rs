//! Tests for JSON maps.

use super::*;
use crate::recorded::Table;
use crate::recorded::compare_equal;
use contracts::model::map::Map;
use physics::obstacles::Obstacles;

/// Reads a map with one object, which has these fields.
fn read_object(fields: &str) -> Layout {
    read(&format!(r#"{{"objects":[{{{fields}}}]}}"#), 1.0)
}

/// Returns the fields of a brush with some more ones.
fn brush(name: &str, location: &str, scale: &str, more: &str) -> String {
    format!(
        r#""type":"brush","name":"{name}","mesh":"Cube","location":"{location}",
            "rotation":"0.0, 0.0, 0.0","scale":"{scale}"{more}"#
    )
}

/// Reads a spawn point with a list of names, which has quotes around it.
fn spawn_point(names: &str) -> Place {
    let mut layout = read_object(&format!(
        r#""type":"gameObject","name":"SpawnPoint","location":"0.0, 0.0, 0.0",
            "rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0","properties":[
            {{"name":"PermittedCharacterProfiles","value":{names}}}]"#
    ));
    layout.places.remove(0)
}

/// A list of names at a spawn point decides who may appear there.
#[test]
fn spawn_points_are_for_some_characters() {
    Table::read("spawn_point_names").check(&[], 0, |row| {
        let place = spawn_point(row.text("PermittedCharacterProfiles"));
        let is_for = place.is_for(&row.quoted("Name"));
        compare_equal(is_for, row.text("may spawn there") == "yes")
    });
}

/// Nothing of the names at a spawn point is trimmed.
#[test]
fn names_at_spawn_points_are_kept() {
    Table::read("spawn_point_text").check(&[], 0, |row| {
        let place = spawn_point(row.text("value"));
        compare_equal(place.characters, row.quoted("text in the point"))
    });
}

/// The name of a brush says what it stops, and its place is that of a corner.
#[test]
fn brushes_are_read() {
    for (name, surface) in [
        ("Default", Surface::Wall),
        ("FullClip", Surface::Glass),
        ("Clip", Surface::CharacterClip),
        ("WeaponClip", Surface::ShotClip),
        ("DefaultNoCollision", Surface::Scenery),
    ] {
        let layout = read_object(&brush(name, "10.0, 20.0, 30.0", "1.0, 2.0, 4.0", ""));
        assert_eq!(layout.solids.len(), 1, "{:?}", layout.left_out);
        let solid = &layout.solids[0];
        assert_eq!(solid.surface, surface);
        assert_eq!(solid.shape, Shape::Box);
        assert_eq!(solid.position, Point::new(60.0, 120.0, 230.0));
        assert_eq!(solid.size, Point::new(100.0, 200.0, 400.0));
    }
}

/// The corners of a cut cube are made as long as a cube again.
#[test]
fn cut_cubes_are_read() {
    let outline = ["0.0, 0.0", "25.0, 0.0", "0.0, 25.0"];
    let corners = outline.map(|corner| [0, 25].map(|z| format!("{corner}, {z}.0")));
    let vertices = corners.as_flattened().iter();
    let vertices: Vec<_> = vertices
        .map(|corner| format!(r#"{{"location":"{corner}"}}"#))
        .collect();
    let more = format!(r#","procedural":[{{"vertices":[{}]}}]"#, vertices.join(","));
    let layout = read_object(&brush("Default", "0.0, 0.0, 0.0", "3.0, 1.0, 2.0", &more));
    let map = Map {
        solids: layout.solids,
        ..Map::default()
    };
    let obstacles = Obstacles::of(&map);
    let top = |x, y| {
        obstacles
            .column(x, y)
            .first()
            .map(|found| found.max.round())
    };
    assert_eq!(top(190.0, 30.0), Some(200.0));
    assert_eq!(top(220.0, 30.0), None);
    assert_eq!(top(30.0, 190.0), None);
}

/// Returns the procedural mesh of a strip of quads in the plane at x 0, each 10 long and 2
/// high, whose corners may be moved out of that plane.
fn strip(quads: usize, bend: impl Fn(usize) -> f64) -> String {
    let ends = (0..=quads).flat_map(|it| [0, 2].map(move |z| (it, z)));
    let vertices = ends.enumerate().map(|(index, (it, z))| {
        format!(r#"{{"location":"{}, {}.0, {z}.0"}}"#, bend(index), 10 * it)
    });
    let triangles = (0..quads).flat_map(|it| {
        let a = 2 * it;
        [a, a + 1, a + 3, a, a + 3, a + 2]
    });
    let indices = triangles.map(|it| it.to_string());
    format!(
        r#","procedural":[{{"vertices":[{}],"indices":[{}]}}]"#,
        vertices.collect::<Vec<_>>().join(","),
        indices.collect::<Vec<_>>().join(",")
    )
}

/// A flat mesh with more corners than a convex body may have is a drawing of thin boxes, whose
/// corners are times the scale of the map. One that is not flat is cut into boxes.
#[test]
fn drawings_are_read() {
    let flat = brush(
        "DefaultNoCollision",
        "100.0, 0.0, 0.0",
        "1.0, 1.0, 1.0",
        &strip(17, |_| 0.0),
    );
    let layout = read(&format!(r#"{{"objects":[{{{flat}}}]}}"#), 2.0);
    assert!(layout.left_out.is_empty(), "{:?}", layout.left_out);
    assert_eq!(layout.solids.len(), 17);
    assert!(layout.solids.iter().all(|it| it.shape == Shape::Box));
    let first = &layout.solids[0];
    assert!((first.position - Point::new(100.0, 10.0, 2.0)).length() < 1e-9);
    assert_eq!(first.surface, Surface::Scenery);
    let bent = strip(17, |index| [0.0, 5.0][index % 4 / 2]);
    let layout = read_object(&brush("Default", "0.0, 0.0, 0.0", "1.0, 1.0, 1.0", &bent));
    assert!(layout.left_out.is_empty(), "{:?}", layout.left_out);
    assert_eq!(layout.solids.len(), 8);
    assert!(layout.solids.iter().all(|it| it.shape == Shape::Box));
}

/// A prop that stops something is built where its mesh is, in centimetres of the mesh times its
/// scale.
#[test]
fn props_are_read() {
    let floor = r#""type":"prop","name":"PixelWoodenStrut","location":"10.0, 0.0, 32.0",
            "rotation":"0.0, 90.0, 0.0","scale":"2.0, 1.0, 0.5",
            "properties":[{"name":"EnableCollision","value":true}]"#;
    let layout = read_object(floor);
    assert!(layout.left_out.is_empty(), "{:?}", layout.left_out);
    assert_eq!(layout.solids.len(), 1);
    assert_eq!(layout.solids[0].size, Point::new(64.0, 32.0, 128.0));
    assert_eq!(layout.solids[0].surface, Surface::Wall);
    assert_eq!(layout.caveats.len(), 1);
}

/// A prop that stops nothing is scenery, and one without a shape is only decoration.
#[test]
fn props_without_collision_are_scenery() {
    let prop = |name: &str| {
        format!(
            r#""type":"prop","name":"{name}","location":"0.0, 0.0, 0.0",
                "rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0""#
        )
    };
    let layout = read_object(&prop("Tree"));
    assert_eq!(layout.props[0].len(), 10);
    let mut surfaces = layout.props[0].iter().map(|solid| solid.surface);
    assert!(surfaces.all(|surface| surface == Surface::Scenery));
    let layout = read_object(&prop("SomethingElse"));
    assert_eq!(
        layout.left_out.keys().next().map(|it| it.1),
        Some(DECORATION)
    );
}

/// The trunk of a solid tall tree is a wall, and its leaves are scenery.
#[test]
fn leaves_of_solid_trees_are_scenery() {
    let tree = r#""type":"prop","name":"TallTree","location":"0.0, 0.0, 0.0",
            "rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0","EnableCollision":true"#;
    let layout = read_object(tree);
    assert_eq!(layout.solids.len(), 2);
    assert!(layout.solids.iter().all(|it| it.surface == Surface::Wall));
    assert_eq!(layout.props.len(), 1);
    assert_eq!(layout.props[0][0].surface, Surface::Scenery);
}

/// Water is a block around its place, 200 cm times its scale long.
#[test]
fn water_is_scenery() {
    let water = r#""type":"gameObject","name":"Water","location":"10.0, 20.0, 30.0",
            "rotation":"0.0, 0.0, 0.0","scale":"0.1, 6.5, 5.5""#;
    let layout = read_object(water);
    assert_eq!(layout.solids, []);
    let block = &layout.props[0][0];
    assert_eq!(block.size, Point::new(20.0, 1300.0, 1100.0));
    assert_eq!(block.position, Point::new(10.0, 20.0, 30.0));
    assert_eq!(block.surface, Surface::Scenery);
}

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
    let layout = read(
        &format!(r#"{{"objects":[{{{}}}]}}"#, objects.join("},{")),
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
        let found = read(&map, 1.0).zones[0].position;
        assert!((found - middle).length() < 1e-9, "{version}: {found:?}");
    }
}

/// What is not converted is counted with its reason, and nothing in a file
/// makes the reader fail.
#[test]
fn odd_objects_are_left_out() {
    let one = "1.0, 1.0, 1.0";
    for (fields, reason) in [
        (r#""type":"gameObject","name":"Hurt""#, "damage"),
        (r#""type":"gameObject","name":"JumpPad""#, "target"),
        (r#""type":"gameObject","name":"Teleporter""#, "target"),
        (r#""type":"gameObject","name":"SpawnPoint""#, "usable"),
        (r#""type":"gameObject","name":"Eye""#, "no such object"),
        (r#""type":"gameObject","name":"Water""#, "usable"),
        (r#""type":"gameObject","name":"TextLabel""#, "decoration"),
        (r#""type":"gameObject","name":"Flag""#, "does not know"),
        (r#""type":"prop","name":"Nothing""#, "decoration"),
        (
            r#""type":"prop","name":"Nothing","EnableCollision":true"#,
            "does not know",
        ),
        (r#""type":"brush","name":"Water""#, "does not know"),
        (r#""type":"brush","name":"Default","mesh":"Cube""#, "usable"),
        (&brush("Default", "1.0, nan, 1.0", one, ""), "usable"),
        (&brush("Default", one, "1.0, 1.0, -1.0", ""), "usable"),
        (&brush("Default", one, one, r#","procedural":[]"#), "usable"),
        (r#""type":7"#, "does not know"),
    ] {
        let layout = read_object(fields);
        assert_eq!(layout.solids, [], "{fields}");
        assert_eq!(layout.places, [], "{fields}");
        let left_out: Vec<_> = layout.left_out.iter().collect();
        assert_eq!(left_out.len(), 1, "{fields}");
        assert!(left_out[0].0.1.contains(reason), "{fields}: {left_out:?}");
    }
    assert_eq!(read("{}", 1.0), Layout::default());
    assert_eq!(read(r#"{"objects":7}"#, 1.0), Layout::default());
    let nested = format!("{}{}", "[".repeat(10_000), "]".repeat(10_000));
    assert_eq!(read(&nested, 1.0).caveats.len(), 1);
}
