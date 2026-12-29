//! Which place of a triangle the library of shapes takes as the nearest one to the line in a capsule, where something meets that (0x1800a5550 in the
//! `PhysX3Common_x64.dll` of both games). If all of the line is equally near, only its own steps with 32 bits tell which one that is.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::pushes::{Small, moved, step, times};

/// Returns the dot product as the library adds it for the plane of a triangle.
fn over(one: Small, other: Small) -> f32 {
    (one[2] * other[2] + one[0] * other[0]) + one[1] * other[1]
}

/// Returns the dot product as it adds it for edges.
fn along(one: Small, other: Small) -> f32 {
    (one[1] * other[1] + one[0] * other[0]) + one[2] * other[2]
}

/// The plane of a triangle.
struct Plane {
    /// The first corner.
    first: Small,
    /// The steps from there to the second and to the third one.
    steps: [Small; 2],
    /// The direction out of it.
    out: Small,
    /// The square of the first step, the dot product of both, and the square of the second one.
    squares: [f32; 3],
    /// By which factor the area makes shares of it.
    share: f32,
}

impl Plane {
    /// Returns the one through three corners.
    fn new([first, second, third]: [Small; 3]) -> Self {
        let steps @ [one, two] = [step(first, second), step(first, third)];
        let squares = [over(one, one), over(two, one), over(two, two)];
        let area = squares[2] * squares[0] - squares[1] * squares[1];
        let out = [
            two[2] * one[1] - two[1] * one[2],
            two[0] * one[2] - two[2] * one[0],
            two[1] * one[0] - two[0] * one[1],
        ];
        let long = over(out, out).sqrt();
        Self {
            first,
            steps,
            out: out.map(|part| part / long),
            squares,
            share: if area > 0.0 { 1.0 / area } else { 0.0 },
        }
    }

    /// Tells whether a place in it is in the triangle.
    fn has(&self, place: Small) -> bool {
        let way = step(self.first, place);
        let [one, two] = self.steps.map(|own| over(way, own));
        let shares = [
            (one * self.squares[2] - two * self.squares[1]) * self.share,
            (two * self.squares[0] - one * self.squares[1]) * self.share,
        ];
        let most = 1.0 + f32::EPSILON;
        shares
            .iter()
            .all(|share| (-f32::EPSILON..=most).contains(share))
            && shares[1] + shares[0] < most
    }
}

/// Returns the nearest part of a way between its beginning and its end. A number that is none becomes the end, as in the game.
fn part_of_way(number: f32) -> f32 {
    if number < 1.0 { number.max(0.0) } else { 1.0 }
}

/// Returns the place of an edge that is the nearest to a line, and the square of how far it is from there. The edge and the line are given by their
/// beginnings and their ways (0x1800a3b70).
fn on_edge([from, way]: [Small; 2], [start, edge]: [Small; 2]) -> (f32, Small) {
    let apart = step(start, from);
    let [long, wide, slope] = [over(way, way), along(edge, edge), along(edge, way)];
    let [ahead, aside] = [along(apart, way), along(apart, edge)];
    let area = long * wide - slope * slope;
    let level = area <= f32::EPSILON;
    let part = if level {
        0.5
    } else {
        part_of_way((aside * slope - ahead * wide) / area)
    };
    let share = part_of_way((part * slope + aside) * (1.0 / wide));
    let part = part_of_way((share * slope - ahead) * (1.0 / long));
    let part = if long <= f32::EPSILON { 0.0 } else { part };
    let place = moved(times(edge, share), start);
    let [x, y, z] = step(place, moved(times(way, part), from));
    ((z * z + y * y) + x * x, place)
}

/// Returns the place of a triangle that is the nearest to a line between two places. If both ends of the line are in front of it, that is below the nearer one,
/// and below the second one if both are equally far.
pub(super) fn nearest_place([from, to]: [Small; 2], corners: [Small; 3]) -> Small {
    let plane = Plane::new(corners);
    let way = step(from, to);
    let [near, far] = [from, to].map(|end| over(step(plane.first, end), plane.out));
    if far * near < 0.0 {
        let part = (1.0 / over(plane.out, way)) * (0.0 - near);
        let place = moved(times(way, part), from);
        if plane.has(place) {
            return place;
        }
    }
    let [first, second, third] = corners;
    let edges = [
        [first, plane.steps[0]],
        [second, step(second, third)],
        [first, plane.steps[1]],
    ];
    let [one, two, three] = edges.map(|edge| on_edge([from, way], edge));
    let edge = match () {
        () if one.0 < two.0 && one.0 < three.0 => one,
        () if two.0 < three.0 => two,
        () => three,
    };
    let below = [(from, near), (to, far)]
        .map(|(end, level)| (level * level, step(times(plane.out, level), end)));
    let [is_before, is_after] = below.map(|(_, place)| plane.has(place));
    let [before, after] = below;
    match (is_before, is_after) {
        (true, true) if before.0 < after.0 => before.1,
        (true, true) => after.1,
        (true, false) if before.0 < edge.0 => before.1,
        (false, true) if after.0 < edge.0 => after.1,
        _ => edge.1,
    }
}
