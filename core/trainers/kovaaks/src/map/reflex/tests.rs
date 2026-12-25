//! Tests for Reflex maps.

use super::*;
use contracts::scenario::map::Map;
use physics::obstacles::Obstacles;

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

/// The material says what a brush stops. One with different faces is a wall.
#[test]
fn materials_are_read() {
    let mixed = RAMP.replacen("editor_clip", "editor_nolight", 1);
    assert_eq!(read(&mixed).solids[0].surface, Surface::Wall);
    let glass = RAMP.replace("editor_clip", "editor_fullclip");
    assert_eq!(read(&glass).solids[0].surface, Surface::Glass);
    let shots = RAMP.replace("editor_clip", "editor_weaponclip");
    assert_eq!(read(&shots).solids[0].surface, Surface::ShotClip);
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
/// changing the one above. So does anything that is not in `global`.
#[test]
fn blocks_can_be_hidden() {
    let layout = read(
        "reflex map version 8\nprefab box\n\tentity\n\t\ttype PlayerSpawn\nglobal\n\
         \tentity //a\n\t\ttype PlayerSpawn\n\t\tVector3 position 1.0 2.0 3.0\n\
         \t//entity //b\n\t\ttype PlayerSpawn\n\t\tVector3 position 4.0 5.0 6.0\n",
    );
    let places: Vec<_> = layout.places.iter().map(|it| it.area.position).collect();
    assert_eq!(places, [Point::new(3.0, 1.0, 2.0)]);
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
        \t\tString256 path one,two\n\t\tBool8 loopingPath 1\n\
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
