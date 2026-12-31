//! Tests for Reflex maps.

use super::{read as read_at, *};
use contracts::scenario::map::Map;
use physics::obstacles::Obstacles;

/// Reads a map of the current version.
fn read(text: &str) -> Layout {
    read_at(text, Point::default(), 1.0)
}

/// Objects without a position are 3340 cm lower in files up to version 2.4, after the scale of the map. The
/// game reads the version up to its second dot (`FUN_1411168a0`, `FUN_141119b50` of KovaaKs 3.9.16).
#[test]
fn old_versions_have_another_height() {
    let text = "global\n\tentity\n\t\ttype PlayerSpawn\n\tentity\n\t\ttype PlayerSpawn\n\t\tVector3 position 1 2 3\n";
    for (version, is_old) in [
        ("2.0.5.3", true),
        ("2.4.0", true),
        ("v2.8.2", true),
        ("2.5.0", false),
        ("3.0.3", false),
        ("2.0", false),
        ("", false),
    ] {
        let places = read_at(text, unplaced(version, 4.0), 4.0).places;
        let found = [0, 1].map(|place: usize| places[place].area.position.z * 4.0);
        assert_eq!(
            found,
            [if is_old { -3340.0 } else { 0.0 }, 8.0],
            "{version}"
        );
    }
}

/// A clipped ramp, which rises to the right. It is 100 wide, 50 high and 300
/// long.
const RAMP: &str = "reflex map version 8\nglobal\n\tbrush\n\t\tvertices\n\
    \t\t\t0.0 0.0 0.0\n\t\t\t100.0 0.0 0.0\n\t\t\t100.0 50.0 0.0\n\
    \t\t\t0.0 0.0 300.0\n\t\t\t100.0 0.0 300.0\n\t\t\t100.0 50.0 300.0\n\
    \t\tfaces\n\
    \t\t\t0.0 0.0 1.0 1.0 0.0 0 1 2 0x00000000 internal/editor/textures/editor_clip\n\
    \t\t\t0.0 0.0 1.0 1.0 0.0 3 4 5 0x00000000 internal/editor/textures/editor_clip\n";

/// The axes of a brush are put in the order of the neutral scenario.
#[test]
fn brushes_are_read() {
    let layout = read(RAMP);
    assert_eq!(layout.solids[0].surface, Surface::CharacterClip);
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
    assert_eq!(top(250.0, 80.0), Some(40.0));
    assert_eq!(top(250.0, 20.0), Some(10.0));
    assert_eq!(top(80.0, 250.0), None);
}

/// The material says what a brush stops, by the last face with one that matters (`FUN_141118160` of KovaaKs
/// 3.9.16).
#[test]
fn materials_are_read() {
    let mixed = RAMP.replacen("editor_clip", "editor_nolight", 1);
    assert_eq!(read(&mixed).solids[0].surface, Surface::CharacterClip);
    let other = RAMP.replace("internal/editor/textures/", "somewhere/else/");
    assert_eq!(read(&other).solids[0].surface, Surface::Wall);
    let deadly = RAMP.replace(
        "internal/editor/textures/editor_clip",
        "Common/materials/misc/blackout",
    );
    let deadly = read(&deadly);
    assert_eq!((deadly.solids.len(), deadly.left_out.len()), (0, 1));
    let glass = RAMP.replace("editor_clip", "editor_fullclip");
    assert_eq!(read(&glass).solids[0].surface, Surface::Glass);
    let shots = RAMP.replace("editor_clip", "editor_weaponclip");
    assert_eq!(read(&shots).solids[0].surface, Surface::ShotClip);
}

/// A box of 200 x 300 x 100 cm around a place 10 m to the right, with a material on all sides. Its corners are in the order of the game.
fn cube(material: &str) -> String {
    let corners = [
        "900 50 150",
        "1100 50 150",
        "1100 50 -150",
        "900 50 -150",
        "900 -50 150",
        "1100 -50 150",
        "1100 -50 -150",
        "900 -50 -150",
    ];
    let faces = [
        "0 1 2 3", "6 5 4 7", "2 1 5 6", "0 3 7 4", "3 2 6 7", "1 0 4 5",
    ];
    let corners: String = corners
        .iter()
        .map(|corner| format!("\t\t\t{corner}\n"))
        .collect();
    let faces = faces
        .iter()
        .map(|face| format!("\t\t\t0 0 1 1 0 {face} 0x00000000 {material}\n"));
    let faces: String = faces.collect();
    format!("\tbrush\n\t\tvertices\n{corners}\t\tfaces\n{faces}")
}

