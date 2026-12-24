//! The shapes of the props, built from a few simple parts. Their corners are
//! measured in the game's own files in centimetres, which a prop with the scale 1 has
//! (docs/porting-followup.md, C-060).

use crate::model::mesh::{Axis, Part};
use crate::model::solid::Shape;

/// The boxes of most props, with one prop in each line: its name and the lowest and the highest corner
/// of each box. What another prop stops has a line of its own, with `stops` behind the name.
const BOXES: &str = include_str!("props.txt");

/// The parts of a snowman, which are balls: its body from below, its head and its hat.
const SNOWMAN: [([f64; 3], [f64; 3]); 4] = [
    ([-29.0, -28.0, -0.4], [29.0, 28.0, 50.0]),
    ([-24.0, -24.0, 32.0], [24.0, 24.0, 64.0]),
    ([-16.0, -16.0, 52.0], [16.0, 16.0, 82.0]),
    ([-24.8, -11.2, 57.5], [26.4, 44.1, 109.9]),
];

/// The parts of a door frame, which are boxes: its two posts and what is over the door.
const DOOR_FRAME: [([f64; 3], [f64; 3]); 3] = [
    ([-160.7, -29.4, 0.0], [-111.3, 30.2, 399.4]),
    ([111.3, -29.4, 0.0], [160.7, 30.2, 399.4]),
    ([-111.3, -29.4, 350.1], [111.3, 30.2, 407.6]),
];

/// The top of a tiled roof from its ridge down to the right side: how far to the right and how high.
const ROOF: [[f64; 2]; 4] = [[0.0, 200.0], [33.6, 153.0], [144.0, 71.0], [332.8, 0.0]];

/// Thickness of a tiled roof.
const TILES: f64 = 18.0;

/// Returns the outline of a pillar with eight sides from half of its width and half of the length of
/// its sides.
fn eight_sides(half: f64, side: f64) -> [[f64; 2]; 8] {
    [
        [half, -side],
        [half, side],
        [side, half],
        [-side, half],
        [-half, side],
        [-half, -side],
        [-side, -half],
        [side, -half],
    ]
}

/// Returns the parts of a prop in centimetres, or nothing if its shape is not known.
pub(super) fn parts(name: &str) -> Option<Vec<Part>> {
    let some = |shape: Shape, ends: &[([f64; 3], [f64; 3])]| {
        let parts = ends
            .iter()
            .map(|(low, high)| Part::new(shape.clone(), *low, *high));
        parts.collect()
    };
    Some(match name {
        "FrostingSnowman" => some(Shape::Ball, &SNOWMAN),
        "HellSingleDoorFrame" => some(Shape::Box, &DOOR_FRAME),
        "AnimeTilesStraight" => roof(),
        "Barrel" => vec![Part::round(Shape::Cylinder, 62.2, 0.0, 150.0)],
        "FrostingTreeA" | "FrostingTreeB" => vec![Part::round(Shape::Cone, 115.0, 0.0, 341.0)],
        "Column" => vec![
            Part::new(Shape::Box, [-57.4, -57.4, 0.0], [57.4, 57.4, 114.9]),
            Part::extruded(Axis::Z, [114.9, 280.0], &eight_sides(43.1, 19.0)),
            Part::extruded(Axis::Z, [280.0, 315.9], &eight_sides(64.0, 29.0)),
        ],
        _ => boxes(name)?,
    })
}

/// Returns the parts of a prop that stop something, if they are not the ones that it shows.
pub(super) fn stopping_parts(name: &str) -> Option<Vec<Part>> {
    boxes(&format!("{name} stops"))
}

/// Finds the boxes of a prop.
fn boxes(name: &str) -> Option<Vec<Part>> {
    let mut lines = BOXES.lines();
    let line = lines.find_map(|line| line.strip_prefix(name)?.strip_prefix(": "))?;
    line.split(", ").map(read_box).collect()
}

/// Reads the lowest and the highest corner of a box.
fn read_box(text: &str) -> Option<Part> {
    let ends = text.split(' ').map(|number| number.parse().ok());
    let ends: [f64; 6] = ends.collect::<Option<Vec<_>>>()?.try_into().ok()?;
    let [x, y, z, right, back, top] = ends;
    Some(Part::new(Shape::Box, [x, y, z], [right, back, top]))
}

