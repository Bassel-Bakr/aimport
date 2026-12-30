//! Tests for the layers of tracks.

use super::*;
use crate::AIMBEAST;
use crate::path::samples::along;
use crate::path::ways::bent;
use contracts::scenario::map::Path;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::Rotation;

/// A path that comes back along the same corners gets its whole way back in one layer, and stays on its track.
#[test]
fn ways_back_along_corners_get_one_layer() {
    let corner = |index: usize| {
        let height = if index.is_multiple_of(2) { 0.0 } else { 350.0 };
        Point::new(900.0, 60.0 * index as f64, height)
    };
    let path = Path {
        points: (0..8).chain((1..7).rev()).map(corner).collect(),
        speed: 272.0,
        trip: None,
    };
    let mut tracks = [bent(&path, 8.0).expect("the path bends")];
    assert!(!tracks[0].blocked().is_empty());
    let walls = Obstacles::default();
    let deeper = layer(&mut tracks, Point::default(), &[], &walls, true);
    assert_eq!(deeper, Some(vec![reach(8.0) + AIMBEAST.path_gates.allowed]));
    let nearer = tracks[0].paces.iter().filter(|pace| **pace > 280.0);
    assert!(nearer.count() >= 5, "{:?}", tracks[0].paces);
    assert!(tracks[0].blocked().is_empty());
    assert!(tracks[0].tune(Some(45.0)));
}

/// Returns a track that runs back over itself, 30 m away.
fn way_and_back() -> Track {
    let corners = vec![
        Point::new(3000.0, 0.0, 0.0),
        Point::new(3000.0, 1600.0, 0.0),
        Point::new(3000.0, 1600.0, 5.0),
        Point::new(3000.0, 0.0, 5.0),
    ];
    along(corners, 20.0, 400.0)
}

/// A bot that turns back between two gates changes its layer at about its own speed, and stays on its track.
#[test]
fn turns_between_gates_keep_the_speed() {
    let corners = vec![
        Point::new(3000.0, 0.0, 0.0),
        Point::new(3000.0, 1000.0, 0.0),
    ];
    let mut tracks = [along(corners, 20.0, 400.0)];
    let mut ways = tracks[0].points.windows(2);
    assert!(ways.any(|way| (way[1] - way[0]).length() < 1.0));
    let walls = Obstacles::default();
    layer(&mut tracks, Point::default(), &[], &walls, false).expect("one is free");
    let fastest = tracks[0].paces.iter().copied().fold(0.0, f64::max);
    assert!(fastest < 800.0, "{fastest}");
    assert!(tracks[0].tune(Some(60.0)));
}

/// Returns a wall across the way of the player's view at a distance.
fn wall(distance: f64) -> Solid {
    Solid {
        shape: Shape::Box,
        position: Point::new(distance, 0.0, 0.0),
        rotation: Rotation::default(),
        size: Point::new(20.0, 8000.0, 8000.0),
        surface: Surface::Wall,
    }
}

/// A wall right behind a path moves its layers towards the player, and one on both sides leaves none.
#[test]
fn walls_move_layers_to_the_player() {
    let track = way_and_back();
    let mut tracks = [track.clone()];
    let behind = wall(3040.0);
    let walls = Obstacles::new([&behind]);
    let deeper = layer(&mut tracks, Point::default(), &[], &walls, false).expect("one is free");
    assert!(deeper[0] <= -reach(20.0), "{deeper:?}");
    assert!(tracks[0].keeps_apart());
    assert!(tracks[0].points.iter().all(|point| point.x < 3000.1));
    let walls = Obstacles::new([&behind, &wall(2960.0)]);
    assert_eq!(
        layer(&mut [track], Point::default(), &[], &walls, false),
        None
    );
}

/// A path that runs back over itself gets a layer farther away from the player for its way back, and
/// then keeps apart from itself.
#[test]
fn ways_back_get_layers() {
    let track = way_and_back();
    let mut tracks = [track];
    assert!(!tracks[0].keeps_apart());
    let walls = Obstacles::default();
    let deeper = layer(&mut tracks, Point::default(), &[], &walls, false).expect("one is free");
    assert!(deeper[0] >= reach(20.0), "{deeper:?}");
    assert!(tracks[0].keeps_apart());
    let farthest = tracks[0]
        .points
        .iter()
        .map(|point| point.x)
        .fold(0.0, f64::max);
    assert!(farthest > 3000.0 + reach(20.0), "{farthest}");
}