/// A box with the material that kills is a zone and stops nothing, and the box behind an object that moves characters is its zone. Another
/// object between them, or another shape, makes it a common block. The names of markers count in any case, wherever they are.
#[test]
fn boxes_can_be_zones() {
    let mover = "\tentity\n\t\ttype teleporter\n\t\tString32 target ONE\n";
    let marker = "\tentity\n\t\ttype Target\n\t\tVector3 position 1 2 3\n\t\tString32 name one\n";
    let map = |blocks: &[&str]| {
        read(&format!(
            "reflex map version 8\nglobal\n{}",
            blocks.concat()
        ))
    };
    let deadly = map(&[&cube("common/materials/misc/blackout")]);
    assert_eq!(deadly.solids, []);
    let [zone] = &deadly.zones[..] else {
        panic!("there is one zone")
    };
    assert!((zone.position - Point::new(0.0, 1000.0, 0.0)).length() < 1e-9);
    let size = zone.rotation.apply(zone.size).axes().map(f64::abs);
    assert!(
        (Point::from(size) - Point::new(300.0, 200.0, 100.0)).length() < 1e-6,
        "{size:?}"
    );
    assert_eq!(zone.effect, Effect::Hurt(KILLS));
    let plain = cube("");
    let gate = map(&[mover, &plain, marker]);
    assert_eq!(gate.solids[0].surface, Surface::Scenery);
    let place = match gate.zones[0].effect {
        Effect::Move(passage) => passage.place,
        other => panic!("{other:?}"),
    };
    assert_eq!(place, Point::new(3.0, 1.0, 2.0));
    for blocks in [&[mover, marker, &plain][..], &[marker, &plain, mover]] {
        let layout = map(blocks);
        assert_eq!(
            (layout.zones.len(), layout.solids[0].surface),
            (0, Surface::Wall)
        );
    }
}

/// Spawn points have a direction and teams, and missing values are zero.
#[test]
fn spawn_points_are_read() {
    let layout = read(
        "reflex map version 8\nglobal\n\tentity\n\t\ttype PlayerSpawn\n\
         \t\tVector3 position 10.0 20.0 30.0\n\t\tVector3 angles 90.0 0.0 0.0\n\
         \t\tBool8 teamB 0\n\tentity\n\t\ttype PlayerSpawn\n\t\tBool8 TeamA 0\n\
         \t\t// a note\n\tentity\n\t\ttype PlayerSpawn\n\
         \tentity\n\t\ttype CameraPath\n\tentity\n\t\ttype WorldSpawn\n",
    );
    let places = layout.places.iter();
    let found: Vec<_> = places
        .map(|place| (place.area.position, place.teams.0))
        .collect();
    let origin = Point::default();
    let first = Point::new(30.0, 10.0, 20.0);
    assert_eq!(found, [(first, 0b01), (origin, 0b10), (origin, 0b11)]);
    let front = Point::new(1.0, 0.0, 0.0);
    let front = layout.places[0].area.rotation.apply(front);
    assert!((front - Point::new(0.0, 1.0, 0.0)).length() < 1e-9);
    assert_eq!(layout.left_out.len(), 1);
}

/// A note after the start of a block changes nothing. One before it hides the block, without
/// changing the one above. So does anything before `global`, but nothing after it.
#[test]
fn blocks_can_be_hidden() {
    let layout = read(
        "reflex map version 8\nprefab box\n\tentity\n\t\ttype PlayerSpawn\nglobal\n\
         \tentity //a\n\t\ttype PlayerSpawn\n\t\tVector3 position 1.0 2.0 3.0\n\
         \t//entity //b\n\t\ttype PlayerSpawn\n\t\tVector3 position 4.0 5.0 6.0\n\
         prefab box\n\tentity\n\t\ttype PlayerSpawn\n\t\tVector3 position 7.0 8.0 9.0\n",
    );
    let places: Vec<_> = layout.places.iter().map(|it| it.area.position).collect();
    assert_eq!(
        places,
        [Point::new(3.0, 1.0, 2.0), Point::new(9.0, 7.0, 8.0)]
    );
}

/// A face with five corners ends the list of faces, so the brush is open there and at all later ones, and its other
/// faces are thin (`FUN_141116e50`, `FUN_141118900` and `FUN_1409f84f0` of KovaaKs 3.9.16). This one is a house
/// whose gables have five corners.
#[test]
fn faces_with_five_corners_are_open() {
    let text = "reflex map version 8\nglobal\n\tbrush\n\t\tvertices\n\
        \t\t\t0 0 0\n\t\t\t100 0 0\n\t\t\t100 100 0\n\t\t\t50 150 0\n\t\t\t0 100 0\n\
        \t\t\t0 0 300\n\t\t\t100 0 300\n\t\t\t100 100 300\n\t\t\t50 150 300\n\t\t\t0 100 300\n\
        \t\tfaces\n\
        \t\t\t0 0 1 1 0 0 1 6 5 0x00000000 \n\t\t\t0 0 1 1 0 1 2 7 6 0x00000000 \n\
        \t\t\t0 0 1 1 0 2 3 8 7 0x00000000 \n\t\t\t0 0 1 1 0 0 1 2 3 4 0x00000000 \n\
        \t\t\t0 0 1 1 0 3 4 9 8 0x00000000 internal/editor/textures/editor_clip\n";
    let layout = read(text);
    assert_eq!(layout.solids.len(), 3);
    assert_eq!(layout.solids[0].surface, Surface::Wall);
    let map = Map {
        solids: layout.solids,
        ..Map::default()
    };
    let obstacles = Obstacles::of(&map);
    let tops = |right| {
        let found = obstacles.column(150.0, right);
        let tops = found.iter().map(|heights| heights.max.round());
        tops.collect::<Vec<_>>()
    };
    let mut roofed = tops(75.0);
    roofed.sort_by(f64::total_cmp);
    assert_eq!(roofed, [1.0, 125.0]);
    assert_eq!(tops(25.0), [1.0]);
}

