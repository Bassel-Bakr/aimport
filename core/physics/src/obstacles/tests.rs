//! Tests for obstacles.

use super::*;
use geometry::mesh::Placement;
use geometry::solid::Surface;
use geometry::space::Rotation;

/// A ball touches a box at its sides as soon as it is close enough, and at a corner only if that is close enough.
#[test]
fn balls_touch_corners_late() {
    let solid = Solid {
        shape: Shape::Box,
        position: Point::default(),
        rotation: Rotation::default(),
        size: Point::new(20.0, 20.0, 20.0),
        surface: Surface::Wall,
    };
    let walls = Obstacles::new([&solid]);
    let touches = |x, y| walls.touch(Point::new(x, y, 0.0), 10.0);
    assert!(touches(19.0, 0.0) && touches(0.0, 0.0) && !touches(21.0, 0.0));
    assert!(touches(16.5, 16.5) && !touches(17.5, 17.5));
}

/// A body that is in a ball moves out of it by the shortest way, and not by the sum of the ways out of the slices into which the ball is cut here.
#[test]
fn balls_have_one_way_out() {
    let solid = Solid {
        shape: Shape::Ball,
        position: Point::default(),
        rotation: Rotation::default(),
        size: Point::new(30.0, 40.0, 40.0),
        surface: Surface::Wall,
    };
    let walls = Obstacles::new([&solid]).joined();
    for half in [75.0, 100.0] {
        let body = Capsule::upright(Point::new(-50.0, 0.0, 0.0), [75.0, half]);
        let step = walls.free_step(&body, (&[], &[]), false);
        let miss = step.expect("there is room") - Point::new(-40.0, 0.0, 0.0);
        assert!(miss.length() < 0.01, "{step:?} for {half}");
    }
}

/// A block pushes a ball away once, also if it consists of several pieces here and the ball touches some of them.
#[test]
fn blocks_push_once() {
    let map = map(Shape::Tube(0.5), Rotation::default());
    let mesh = Mesh {
        block: 0,
        at: Placement {
            position: Point::new(1000.0, 0.0, 0.0),
            rotation: Rotation::default(),
            scale: Point::new(1.0, 1.0, 1.0),
        },
        turn: [0.0, 0.0, 0.0, 1.0],
        cuboid: None,
        round: None,
    };
    let walls = Obstacles::of(&map).emptied(&map, Surface::stops_characters, [&[Some(mesh)], &[]]);
    let ways = walls.ways_out(&Capsule::upright(Point::new(1075.0, 0.0, 41.0), [12.0; 2]));
    assert_eq!(ways.len(), 1);
    assert!(
        (ways[0] - Point::new(0.0, 0.0, 11.0)).length() < 0.001,
        "{ways:?}"
    );
}

/// A tall body touches a floor right below its feet, whether that is full or only consists of triangles. If it stands in triangles that do not push it, the
/// place is its middle.
#[test]
fn feet_touch_the_floor() {
    let map = map(Shape::Box, Rotation::default());
    let [full, hollow] = [
        Obstacles::of(&map),
        Obstacles::of(&map).emptied(&map, Surface::stops_characters, [&[], &[]]),
    ];
    let body = |x, z| Capsule::upright(Point::new(x, 10.0, z), [20.0, 80.0]);
    for walls in [&full, &hollow] {
        let hit = walls.bodies.still[0]
            .hit(&body(1000.0, 200.0), Point::new(0.0, 0.0, -100.0))
            .expect("there is a floor");
        assert!(
            (hit.point - Point::new(1000.0, 10.0, 40.0)).length() < 0.001,
            "{hit:?}"
        );
        let hit = walls.bodies.still[0]
            .hit(&body(850.0, 0.0), Point::new(100.0, 0.0, 0.0))
            .expect("there is a wall");
        assert!(
            (hit.point.x - 900.0).abs() < 0.001 && (0.0..=40.0).contains(&hit.point.z),
            "{hit:?}"
        );
    }
    let stuck = body(1000.0, 30.0);
    let hit = hollow.bodies.still[0]
        .hit(&stuck, Point::new(0.0, 0.0, 10.0))
        .expect("it is in the floor");
    assert!(hit.is_inside && hit.point == stuck.middle, "{hit:?}");
}

