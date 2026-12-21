//! The shapes of the props that stop something, built from a few simple parts. Their corners are
//! measured in the game's own files in centimetres, which a prop with the scale 1 has
//! (docs/porting-followup.md, C-060).

use crate::model::map::Shape;
use crate::model::mesh::{Axis, Part};

/// Props that are nearly boxes or that are small, with the lowest and the highest corner of each.
const BOXES: [(&str, [f64; 3], [f64; 3]); 19] = [
    ("Window", [-200.0, -4.2, 0.0], [200.0, 3.6, 300.0]),
    ("PixelWoodenStrut", [-16.0, -16.0, 0.0], [16.0, 16.0, 256.0]),
    ("AnimeWoodenPlank", [-25.6, -25.6, 0.0], [25.6, 25.6, 512.0]),
    (
        "CookieFloorSquaredTiles",
        [-258.3, -1.8, -7.1],
        [2.3, 257.9, 4.3],
    ),
    (
        "CookieFloorRectangularTiles",
        [-258.3, -1.8, -7.1],
        [2.3, 257.9, 4.5],
    ),
    (
        "CookieFloorGingerbread",
        [-258.3, -1.8, -7.1],
        [2.3, 257.9, 4.3],
    ),
    ("CookiePathCross", [-258.3, -1.8, -6.3], [2.3, 257.9, 6.4]),
    ("CookieWallA", [-257.8, -5.6, -2.3], [1.9, 4.9, 142.4]),
    ("CookieDoorFrameA", [-257.8, -7.5, -4.5], [1.9, 8.2, 142.4]),
    ("CookieWindowBOpen", [-257.8, -7.8, -2.3], [1.9, 7.8, 142.4]),
    ("CookieRoofingA", [-8.2, -1.8, -12.5], [8.1, 257.9, 213.5]),
    ("CookieChair", [-19.9, -18.4, 0.0], [19.9, 31.9, 60.1]),
    ("CookieTable", [-56.7, -56.7, 0.0], [56.7, 56.7, 49.0]),
    ("CookieFireplace", [-60.8, -29.1, 0.0], [60.8, 33.8, 55.1]),
    ("CandyCaneA", [-93.6, -15.9, -3.1], [17.4, 15.9, 233.5]),
    ("CandyCaneB", [-93.6, -15.9, -3.1], [17.4, 15.9, 233.5]),
    ("CookieTriangleA", [-253.8, -5.9, -2.3], [-3.6, 5.2, 165.6]),
    ("CookieTriangleB", [-253.9, -14.5, -2.3], [-3.9, 4.9, 164.9]),
    ("TimmyArrow", [-68.3, -11.4, -50.6], [96.3, 11.4, 55.5]),
];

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
        _ => {
            let (_, low, high) = BOXES.iter().find(|(known, ..)| *known == name)?;
            some(Shape::Box, &[(*low, *high)])
        }
    })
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
    use crate::model::map::{Map, Surface};
    use crate::model::mesh::Placement;
    use crate::model::space::{Point, Rotation};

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
        let column = map.obstacles().column(x, y);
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
        assert_eq!(parts("SomethingElse"), None);
    }
}
