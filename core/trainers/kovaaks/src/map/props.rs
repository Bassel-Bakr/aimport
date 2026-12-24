//! The shapes of the props, built from a few simple parts. Their corners are
//! measured in the game's own files in centimetres, which a prop with the scale 1 has
//! (docs/porting-followup.md, C-060).

#[cfg(test)]
mod tests;

use geometry::mesh::Axis;
use geometry::mesh::Part;
use geometry::solid::Shape;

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
pub(crate) fn parts(name: &str) -> Option<Vec<Part>> {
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
pub(crate) fn stopping_parts(name: &str) -> Option<Vec<Part>> {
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