/// Builds a map with one solid that is 200 long, 100 wide and 40 high.
fn map(shape: Shape, rotation: Rotation) -> Map {
    Map {
        solids: vec![Solid {
            shape,
            position: Point::new(1000.0, 0.0, 20.0),
            rotation,
            size: Point::new(200.0, 100.0, 40.0),
            surface: Surface::Wall,
        }],
        ..Map::default()
    }
}

/// Asserts that the solids of a map are at these heights above a point.
#[track_caller]
fn assert_column(map: &Map, [x, y]: [f64; 2], expected: &[[f64; 2]]) {
    let found = Obstacles::of(map).column(x, y);
    let is_near = |(found, expected): (&Range, &[f64; 2])| {
        (found.min - expected[0]).abs() < 0.5 && (found.max - expected[1]).abs() < 0.5
    };
    assert_eq!(found.len(), expected.len(), "{found:?} {expected:?}");
    assert!(
        found.iter().zip(expected).all(is_near),
        "{found:?} {expected:?}"
    );
}

/// A box is where its size and turn say.
#[test]
fn boxes_are_placed() {
    let straight = map(Shape::Box, Rotation::default());
    assert_column(&straight, [1090.0, 40.0], &[[0.0, 40.0]]);
    assert_column(&straight, [1040.0, 90.0], &[]);
    let turned = map(Shape::Box, Rotation::from_degrees(0.0, 0.0, 90.0));
    assert_column(&turned, [1090.0, 40.0], &[]);
    assert_column(&turned, [1040.0, 90.0], &[[0.0, 40.0]]);
}

/// Each round shape fills the right part of its box.
#[test]
fn round_shapes_are_filled() {
    let none = Rotation::default();
    let full = [[0.0, 40.0]];
    for (shape, points, expected) in [
        (Shape::Cylinder, [1000.0, 0.0], &full[..]),
        (Shape::Cylinder, [1090.0, 45.0], &[]),
        (Shape::Tube(0.5), [1000.0, 0.0], &[]),
        (Shape::Tube(0.5), [1075.0, 0.0], &full),
        (Shape::Tube(0.5), [1000.0, -37.0], &full),
        (Shape::Cone, [1000.0, 0.0], &full),
        (Shape::Cone, [1050.0, 0.0], &[[0.0, 20.0]]),
        (Shape::Ball, [1000.0, 0.0], &full),
        (Shape::Ball, [1090.0, 45.0], &[]),
        (Shape::Quarter, [910.0, -45.0], &full),
        (Shape::Quarter, [1090.0, 45.0], &[]),
        (Shape::Quarter, [1090.0, -45.0], &full),
        (Shape::Cove, [910.0, -45.0], &full),
        (Shape::Cove, [1000.0, 0.0], &[]),
        (Shape::Cove, [1090.0, 45.0], &[]),
        (Shape::Cove, [902.0, 30.0], &full),
    ] {
        assert_column(&map(shape, none), points, expected);
    }
}

/// A ramp is high at its back, and solids that stop only shots are no
/// obstacles.
#[test]
fn convex_shapes_have_slopes() {
    let outline = [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5)];
    let corners = outline
        .into_iter()
        .flat_map(|(x, z)| [-0.5, 0.5].map(|y| Point::new(x, y, z)));
    let mut ramp = map(Shape::Convex(corners.collect()), Rotation::default());
    assert_column(&ramp, [925.0, 10.0], &[[0.0, 35.0]]);
    assert_column(&ramp, [1075.0, 10.0], &[[0.0, 5.0]]);
    ramp.solids[0].surface = Surface::ShotClip;
    assert_column(&ramp, [925.0, 10.0], &[]);
}