/// Broken brushes are left out, and lines outside of any block are ignored.
#[test]
fn broken_brushes_are_left_out() {
    let many = "0.0 0.0 0.0\n".repeat(10_000);
    for corners in ["", "1.0 2.0\n", "a b c\n1 2 3\n1 2 3\n1 2 3\n", &many] {
        let layout = read(&format!(
            "1 2 3\nglobal\n\tbrush\n\t\tvertices\n{}\t\tfaces\n\t\t\t0 1 2\n",
            corners.replace('\n', "\n\t\t\t")
        ));
        assert_eq!(layout.solids, [], "{corners}");
        assert_eq!(layout.left_out.len(), 1, "{corners}");
    }
    assert_eq!(read(""), Layout::default());
    assert_eq!(read("faces\nvertices\n"), Layout::default());
}

/// A spawn point has the way along the markers that it names, and none if one of them is missing.
#[test]
fn paths_are_read() {
    let text = "reflex map version 8\nglobal\n\tentity\n\t\ttype PlayerSpawn\n\
        \t\tString32 path one,two\n\t\tBool8 loopingPath 1\n\
        \tentity\n\t\ttype Target\n\t\tVector3 position 1.0 2.0 3.0\n\t\tString32 name one\n\
        \tentity\n\t\ttype Target\n\t\tVector3 position 4.0 5.0 6.0\n\t\tString32 name two\n";
    let layout = read(text);
    let path = layout.places[0].path.as_ref().expect("both are there");
    assert!(path.looping);
    let expected = [Point::new(3.0, 1.0, 2.0), Point::new(6.0, 4.0, 5.0)];
    assert_eq!(path.points, expected);
    let lost = read(&text.replace("name two", "name three"));
    assert!(lost.places[0].path.is_none());
}

/// An unknown kind does not end the object that has begun before it, so the lines after it still belong to that (0x141118160). A known one begins anew.
#[test]
fn unknown_kinds_change_nothing() {
    let read = |second: &str| {
        let text = format!(
            "reflex map version 8\nglobal\n\tentity\n\t\ttype PlayerSpawn\n\t\tBool8 teamA 0\n\t\ttype {second}\n\t\tVector3 position 1 2 3\n"
        );
        let places = read(&text).places;
        places
            .iter()
            .map(|place| (place.area.position, place.teams))
            .collect::<Vec<_>>()
    };
    let plain = read_at(
        "reflex map version 8\nglobal\n\tentity\n\t\ttype PlayerSpawn\n\t\tBool8 teamA 0\n\t\tVector3 position 1 2 3\n",
        Point::default(),
        1.0,
    );
    let plain: Vec<_> = plain
        .places
        .iter()
        .map(|place| (place.area.position, place.teams))
        .collect();
    assert_eq!(read("Foo"), plain);
    assert_ne!(read("PlayerSpawn"), plain);
}

/// A brush that kills and has no height is still a box in the game, but one without a turn, because one of its axes has no direction (0x1411166e0, 0x14094ba30).
#[test]
fn flat_boxes_have_no_turn() {
    let turned = [
        ("900 50 ", "1000 100 "),
        ("1100 50 ", "1100 0 "),
        ("1100 -50 ", "1000 -100 "),
        ("900 -50 ", "900 0 "),
    ];
    let zone = |heights: [&str; 2]| {
        let mut text = cube("common/materials/misc/blackout");
        for (from, to) in turned {
            for (height, other) in ["150", "-150"].into_iter().zip(heights) {
                text = text.replace(
                    &format!("\t\t\t{from}{height}\n"),
                    &format!("\t\t\t{to}{other}\n"),
                );
            }
        }
        let layout = read(&format!("reflex map version 8\nglobal\n{text}"));
        layout.zones.first().map(|zone| zone.rotation)
    };
    let upright = zone(["150", "-150"]).expect("it is a box");
    let is_turned = |part: f64| (0.6..0.8).contains(&part.abs());
    let mut parts = upright.axes().into_iter().flat_map(Point::axes);
    assert!(parts.any(is_turned), "{upright:?}");
    assert_eq!(zone(["150", "150"]), Some(Rotation::default()));
}
