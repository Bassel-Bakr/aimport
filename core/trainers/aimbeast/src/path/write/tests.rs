//! Tests for the tracks.

use super::*;
use geometry::solid::Shape;
use geometry::solid::Solid;
use geometry::solid::Surface;

/// Returns a track around a square with sides of this length.
fn square(side: f64, speed: f64) -> Track {
    let path = Path {
        points: vec![
            Point::new(0.0, 0.0, 0.0),
            Point::new(0.0, side, 0.0),
            Point::new(0.0, side, side),
            Point::new(0.0, 0.0, side),
        ],
        speed,
    };
    Track::new(even_points(&path.points, spacing(20.0, speed)), 20.0, &path)
}

/// Points are equally far apart, and the last one is the first again.
#[test]
fn points_are_even() {
    let points = even_points(
        &[Point::new(0.0, 0.0, 0.0), Point::new(0.0, 100.0, 0.0)],
        40.0,
    );
    assert_eq!(points.len(), 6);
    assert_eq!(points[5], points[0]);
    assert!((points[1].y - 200.0 / 5.0).abs() < 1e-9);
}

/// A gate sends the bot on along the next way, and a body touches it when its middle reaches its point
/// on the way there.
#[test]
fn gates_send_bots_on() {
    let track = square(400.0, 800.0);
    let first = track.pads[0];
    let pace = track.paces[0];
    assert!((first.speed - Point::new(0.0, pace, 0.0)).length() < 1e-9);
    assert!((pace - 800.0 * length(&track.points) / 1600.0).abs() < 1e-6 && pace < 800.0);
    assert!(track.touches(0, Point::new(0.0, 0.0, -0.5)));
    assert!(!track.touches(0, Point::new(0.0, 0.0, 0.5)));
}

/// A bot goes round a square at the usual frame rates and stays on its track if it is slow enough to
/// turn at each corner in time. At 1600 cm/s, it turns up to 29 cm late at 60 frames a second, and
/// then misses the next gate.
#[test]
fn only_slow_bots_stay_on_sharp_tracks() {
    assert!(square(400.0, 800.0).holds(None));
    assert!(!square(400.0, 1600.0).holds(None));
}

/// Returns a track along points around a path for a body of a radius and a speed.
fn along(corners: Vec<Point>, radius: f64, speed: f64) -> Track {
    let points = even_points(&corners, spacing(radius, speed));
    let path = Path {
        points: corners,
        speed,
    };
    Track::new(points, radius, &path)
}

/// A path with narrow corners, whose legs come close to each other there, needs gates only at its corners, and the bot
/// goes round it with three late turns or more a second. Evenly spread gates are too close to each other there.
#[test]
fn narrow_corners_need_few_gates() {
    let mut corners = Vec::from_iter((0..8).map(|index: u32| {
        let height = if index.is_multiple_of(2) { 0.0 } else { 350.0 };
        Point::new(500.0, 60.0 * f64::from(index), height)
    }));
    corners.push(Point::new(500.0, 480.0, 500.0));
    corners.push(Point::new(500.0, -60.0, 500.0));
    let rounded = corners.iter().flat_map(|corner| {
        let side = Point::new(0.0, if corner.z < 500.0 { 6.0 } else { 0.0 }, 0.0);
        [*corner - side, *corner + side]
    });
    let path = Path {
        points: rounded.collect(),
        speed: 272.0,
    };
    let mut track = bent(&path, 8.0).expect("the gates have room");
    assert_eq!(track.pads.len(), corners.len());
    assert!(
        (STRAIGHT..BESIDE).contains(&track.beside),
        "{}",
        track.beside
    );
    assert!(track.tune(Some(45.0)));
    assert!(!along(corners, 8.0, 272.0).keeps_apart());
}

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
    };
    let mut tracks = [bent(&path, 8.0).expect("the path bends")];
    assert!(!tracks[0].blocked().is_empty());
    let walls = Obstacles::default();
    let deeper = layer(&mut tracks, Point::default(), &[], &walls, true);
    assert_eq!(deeper, Some(vec![reach(8.0) + ALLOWED]));
    let nearer = tracks[0].paces.iter().filter(|pace| **pace > 280.0);
    assert!(nearer.count() >= 5, "{:?}", tracks[0].paces);
    assert!(tracks[0].blocked().is_empty());
    assert!(tracks[0].tune(Some(45.0)));
}

/// A bot goes to and fro between two gates, although it has fewer of them than the check looks at.
#[test]
fn two_gates_send_bots_back() {
    let path = Path {
        points: vec![Point::default(), Point::new(0.0, 300.0, 0.0)],
        speed: 400.0,
    };
    let track = bent(&path, 20.0).expect("the gates have room");
    assert_eq!(track.pads.len(), 2);
    assert!(track.holds(None));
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

/// A bot on a ring drifts out at each late turn. Untuned gates lose it at 60 frames a second, and
/// tuned ones keep it on the track.
#[test]
fn tuned_gates_keep_bots_on_curves() {
    let corners = Vec::from_iter((0..24).map(|index| {
        let angle = (f64::from(index) * 15.0).to_radians();
        Point::new(0.0, 400.0 * angle.cos(), 400.0 * angle.sin())
    }));
    let mut track = along(corners, 55.0, 700.0);
    assert!(!track.holds(None));
    assert!(track.tune(None));
}