/// A straight way ends at the nearest solid that the point is not in, and only points around
/// which something is are in it.
#[test]
fn ways_end_at_solids() {
    let mut two = map(Shape::Box, Rotation::from_degrees(0.0, 0.0, 90.0));
    let mut far = two.solids[0].clone();
    far.position.x = 2000.0;
    two.solids.push(far);
    let obstacles = Obstacles::of(&two);
    let way = |x, y, forward| {
        let found = obstacles.way(Point::new(x, y, 20.0), Point::new(forward, 0.0, 0.0));
        found.map(f64::round)
    };
    assert_eq!(way(0.0, 0.0, 1.0), Some(950.0));
    assert_eq!(way(0.0, 110.0, 1.0), None);
    assert_eq!(way(1000.0, 0.0, 1.0), Some(950.0));
    assert_eq!(way(1500.0, 0.0, -1.0), Some(450.0));
    assert_eq!(way(0.0, 0.0, -1.0), None);
    assert!(obstacles.contains(Point::new(2040.0, 90.0, 30.0)));
    assert!(!obstacles.contains(Point::new(2060.0, 90.0, 30.0)));
}

/// Something is behind some points if they are all on the outer side of one of its sides, which
/// may touch it.
#[test]
fn solids_are_behind_points() {
    let obstacles = Obstacles::of(&map(Shape::Box, Rotation::default()));
    let [before, above, beyond] =
        [[0.0, 20.0], [1000.0, 40.0], [2000.0, 20.0]].map(|[x, z]| Point::new(x, 0.0, z));
    assert!(obstacles.is_behind(&[before]));
    assert!(obstacles.is_behind(&[above, Point::new(0.0, 0.0, 41.0)]));
    assert!(!obstacles.is_behind(&[before, above]));
    assert!(!obstacles.is_behind(&[before, beyond]));
    assert!(!obstacles.is_behind(&[Point::new(1000.0, 0.0, 20.0)]));
}

/// Solids that touch count as one, and others are in their order.
#[test]
fn columns_are_merged() {
    let mut tower = map(Shape::Box, Rotation::default());
    for height in [200.0, 60.0] {
        let mut next = tower.solids[0].clone();
        next.position.z = height;
        tower.solids.push(next);
    }
    assert_column(&tower, [1000.0, 0.0], &[[0.0, 80.0], [180.0, 220.0]]);
}

/// Somebody exactly below the middle of a dome sees its top, whatever its turn is. It is as thick as its hole says.
#[test]
fn domes_are_closed_at_the_top() {
    for (roll, way) in [(0.0, 1.0), (180.0, -1.0)] {
        let dome = map(Shape::Dome(0.9), Rotation::from_degrees(roll, 0.0, 0.0));
        let solid = &dome.solids[0];
        let obstacles = Obstacles::of(&dome);
        let height = solid.size.z;
        let foot = solid.position - Point::new(0.0, 0.0, way * height / 2.0);
        let up = Point::new(0.0, 0.0, way);
        let far = obstacles.way(foot, up).expect("there is a top");
        assert!((far - 0.9 * height).abs() < 1e-6, "{far} of {height}");
        let ranges = obstacles.column(foot.x, foot.y);
        assert!((ranges[0].max - ranges[0].min - 0.1 * height).abs() < 1e-6);
    }
}

/// Only upright walls from the floor to the ceiling leave both flat everywhere. A block that ends between them or leans does not.
#[test]
fn rooms_with_steps_or_slopes_are_not_level() {
    let solid = |[x, z]: [f64; 2], [width, height]: [f64; 2], pitch: f64| Solid {
        shape: Shape::Box,
        position: Point::new(x, 0.0, z),
        rotation: Rotation::from_degrees(0.0, pitch, 0.0),
        size: Point::new(width, 1000.0, height),
        surface: Surface::Wall,
    };
    let slabs = [
        solid([0.0, -50.0], [1000.0, 100.0], 0.0),
        solid([0.0, 650.0], [1000.0, 100.0], 0.0),
    ];
    let wall = solid([500.0, 300.0], [20.0, 800.0], 0.0);
    let step = solid([300.0, 50.0], [100.0, 100.0], 0.0);
    let slope = solid([300.0, 300.0], [20.0, 900.0], 20.0);
    for (more, expected) in [(wall, true), (step, false), (slope, false)] {
        let map = Map {
            solids: slabs.iter().cloned().chain([more]).collect(),
            ..Map::default()
        };
        assert_eq!(Obstacles::of(&map).is_level([1.0, 599.0]), expected);
    }
}