/// Builds a tiled roof with a ridge in the middle, from flat pieces.
fn roof() -> Vec<Part> {
    let sides = [1.0, -1.0].into_iter();
    let pieces = sides.flat_map(|side| {
        ROOF.windows(2).map(move |ends| {
            let [[from, high], [to, low]] = [ends[0], ends[1]];
            let outline = [
                [side * from, high],
                [side * to, low],
                [side * to, low - TILES],
                [side * from, high - TILES],
            ];
            Part::extruded(Axis::X, [-512.0, 0.0], &outline)
        })
    });
    pieces.collect()
}

/// Tests for the props.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::map::Map;
    use crate::model::mesh::Placement;
    use crate::model::solid::Surface;
    use crate::model::space::{Point, Rotation};
    use crate::obstacles::Obstacles;

    /// Returns the heights between which a prop is at a place, in centimetres.
    fn heights(name: &str, x: f64, y: f64) -> Vec<[f64; 2]> {
        let prop = Placement {
            position: Point::default(),
            rotation: Rotation::default(),
            scale: Point::new(1.0, 1.0, 1.0),
        };
        let parts = parts(name).expect("the prop is known");
        let map = Map {
            solids: parts
                .iter()
                .map(|part| part.place(&prop, Surface::Wall))
                .collect(),
            ..Map::default()
        };
        let column = Obstacles::of(&map).column(x, y);
        column
            .iter()
            .map(|it| [it.min, it.max].map(f64::round))
            .collect()
    }

    /// Props are where their meshes are, with a free door in a frame and a ridge on a roof.
    #[test]
    fn props_have_the_right_shape() {
        assert_eq!(heights("Window", 100.0, 0.0), [[0.0, 300.0]]);
        assert_eq!(heights("CookiePathCross", -100.0, 100.0), [[-6.0, 6.0]]);
        assert_eq!(heights("CookiePathCross", 100.0, 100.0).len(), 0);
        assert_eq!(heights("HellSingleDoorFrame", 0.0, 0.0), [[350.0, 408.0]]);
        assert_eq!(heights("HellSingleDoorFrame", 130.0, 0.0), [[0.0, 399.0]]);
        assert_eq!(heights("AnimeTilesStraight", -10.0, 332.0)[0][0], -18.0);
        assert_eq!(heights("AnimeTilesStraight", -10.0, -1.0)[0][1], 199.0);
        assert_eq!(heights("AnimeTilesStraight", 10.0, 0.0).len(), 0);
        assert_eq!(heights("Barrel", 0.0, 60.0), [[0.0, 150.0]]);
        assert_eq!(heights("Tree", 0.0, 0.0), [[0.0, 215.0]]);
        assert_eq!(heights("CookieDoorFrameA", -128.0, 0.0), [[101.0, 142.0]]);
        assert_eq!(heights("CookieDoorFrameA", -50.0, 0.0), [[-5.0, 142.0]]);
        assert_eq!(parts("SomethingElse"), None);
    }

    /// Each line of the table is a prop with boxes that have a size.
    #[test]
    fn all_props_have_boxes() {
        assert_eq!(BOXES.lines().count(), 201);
        for line in BOXES.lines() {
            let (name, _) = line.split_once(": ").expect("a line has a name");
            let boxes = boxes(name).unwrap_or_else(|| panic!("{name} has boxes"));
            let prop = Placement {
                position: Point::default(),
                rotation: Rotation::default(),
                scale: Point::new(1.0, 1.0, 1.0),
            };
            for part in boxes {
                let size = part.place(&prop, Surface::Wall).size;
                assert!(size.axes().into_iter().all(|side| side > 0.0), "{name}");
            }
        }
    }

    /// Only the trunk of a tall tree stops something.
    #[test]
    fn leaves_stop_nothing() {
        assert_eq!(stopping_parts("TallTree").map(|parts| parts.len()), Some(2));
        assert_eq!(stopping_parts("Window"), None);
    }
}
