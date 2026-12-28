//! Tests for the update of old maps.

use super::*;
use crate::file::format::Map;
use crate::map::read::Place;
use crate::read::map as maps;

/// A box, a wedge that nobody sees, a spawn point with a path, two markers and a camera.
const OLD: &str = "reflex map version 8\nglobal\n\tbrush\n\t\tvertices\n\
    \t\t\t0.0 0.0 0.0\n\t\t\t100.0 0.0 0.0\n\t\t\t0.0 50.0 0.0\n\t\t\t100.0 50.0 0.0\n\
    \t\t\t0.0 0.0 300.0\n\t\t\t100.0 0.0 300.0\n\t\t\t0.0 50.0 300.0\n\t\t\t100.0 50.0 300.0\n\
    \t\tfaces\n\t\t\t0.0 0.0 1.0 1.0 0.0 0 1 2 0x00000000 \n\
    \tbrush\n\t\tvertices\n\
    \t\t\t0.0 0.0 0.0\n\t\t\t100.0 0.0 0.0\n\t\t\t100.0 50.0 0.0\n\
    \t\t\t0.0 0.0 300.0\n\t\t\t100.0 0.0 300.0\n\t\t\t100.0 50.0 300.0\n\
    \t\tfaces\n\t\t\t0.0 0.0 1.0 1.0 0.0 0 1 2 0x00000000 internal/editor/textures/editor_clip\n\
    \tentity\n\t\ttype PlayerSpawn\n\t\tVector3 position 10.0 20.0 30.0\n\t\tVector3 angles 90.0 0.0 0.0\n\
    \t\tBool8 teamA 0\n\t\tString256 path one,two\n\t\tBool8 loopingPath 1\n\
    \tentity\n\t\ttype Target\n\t\tVector3 position 1.0 2.0 3.0\n\t\tString32 name one\n\
    \tentity\n\t\ttype Target\n\t\tVector3 position 4.0 5.0 6.0\n\t\tString32 name two\n\
    \tentity\n\t\ttype CameraPath\n";

/// Reads the pieces of a map and updates them.
fn updated_pieces<'a>(map: &'a Map<'a>) -> Pieces<'a> {
    let mut pieces = Pieces::read(map, 2.0);
    assert_eq!(pieces.update(), Ok(()));
    pieces
}

/// Tells whether two points are at the same place.
fn is_near(one: Point, other: Point) -> bool {
    (one - other).length() < 0.05
}

/// Tells whether each of some points is near one of others.
fn is_among(points: &[Point], others: &[Point]) -> bool {
    let mut points = points.iter();
    points.all(|one| others.iter().any(|other| is_near(*one, *other)))
}

/// Tells whether two spawn points do the same.
fn is_same(one: &Place, other: &Place) -> bool {
    let ways =
        [one, other].map(|place| place.path.as_ref().map(|path| (&path.points, path.looping)));
    let has_same_way = match ways {
        [Some((one, loops)), Some((other, turns))] => {
            loops == turns
                && one
                    .iter()
                    .zip(other)
                    .all(|(one, other)| is_near(*one, *other))
        }
        [None, None] => true,
        _ => false,
    };
    let is_there = is_near(one.area.position, other.area.position);
    is_there && one.teams.0 == other.teams.0 && has_same_way
}

/// The new map has the blocks, the spawn points and the paths of the old one at the same places.
#[test]
fn everything_stays_where_it_is() {
    let map = Map::Reflex(OLD.into());
    let pieces = updated_pieces(&map);
    let new = pieces.map();
    assert!(matches!(new, Map::Json(_)));
    let [before, after] = [maps::read(&map, 2.0, ""), maps::read(&new, 2.0, "")];
    assert_eq!((before.solids.len(), after.solids.len()), (2, 2));
    for (one, other) in before.solids.iter().zip(&after.solids) {
        assert_eq!(one.surface, other.surface);
        let corners = [one, other].map(|solid| solid.bodies().concat());
        assert!(is_among(&corners[0], &corners[1]) && is_among(&corners[1], &corners[0]));
    }
    assert_eq!((before.places.len(), after.places.len()), (1, 1));
    assert!(before.places[0].path.is_some());
    assert!(is_same(&before.places[0], &after.places[0]));
}

/// A box becomes a plain cube, and any other block a cut one.
#[test]
fn boxes_become_cubes() {
    let map = Map::Reflex(OLD.into());
    let pieces = updated_pieces(&map);
    let is_cut: Vec<_> = pieces.all[..2]
        .iter()
        .map(|piece| piece.text.contains("procedural"))
        .collect();
    assert_eq!(is_cut, [false, true]);
    assert_eq!(pieces.all.len(), 5);
}

/// The text of an updated map is one that the pieces can be read from again, and it takes shapes.
#[test]
fn updated_maps_can_be_changed() {
    let map = Map::Reflex(OLD.into());
    let new = updated_pieces(&map).map();
    let mut again = Pieces::read(&new, 2.0);
    assert!(!again.is_old() && again.free_colours().is_some());
    assert_eq!(again.text(), new.text());
    assert_eq!(again.items().len(), updated_pieces(&map).items().len());
    assert_eq!(again.update(), Ok(()));
    assert_eq!(again.text(), new.text());
}

/// Spawn points that an earlier change has made can still be taken back, and those that it took away come back.
#[test]
fn earlier_changes_can_be_taken_back() {
    let map = Map::Reflex(OLD.into());
    let mut pieces = Pieces::read(&map, 1.0);
    let old = pieces
        .items()
        .iter()
        .filter(|item| item.kind == "spawn")
        .count();
    let places = [[500.0, 0.0, 0.0], [500.0, 90.0, 0.0]];
    pieces.change = Some(4);
    assert_eq!(pieces.spread(&places, ["1", "2"], true), Ok(()));
    pieces.change = None;
    assert_eq!(pieces.update(), Ok(()));
    pieces.take_back(4);
    let items = pieces.items();
    let left: Vec<_> = items.iter().filter(|item| item.kind == "spawn").collect();
    assert_eq!(left.len(), old);
    assert!(left.iter().all(|item| item.change.is_none()));
}

/// A map with something that would get lost stays as it is.
#[test]
fn movers_are_refused() {
    let text = format!("{OLD}\tentity\n\t\ttype JumpPad\n\t\tString32 target one\n");
    let map = Map::Reflex(text.as_str().into());
    let mut pieces = Pieces::read(&map, 1.0);
    assert_eq!(pieces.update(), Err(MOVES));
    assert_eq!(pieces.text(), text);
}

/// The sides of a cut cube have the surfaces that KovaaKs gives them.
#[test]
fn sides_have_the_surfaces_of_the_game() {
    let sides = [1.0, 0.8, 0.05, -0.5, -0.95].map(old_side);
    assert_eq!(sides, ['g', 'r', 'w', 'r', 'c']);
}
