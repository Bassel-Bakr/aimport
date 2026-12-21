//! The shapes of the props, built from a few simple parts. Their corners are
//! measured in the game's own files in centimetres, which a prop with the scale 1 has
//! (docs/porting-followup.md, C-060).

use crate::model::map::Shape;
use crate::model::mesh::{Axis, Part};

/// Props that are nearly boxes or that are small, with the lowest and the highest corner of each.
const BOXES: [(&str, [f64; 3], [f64; 3]); 51] = [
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
    ("BambooStrut", [-11.9, -11.9, 0.0], [11.9, 11.9, 512.4]),
    ("RopeKnot", [-16.3, -15.4, -15.9], [16.0, 15.6, 15.8]),
    ("OutlawsWoodStrut", [-10.9, -10.7, 0.0], [11.8, 11.2, 512.0]),
    ("Banner", [-4.8, -60.6, -395.2], [4.8, 60.6, 4.8]),
    ("BannerB", [-4.8, -60.6, -395.2], [4.8, 60.6, 4.8]),
    ("Crate", [-100.6, -100.7, 0.0], [100.7, 100.6, 200.0]),
    ("OutlawsRailingsA", [0.0, -7.5, 0.0], [128.0, 7.5, 70.4]),
    ("MetalRoofing", [-200.0, -402.3, -11.4], [200.0, 402.3, 7.4]),
    ("TimmyCrate", [-100.0, -100.0, 1.3], [100.0, 100.0, 201.3]),
    ("Fence", [0.0, -18.4, -0.4], [400.0, 7.2, 200.4]),
    ("Signage", [-62.2, -20.7, -0.3], [62.2, 20.7, 99.7]),
    ("Ledge", [-3.3, -150.0, -39.8], [40.0, 150.0, 3.2]),
    ("Container", [-750.0, -300.0, 0.0], [750.0, 300.0, 600.0]),
    (
        "TimmyContainer",
        [-271.1, -99.9, -1.4],
        [271.1, 99.9, 198.6],
    ),
    (
        "OutlawsSolarPanels",
        [-64.0, -88.9, -8.9],
        [64.0, 88.9, 8.9],
    ),
    ("Doorway", [-160.0, -41.3, 0.0], [160.0, 12.7, 400.0]),
    ("OutlawsWallTrim", [0.0, -17.3, 0.0], [256.0, 12.8, 128.0]),
    ("TimmyBanner", [-4.8, -60.6, -395.2], [4.8, 60.6, 4.8]),
    (
        "OutlawsLongWindow",
        [-15.9, -204.4, -100.0],
        [24.2, 204.4, 100.0],
    ),
    ("IronCrate", [-100.0, -100.0, 0.0], [100.0, 100.0, 200.0]),
    (
        "IronCrateLarge",
        [-100.0, -100.0, 0.0],
        [100.0, 100.0, 400.8],
    ),
    ("IronBanner", [-4.8, -60.6, -395.2], [4.8, 60.6, 4.8]),
    (
        "OutlawsWoodenDoorB",
        [0.5, -16.0, 0.0],
        [128.5, 14.1, 221.3],
    ),
    ("OutlawsPost", [-8.6, -8.6, 0.0], [8.6, 8.6, 76.0]),
    ("OutlawsBanner", [-4.8, -60.6, -395.2], [4.8, 60.6, 4.8]),
    ("SandBagA", [-53.1, -74.9, -23.0], [50.9, 74.1, 20.1]),
    ("SandBagB", [-53.1, -74.9, -23.0], [51.3, 74.1, 20.1]),
    ("SandBagC", [-53.1, -75.0, -23.0], [50.9, 74.0, 20.1]),
    ("TimmyPortrait", [-25.0, -2.6, -0.6], [25.0, 33.8, 49.3]),
    ("JumpPad", [-100.0, -100.0, 0.3], [100.0, 100.0, 79.3]),
    ("Teleporter", [-199.9, -31.3, -0.3], [253.2, 25.6, 399.7]),
    ("Arch", [-200.0, -50.0, 0.0], [200.0, 50.0, 200.0]),
];

/// The lowest and the highest corner of a box.
type Ends = ([f64; 3], [f64; 3]);

/// Props that are no boxes, with a box around the corners of each slice of their mesh.
const SLICES: [(&str, &[Ends]); 14] = [
    (
        "Tree",
        &[
            ([-44.3, -37.3, 0.1], [45.5, 52.3, 59.3]),
            ([-80.0, -79.3, 59.3], [85.7, 83.2, 118.5]),
            ([-75.3, -69.6, 118.5], [87.1, 65.8, 177.7]),
            ([-40.4, -38.0, 177.7], [38.5, 38.0, 236.9]),
        ],
    ),
    (
        "TimmyButton",
        &[
            ([-63.5, -27.6, -2.4], [65.6, 27.6, 58.9]),
            ([-53.3, -18.1, 58.9], [60.3, 18.1, 120.2]),
            ([-53.3, -18.1, 120.2], [60.3, 18.1, 181.6]),
        ],
    ),
    (
        "TimmyConsole",
        &[
            ([-229.6, -27.7, 1.0], [221.7, 110.8, 126.0]),
            ([-182.0, -46.6, 126.0], [197.4, 109.8, 251.0]),
            ([-206.9, -33.4, 251.0], [185.2, 66.3, 376.0]),
            ([-229.6, -27.7, 376.0], [221.7, 66.3, 501.0]),
        ],
    ),
    (
        "McCoy",
        &[
            ([-30.0, -34.3, -2.5], [30.0, 29.9, 7.3]),
            ([-13.1, -16.5, 7.3], [13.1, 11.1, 17.2]),
        ],
    ),
    (
        "StopSign",
        &[
            ([-4.7, -4.7, -1.1], [4.7, 4.7, 223.9]),
            ([-45.3, -7.8, 223.9], [45.3, 7.8, 298.9]),
        ],
    ),
    (
        "OutlawsShip",
        &[
            ([-465.5, -526.2, 0.0], [138.6, 526.2, 272.2]),
            ([-461.3, -541.6, 272.2], [127.4, 541.6, 544.4]),
            ([-158.8, -272.6, 544.4], [138.6, 272.6, 816.6]),
            ([-158.8, -226.2, 816.6], [138.6, 226.2, 1088.8]),
            ([-149.2, -226.2, 1088.8], [138.6, 226.2, 1361.0]),
            ([-63.1, -201.8, 1361.0], [138.6, 201.8, 1633.2]),
        ],
    ),
    (
        "OutlawsLogo",
        &[
            ([-49.0, -49.0, 0.0], [49.0, 49.0, 46.2]),
            ([-30.7, -30.8, 46.2], [30.7, 6.1, 92.4]),
            ([-59.2, -12.6, 92.4], [59.2, 14.9, 138.5]),
        ],
    ),
    (
        "RockB",
        &[
            ([-336.7, -252.4, -261.6], [208.8, 77.4, -143.8]),
            ([-358.2, -297.7, -143.8], [255.0, 151.0, -26.0]),
            ([-398.2, -411.0, -26.0], [345.1, 215.6, 91.8]),
            ([-400.0, -403.3, 91.8], [340.0, 210.3, 209.6]),
        ],
    ),
    (
        "RockD",
        &[
            ([-184.2, -251.2, -303.3], [147.2, 123.2, 56.6]),
            ([-183.2, -236.6, 56.6], [157.6, 137.6, 416.4]),
            ([-174.9, -266.5, 416.4], [159.7, 148.2, 776.2]),
            ([-132.7, -280.9, 776.2], [156.6, -9.1, 1136.0]),
        ],
    ),
    (
        "RockG",
        &[
            ([-199.0, -173.2, -64.2], [164.0, 199.8, -9.7]),
            ([-200.4, -182.1, -9.7], [185.0, 210.1, 44.8]),
            ([-186.0, -158.6, 44.8], [174.6, 144.2, 99.4]),
        ],
    ),
    (
        "LandscapeB",
        &[
            ([-128.0, -128.0, 0.0], [128.0, 128.0, 35.9]),
            ([-92.9, -26.3, 35.9], [18.0, 89.1, 71.8]),
            ([-93.0, -12.5, 71.8], [-9.7, 86.7, 107.7]),
            ([-83.5, 25.3, 107.7], [-19.1, 85.6, 143.6]),
        ],
    ),
    (
        "StraightBagBarrier",
        &[
            ([-138.6, -465.6, -20.1], [59.4, 417.5, 42.1]),
            ([-132.3, -451.2, 42.1], [59.3, 395.6, 104.3]),
            ([-140.7, -434.8, 104.3], [50.4, 374.6, 166.6]),
        ],
    ),
    (
        "CurvedBagBarrier",
        &[
            ([-198.7, -264.8, -6.1], [24.2, -161.1, 158.9]),
            ([-199.4, -161.1, -4.5], [49.5, -57.3, 158.6]),
            ([-114.4, -57.3, -1.5], [78.1, 46.4, 156.7]),
            ([-185.0, 46.4, -3.5], [50.6, 150.2, 153.7]),
            ([-187.2, 150.2, -6.7], [-7.5, 253.9, 144.7]),
        ],
    ),
    (
        "OutlawsOpenPathway",
        &[
            ([-131.5, -256.0, 0.0], [131.5, 256.0, 17.0]),
            ([-131.5, -256.0, 17.0], [-111.0, 256.0, 175.9]),
            ([111.0, -256.0, 17.0], [131.5, 256.0, 175.9]),
        ],
    ),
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
            let slices = SLICES.iter().find(|(known, _)| *known == name);
            if let Some((_, slices)) = slices {
                return Some(some(Shape::Box, slices));
            }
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
        assert_eq!(heights("Tree", 0.0, 0.0), [[0.0, 237.0]]);
        assert_eq!(heights("Tree", 70.0, 0.0), [[59.0, 178.0]]);
        assert_eq!(heights("OutlawsOpenPathway", 0.0, 0.0), [[0.0, 17.0]]);
        assert_eq!(parts("SomethingElse"), None);
    }
}
