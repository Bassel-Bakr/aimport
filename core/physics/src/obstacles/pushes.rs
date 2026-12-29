//! How the library of shapes pushes a capsule out of triangles, in its own steps and with its numbers of 32 bits (0x18007e620 in the
//! `PhysX3Common_x64.dll` of both games). What is left after rounding decides there whether a line goes through a triangle, so no other numbers
//! give the same ways (docs/porting-followup.md, "Way out of triangles").

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

#[cfg(test)]
mod tests;

use super::Capsule;
use crate::PHYSICS;
use geometry::mesh::Placement;
use geometry::space::{Point, Rotation};
use geometry::turns::Turn;
use std::array;

/// A place, a step or a direction.
pub(super) type Small = [f32; 3];

/// Returns the numbers of a point with 32 bits.
pub(super) fn small(point: Point) -> Small {
    point.axes().map(|part| part as f32)
}

/// Returns the point with some numbers.
pub(super) fn point(place: Small) -> Point {
    Point::from(place.map(f64::from))
}

/// Returns the step from one place to another.
pub(super) fn step(from: Small, to: Small) -> Small {
    array::from_fn(|axis| to[axis] - from[axis])
}

/// Returns a place after a step.
pub(super) fn moved(from: Small, step: Small) -> Small {
    array::from_fn(|axis| from[axis] + step[axis])
}

/// Returns a step that is longer by a factor.
pub(super) fn times(step: Small, factor: f32) -> Small {
    step.map(|part| part * factor)
}

/// Returns the dot product.
fn dot(one: Small, other: Small) -> f32 {
    one[0] * other[0] + one[1] * other[1] + one[2] * other[2]
}

/// Returns the cross product.
fn cross(one: Small, other: Small) -> Small {
    array::from_fn(|axis| {
        let [next, last] = [(axis + 1) % 3, (axis + 2) % 3];
        one[next] * other[last] - one[last] * other[next]
    })
}

/// Returns the direction of a step, which is nothing if that has no length.
fn unit(step: Small) -> Small {
    let square = dot(step, step);
    if square <= 0.0 {
        Small::default()
    } else {
        times(step, 1.0 / square.sqrt())
    }
}

/// Returns the greatest and the least of some levels.
fn ends(levels: impl IntoIterator<Item = f32>) -> [f32; 2] {
    let none = [f32::INFINITY, f32::NEG_INFINITY];
    levels.into_iter().fold(none, |[least, most], level| {
        [least.min(level), most.max(level)]
    })
}

/// Returns a turn as a part of the engine keeps it that gets it, which normalises it in its own way (0x142bb9d40 in Aimbeast, 0x142b99990 in KovaaKs). It
/// begins with a guess of the processor there, but ends with the same numbers.
pub fn kept(turn: Turn) -> Turn {
    let [x, y, z, w] = turn.map(|part| part * part);
    let square = (x + z) + (y + w);
    let better = |share: f32| (0.5 - share * share * (square * 0.5)) * share + share;
    let share = better(better((1.0 / f64::from(square).sqrt()) as f32));
    let is_turn = square >= PHYSICS.obstacles_pushes.turned;
    if is_turn {
        turn.map(|part| share * part)
    } else {
        Frame::default().turn
    }
}

/// Returns a turn after another one, with the numbers of the engine.
fn after([x, y, z, w]: Turn, [a, b, c, d]: Turn) -> Turn {
    [
        w * a + x * d + y * c - z * b,
        w * b - x * c + y * d + z * a,
        w * c + x * b - y * a + z * d,
        w * d - x * a - y * b - z * c,
    ]
}

/// Returns the turn with which the engine looks for room for a body that something puts somewhere: the new one, after the one that the body had before and the
/// opposite of that. Rounding leaves a little of these (0x142d431e0 in KovaaKs, 0x142d51200 in Aimbeast).
pub fn put(turn: Turn, before: Turn) -> Turn {
    let [x, y, z, w] = before;
    after(turn, after([-x, -y, -z, w], before))
}

/// Returns a turn as the library normalises it once more for each thing that it gets (0x180037020 and 0x18003f070 in the `PhysX3_x64.dll` of both games).
fn normalised(turn: Turn) -> Turn {
    let [x, y, z, w] = turn;
    let share = 1.0 / (x * x + y * y + z * z + w * w).sqrt();
    turn.map(|part| part * share)
}

/// Returns the turn from the axis forward to a direction (`PxShortestRotation` in `PxFoundation_x64.dll`).
fn turn_to(way: Small) -> Turn {
    let turn = if way[0] > -1.0 {
        [0.0, -way[2], way[1], way[0] + 1.0]
    } else {
        [0.0, -1.0, 0.0, 0.0]
    };
    normalised(turn)
}

/// Returns the turn of a capsule in the library for that of its body in the engine, where it stands upright (0x1422cb720 in Aimbeast, 0x14231e890 in
/// KovaaKs).
fn stood_up([x, y, z, w]: Turn) -> Turn {
    let [a, b, c, d] = PHYSICS.obstacles_pushes.upright;
    [
        (w * a + x * d + y * c) - z * b,
        (w * b + y * d + z * a) - x * c,
        (w * c + z * d + x * b) - y * a,
        ((w * d - x * a) - y * b) - z * c,
    ]
}

/// Returns the way from the middle of a capsule with a turn to the middle of its first round end.
fn reach([x, y, z, w]: Turn, half: f32) -> Small {
    let (x2, w2) = (x + x, w + w);
    [
        (x * x2 + w2 * w - 1.0) * half,
        (x2 * y + w2 * z) * half,
        (x2 * z - w2 * y) * half,
    ]
}

/// Returns the radius of a capsule, and half of the straight part between its round ends. The game only makes the radius larger if it looks for a way out
/// with something larger (0x142b172b0).
fn sizes(capsule: &Capsule) -> [f32; 2] {
    let [radius, half] = [capsule.radius, capsule.half].map(|size| (size - capsule.coat) as f32);
    [radius + capsule.coat as f32, half - radius]
}

/// Returns the middles of the round ends of a capsule, the lower one first.
fn ends_of(capsule: &Capsule) -> [Small; 2] {
    let [_, half] = sizes(capsule);
    let (middle, up) = (small(capsule.middle), small(capsule.axis));
    let turn = capsule.turn.map(numbers);
    let turn = turn.or_else(|| (up == [0.0, 0.0, 1.0]).then(|| Frame::default().turn));
    let reach = turn.map_or_else(|| times(up, -half), |turn| reach(stood_up(turn), half));
    [moved(middle, reach), step(reach, middle)]
}

/// Returns the same after a part of a way, for which the library goes along its direction. The turn of a capsule that stands upright is rounded, so one of
/// them is some millionths of a centimetre nearer to a wall than the other one.
pub(super) fn ends_after(capsule: &Capsule, way: Point, time: f64) -> [Small; 2] {
    let far = times(small(way.unit()), (way.length() * time) as f32);
    ends_of(capsule).map(|end| moved(far, end))
}

/// Where a mesh is.
#[derive(Debug, Clone, Copy)]
pub(super) struct Frame {
    /// The place of its origin.
    place: Small,
    /// How it is turned.
    turn: Turn,
    /// How many times as long it is along each of its axes.
    scale: Small,
}

impl Default for Frame {
    /// Returns the one of the map.
    fn default() -> Self {
        Self {
            place: Small::default(),
            turn: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
        }
    }
}

/// Returns a turn with the numbers of the library.
pub fn numbers(turn: Rotation) -> Turn {
    [turn.x, turn.y, turn.z, turn.w].map(|part| part as f32)
}

impl From<&Placement> for Frame {
    /// Takes over where a mesh is.
    fn from(at: &Placement) -> Self {
        Self {
            place: small(at.position),
            turn: normalised(numbers(at.rotation)),
            scale: small(at.scale),
        }
    }
}

impl Frame {
    /// Returns where a mesh is that a game has given this turn.
    pub fn kept(at: &Placement, turn: Turn) -> Self {
        Self::from(at).facing(turn)
    }

    /// Returns the same with such a turn.
    pub fn facing(self, turn: Turn) -> Self {
        Self {
            turn: normalised(kept(turn)),
            ..self
        }
    }

    /// Returns where the mesh sees something that is this far from its origin in the map.
    fn seen(&self, way: Small) -> Small {
        let [x, y, z, w] = self.turn;
        let (axis, way) = ([x, y, z], times(way, 2.0));
        let (share, along) = (w * w - 0.5, dot(way, axis));
        let side = cross(axis, way);
        array::from_fn(|index| (share * way[index] - side[index] * w) + along * axis[index])
    }

    /// Returns the three axes of the map in the mesh before something stretches that.
    fn own_axes(&self) -> [Small; 3] {
        let [x, y, z, w] = [-self.turn[0], -self.turn[1], -self.turn[2], self.turn[3]];
        let (x2, y2, z2) = (x + x, y + y, z + z);
        let axes = [
            [(1.0 - y2 * y) - z2 * z, z2 * w + x2 * y, x2 * z - y2 * w],
            [x2 * y - z2 * w, (1.0 - x * x2) - z2 * z, y2 * z + x2 * w],
            [y2 * w + x2 * z, y2 * z - x2 * w, (1.0 - x * x2) - y2 * y],
        ];
        let shares = self.scale.map(|scale| 1.0 / scale);
        axes.map(|parts| array::from_fn(|axis| parts[axis] * shares[axis]))
    }

    /// Returns the same as [`rise`](Self::rise) for a line that meets the triangle, as the library works it out (0x180107e10).
    pub fn rise_for_line(&self, triangle: &Triangle) -> f32 {
        let [first, second, third] = triangle.corners;
        let out = cross(step(first, second), step(first, third));
        let out = if self.scale == [1.0; 3] {
            self.led(out)
        } else {
            self.own_axes()
                .map(|axis| axis[1] * out[1] + axis[0] * out[0] + axis[2] * out[2])
        };
        unit(out)[2]
    }

    /// Returns where a line begins in the mesh before something stretches that, and its direction there, and how much longer it is there.
    fn own_line(&self, from: Small, way: Small) -> ((Small, Small), f32) {
        if self.scale == [1.0; 3] {
            return ((self.seen(step(self.place, from)), self.seen(way)), 1.0);
        }
        let origin = self.seen(self.place.map(|part| -part));
        let shares = self.scale.map(|scale| 1.0 / scale);
        let axes = self.own_axes();
        let turned = |place: Small, axis: usize| {
            let [a, b, c] = array::from_fn(|index| axes[index][axis] * place[index]);
            a + b + c
        };
        let start = array::from_fn(|axis| turned(from, axis) + shares[axis] * origin[axis]);
        let own: Small = array::from_fn(|axis| turned(way, axis));
        let long = dot(own, own).sqrt();
        (
            (
                start,
                if 0.0 < long {
                    times(own, 1.0 / long)
                } else {
                    own
                },
            ),
            long,
        )
    }

    /// Returns where a place of the mesh is in the map (0x1800ffa40 and 0x180107e10).
    fn shown(&self, place: Small) -> Small {
        moved(
            self.led(array::from_fn(|index| place[index] * self.scale[index])),
            self.place,
        )
    }

    /// Returns a step of the mesh in the map.
    fn led(&self, way: Small) -> Small {
        let [x, y, z, w] = self.turn;
        let (axis, way) = ([x, y, z], times(way, 2.0));
        let (share, along) = (w * w - 0.5, dot(axis, way));
        let side = cross(axis, way);
        array::from_fn(|index| side[index] * w + share * way[index] + axis[index] * along)
    }

    /// Returns how far the direction out of a triangle leads up in the map, as the engine works it out for something round that meets it (0x142b5e400 and
    /// 0x142b6cbc0 in Aimbeast, 0x142b1a870 and 0x142b291e0 in KovaaKs). The rounding decides who can stand on something level if he walks up no slope at all.
    pub fn rise(&self, triangle: &Triangle) -> f32 {
        let [first, second, third] = triangle.corners;
        let out = unit(cross(step(first, second), step(first, third)));
        let is_even = self.scale[1..].iter().all(|scale| *scale == self.scale[0]);
        let out = if is_even {
            out
        } else {
            unit(array::from_fn(|axis| out[axis] / self.scale[axis]))
        };
        self.led(out)[2]
    }

    /// Returns the line in a capsule as the mesh sees it, for a way out (0x180024fc0 and 0x18007e620). The library makes a capsule of the line again
    /// there, and then a line of that.
    fn line(&self, capsule: &Capsule) -> [Small; 2] {
        let [from, to] = ends_of(capsule);
        let way = step(from, to);
        let length = dot(way, way).sqrt();
        let is_point = length < PHYSICS.obstacles_pushes.level;
        let turn = if is_point {
            Self::default().turn
        } else {
            turn_to(times(way, 1.0 / length))
        };
        let middle = times(moved(from, to), 0.5);
        let (reach, away) = (reach(turn, length * 0.5), step(middle, self.place));
        [
            self.seen(step(away, reach)),
            self.seen(step(away, reach.map(|part| -part))),
        ]
    }

    /// Returns a direction of the mesh in the map (0x18007f190).
    fn turned(&self, [a, b, c]: Small) -> Small {
        let [x, y, z, w] = self.turn;
        let (x2, y2, z2) = (x + x, y + y, z + z);
        let axes = [
            [(1.0 - y2 * y) - z2 * z, z2 * w + x2 * y, x2 * z - y2 * w],
            [x2 * y - z2 * w, (1.0 - x * x2) - z2 * z, y2 * z + x2 * w],
            [y2 * w + x2 * z, y2 * z - x2 * w, (1.0 - x * x2) - y2 * y],
        ];
        array::from_fn(|axis| a * axes[0][axis] + b * axes[1][axis] + c * axes[2][axis])
    }
}

/// A line from a place, or an edge.
#[derive(Clone, Copy)]
struct Line {
    /// Where it begins.
    from: Small,
    /// The step to its end.
    way: Small,
}

impl Line {
    /// Returns its middle, its direction, half of its length, and 1 divided by the whole length, which is 0 if it has none.
    fn halved(&self) -> (Small, Small, f32, f32) {
        let (length, middle) = (
            dot(self.way, self.way).sqrt(),
            moved(times(self.way, 0.5), self.from),
        );
        if length == 0.0 {
            return (middle, self.way, length, 0.0);
        }
        let share = 1.0 / length;
        (middle, times(self.way, share), length * 0.5, share)
    }

    /// Returns the square of the distance to another line, and at which part of each both are the nearest (0x1800a36c0).
    fn to(&self, other: &Self) -> (f32, [f32; 2]) {
        let [(one, ahead, half, share), (two, along, reach, part)] =
            [self, other].map(Self::halved);
        let (square, [near, far]) = apart((one, ahead, half), (two, along, reach));
        (square, [(half + near) * share, (reach + far) * part])
    }
}

/// Returns the least square of the distance between two lines that are given by their middle, direction and half length, and how far from these
/// middles that is (0x1800a2ec0).
fn apart(
    (one, ahead, half): (Small, Small, f32),
    (two, along, reach): (Small, Small, f32),
) -> (f32, [f32; 2]) {
    let between = step(two, one);
    let slope = -dot(along, ahead);
    let [level, other] = [dot(ahead, between), -dot(along, between)];
    let area = (1.0 - slope * slope).abs();
    let (square, places) = if area < PHYSICS.obstacles_pushes.level {
        side_by_side([half, reach], slope, [level, other])
    } else {
        askew([half, reach], slope, [level, other], area)
    };
    let square = square + dot(between, between);
    (if square <= 0.0 { 0.0 } else { square }, places)
}

/// Returns the same without the square of the distance of both middles, for two lines with nearly the same direction.
fn side_by_side([half, reach]: [f32; 2], slope: f32, [level, other]: [f32; 2]) -> (f32, [f32; 2]) {
    let most = half + reach;
    let sign = if 0.0 < slope { -1.0 } else { 1.0 };
    let level = (level - sign * other) * 0.5;
    let far = if -most <= -level {
        if most <= -level { most } else { -level }
    } else {
        -most
    };
    let place = -((far * sign * reach) / most);
    ((level + level + far) * far, [sign * place + far, place])
}

/// Returns where a place on a line counts that reaches this far to both sides, and what it adds to the square.
fn held(reach: f32, place: f32) -> (f32, f32) {
    let end = if reach < place {
        reach
    } else if place < -reach {
        -reach
    } else {
        return (place, -(place * place));
    };
    (end, (end - (place + place)) * end)
}

/// Returns the same as `side_by_side` for all others.
fn askew(
    [half, reach]: [f32; 2],
    slope: f32,
    [level, other]: [f32; 2],
    area: f32,
) -> (f32, [f32; 2]) {
    let [near, far] = [other * slope - level, level * slope - other];
    let [most, limit] = [area * half, area * reach];
    let end = |place: f32, limit: f32, reach: f32| {
        if place < -limit {
            Some(-reach)
        } else {
            (limit < place).then_some(reach)
        }
    };
    let ends = [end(near, most, half), end(far, limit, reach)];
    if let Some(last) = ends[1] {
        let place = -(last * slope + level);
        let is_beyond =
            ends[0].is_some_and(|end| if end < 0.0 { place < end } else { end < place });
        if !is_beyond {
            let (first, rest) = held(half, place);
            return (rest + (other + other + last) * last, [first, last]);
        }
    }
    if let Some(first) = ends[0] {
        let (last, rest) = held(reach, -(first * slope + other));
        return (rest + (level + level + first) * first, [first, last]);
    }
    let share = 1.0 / area;
    let [first, last] = [near * share, far * share];
    let square = (first * slope + last + (other + other)) * last
        + (last * slope + first + (level + level)) * first;
    (square, [first, last])
}

/// Where a line is the nearest to a triangle.
#[derive(Clone, Copy)]
struct Nearest {
    /// The square of the distance there.
    square: f32,
    /// At which part of the line.
    part: f32,
    /// How much the second and the third corner count for the place on the triangle.
    shares: [f32; 2],
}

impl Nearest {
    /// Returns another one if that is nearer.
    fn or(self, other: Self) -> Self {
        if other.square < self.square {
            other
        } else {
            self
        }
    }
}

/// A place on a triangle.
#[derive(Clone, Copy)]
struct Spot {
    /// How much the second and the third corner count for it.
    shares: [f32; 2],
    /// Where it is.
    place: Small,
    /// The numbers of the corners at both ends of the edge that it is on, or twice that of the corner that it is. There are none if it is inside.
    edge: Option<[usize; 2]>,
}

/// Returns the place of a triangle that is the nearest to another place (0x1800a12d0 and 0x180092750).
fn nearest_place(at: Small, [first, second, third]: [Small; 3]) -> Spot {
    let on = |shares, place, edge| Spot {
        shares,
        place,
        edge: Some(edge),
    };
    let [one, two] = [second, third].map(|corner| step(first, corner));
    let along = |corner: Small| {
        let way = step(corner, at);
        [dot(way, one), dot(way, two)]
    };
    let own = along(first);
    if !(0.0 < own[0] || 0.0 < own[1]) {
        return on([0.0, 0.0], first, [0, 0]);
    }
    let next = along(second);
    if !(next[0] < 0.0 || next[0] < next[1]) {
        return on([1.0, 0.0], second, [1, 1]);
    }
    let beside_one = next[1] * own[0] - next[0] * own[1];
    if !(0.0 < beside_one || own[0] < 0.0 || 0.0 < next[0]) {
        let share = own[0] / (own[0] - next[0]);
        return on([share, 0.0], moved(times(one, share), first), [0, 1]);
    }
    let last = along(third);
    if !(last[1] < 0.0 || last[1] < last[0]) {
        return on([0.0, 1.0], third, [2, 2]);
    }
    let beside_two = last[0] * own[1] - last[1] * own[0];
    if !(0.0 < beside_two || own[1] < 0.0 || 0.0 < last[1]) {
        let share = own[1] / (own[1] - last[1]);
        return on([0.0, share], moved(times(two, share), first), [0, 2]);
    }
    let across = last[1] * next[0] - last[0] * next[1];
    let [begin, end] = [next[1] - next[0], last[0] - last[1]];
    if across <= 0.0 && 0.0 <= begin && 0.0 <= end {
        let share = begin / (end + begin);
        return on(
            [1.0 - share, share],
            moved(times(step(second, third), share), second),
            [1, 2],
        );
    }
    let share = 1.0 / (across + beside_two + beside_one);
    let shares = [share * beside_two, share * beside_one];
    let place = moved(times(two, shares[1]), moved(times(one, shares[0]), first));
    Spot {
        shares,
        place,
        edge: None,
    }
}

/// A triangle of a mesh, before something stretches, turns and moves that.
#[derive(Debug, Clone, Copy)]
pub(super) struct Triangle {
    /// Its corners.
    corners: [Small; 3],
    /// Which of its edges stick out, beginning with the one after its first corner.
    is_sharp: [bool; 3],
}

impl Triangle {
    /// Builds one of the corners in its mesh.
    pub fn new(corners: [Point; 3], is_sharp: [bool; 3]) -> Self {
        Self {
            corners: corners.map(small),
            is_sharp,
        }
    }

    /// Returns how far away along an axis its corners are at most from the origin of the mesh.
    pub fn reach(&self) -> f32 {
        self.corners
            .iter()
            .flatten()
            .fold(0.0, |most, part| most.max(part.abs()))
    }

    /// Builds one of the first corners of a side.
    pub fn of(corners: &[Point], is_sharp: &[bool]) -> Self {
        let last = corners.len() - 1;
        Self::new(
            array::from_fn(|index| corners[index.min(last)]),
            array::from_fn(|index| is_sharp[index.min(last)]),
        )
    }

    /// Returns it after something has stretched its mesh. If that mirrors it, two of its corners change places, but the library does not think of its
    /// edges then (0x180080c60).
    fn stretched(&self, scale: Small) -> Self {
        let [one, two, three] = self
            .corners
            .map(|corner| array::from_fn(|axis| corner[axis] * scale[axis]));
        let is_mirrored = scale[0] * scale[1] * scale[2] < 0.0;
        Self {
            corners: if is_mirrored {
                [one, three, two]
            } else {
                [one, two, three]
            },
            ..*self
        }
    }

    /// Returns how it is in its mesh if a scale mirrors that and two of its corners have already changed places for it, and its edges too.
    pub fn back(&self, scale: Point) -> Self {
        if scale.axes().iter().product::<f64>() >= 0.0 {
            return *self;
        }
        let ([one, two, three], [first, middle, last]) = (self.corners, self.is_sharp);
        Self {
            corners: [one, three, two],
            is_sharp: [last, middle, first],
        }
    }

    /// Tells whether a line from a place gets to the box around it within a length. The library keeps such boxes in the tree of a mesh, a little larger than
    /// what is in them, and asks for these first (0x18010e760).
    fn is_near_line(&self, (from, way): (Small, Small), far: f32) -> bool {
        let numbers = &PHYSICS.obstacles_pushes;
        let slabs = array::from_fn::<_, 3, _>(|axis| {
            let share = 1.0 / way[axis].abs().max(numbers.thin).copysign(way[axis]);
            let [low, high] = ends(self.corners.map(|corner| corner[axis]));
            let start = 0.0 - from[axis] * share;
            ends([low - numbers.around, high + numbers.around].map(|end| end * share + start))
        });
        let begin = slabs
            .iter()
            .fold(f32::NEG_INFINITY, |begin, slab| begin.max(slab[0]));
        let end = slabs
            .iter()
            .fold(f32::INFINITY, |end, slab| end.min(slab[1]));
        numbers.thin <= end && begin <= far && begin <= end
    }

    /// Returns after which part of a way with a length a line from a place meets it, and where, if it comes from in front of it, or from any side of one
    /// that stops things from both. The mesh is not stretched yet there. It counts a little beyond its edges, as a part of its size (0x180109820).
    fn met(
        &self,
        (from, way): (Small, Small),
        far: f32,
        (border, is_closed): (f32, bool),
    ) -> Option<(f32, Small)> {
        if !self.is_near_line((from, way), far) {
            return None;
        }
        let [first, second, third] = self.corners;
        let [one, two] = [second, third].map(|corner| step(first, corner));
        let side = cross(way, two);
        let area = dot(side, one);
        if (if is_closed { area.abs() } else { area }) < PHYSICS.obstacles_pushes.slope {
            return None;
        }
        let share = 1.0 / area;
        let away = step(first, from);
        let other = cross(away, one);
        let [u, v] = [dot(away, side), dot(way, other)];
        let (parts, [least, most]) = if is_closed {
            ([u * share, v * share], [-border, border + 1.0])
        } else {
            ([u, v], [-(area * border), area * border + area])
        };
        let is_on = least <= parts[0]
            && parts[0] <= most
            && least <= parts[1]
            && parts[1] + parts[0] <= most;
        let length = dot(other, two) * share;
        if !is_on || length < -border || far < length {
            return None;
        }
        let [u, v] = [share * u, share * v];
        let rest = 1.0 - u - v;
        Some((
            length,
            array::from_fn(|axis| first[axis] * rest + second[axis] * u + third[axis] * v),
        ))
    }

    /// Returns its edges.
    fn edges(&self) -> [[Small; 2]; 3] {
        array::from_fn(|index| [self.corners[index], self.corners[(index + 1) % 3]])
    }

    /// Returns where the end of a line is the nearest to it: the first one for 0, the other one for 1.
    fn nearest_to_end(&self, line: &Line, part: f32) -> Nearest {
        let end = if part == 0.0 {
            line.from
        } else {
            moved(line.from, line.way)
        };
        let [first, second, third] = self.corners;
        let sums = [second, third].map(|corner| moved(first, step(first, corner)));
        let spot = nearest_place(end, [first, sums[0], sums[1]]);
        let way = step(end, spot.place);
        Nearest {
            square: dot(way, way),
            part,
            shares: spot.shares,
        }
    }

    /// Returns where a line is the nearest to it (0x1800a3ee0).
    fn nearest(&self, line: &Line) -> Nearest {
        let long = dot(line.way, line.way);
        if long < PHYSICS.obstacles_pushes.point {
            return self.nearest_to_end(line, 0.0);
        }
        let [first, second, third] = self.corners;
        let [one, two] = [second, third].map(|corner| step(first, corner));
        let normal = cross(one, two);
        let slope = dot(normal, line.way);
        let to = |from: Small, way: Small, shares: fn(f32) -> [f32; 2]| {
            let (square, [part, share]) = line.to(&Line { from, way });
            Nearest {
                square,
                part,
                shares: shares(share),
            }
        };
        let on_one = || to(first, one, |share| [share, 0.0]);
        let on_two = || to(first, two, |share| [0.0, share]);
        let on_last = || {
            to(moved(first, one), step(one, two), |share| {
                [1.0 - share, share]
            })
        };
        if slope * slope < dot(normal, normal) * (long * PHYSICS.obstacles_pushes.level) {
            let edges = on_one().or(on_two()).or(on_last());
            return edges
                .or(self.nearest_to_end(line, 0.0))
                .or(self.nearest_to_end(line, 1.0));
        }
        let place = Crossing::new(line, long, first, [one, two]);
        let (part, shares) = (place.part, place.shares);
        let [u, v] = shares;
        let is_in = 0.0 <= u && 0.0 <= v;
        let on_edges = if 1.0 < v + u {
            Some(if is_in {
                on_last()
            } else if 0.0 <= u {
                on_one().or(on_last())
            } else {
                on_two().or(on_last())
            })
        } else if is_in {
            None
        } else if 0.0 <= u {
            Some(on_one())
        } else if 0.0 <= v {
            Some(on_two())
        } else {
            Some(on_two().or(on_one()))
        };
        if (0.0..=1.0).contains(&part) {
            return on_edges.unwrap_or_else(|| Nearest {
                square: place.square(),
                part,
                shares,
            });
        }
        let end = self.nearest_to_end(line, if part < 0.0 { 0.0 } else { 1.0 });
        on_edges.map_or(end, |edges| edges.or(end))
    }

    /// Returns the direction in which a capsule gets out of it the soonest that goes through the line between the middles of its round ends: out
    /// of the triangle, or across one of its edges that stick out. There is none if it does not touch the triangle (0x18007f460).
    fn across(&self, line: [Small; 2], radius: f32) -> Option<Small> {
        let [first, second, third] = self.corners;
        let normal = unit(cross(step(second, first), step(third, first)));
        let mut best = (normal, self.depth(normal, line, radius)?);
        let axis = unit(step(line[0], line[1]));
        for ([from, to], _) in self
            .edges()
            .into_iter()
            .zip(self.is_sharp)
            .filter(|(_, is_sharp)| *is_sharp)
        {
            let out = cross(axis, step(to, from));
            if out
                .iter()
                .all(|part| part.abs() <= PHYSICS.obstacles_pushes.level)
            {
                continue;
            }
            let out = unit(out);
            let depth = self.depth(out, line, radius)?;
            if depth < best.1 {
                best = (out, depth);
            }
        }
        let middle = array::from_fn(|axis| {
            (line[0][axis] + line[1][axis]) * 0.5
                - (first[axis] + second[axis] + third[axis]) * (1.0 / 3.0)
        });
        Some(if dot(middle, best.0) < 0.0 {
            best.0.map(|part| -part)
        } else {
            best.0
        })
    }

    /// Returns how far a capsule is in it along a direction, if it touches it at all that way (0x180080640).
    fn depth(&self, out: Small, line: [Small; 2], radius: f32) -> Option<f32> {
        let [least, most] = ends(line.map(|end| dot(out, end)));
        let [low, high] = ends(self.corners.map(|corner| dot(out, corner)));
        let is_apart = most + radius < low || high < least - radius;
        (!is_apart).then(|| ((most + radius) - low).min(high - (least - radius)))
    }

    /// Tells whether the way out of it at its place with some shares is that of the triangle: at each place but those on edges that stick out
    /// (0x180094110).
    fn is_flat_at(&self, [u, v]: [f32; 2]) -> bool {
        let [one, last, two] = self.is_sharp;
        if u == 0.0 {
            if v == 0.0 {
                !(one || two)
            } else if v == 1.0 {
                !(last || two)
            } else {
                !two
            }
        } else if u == 1.0 {
            v == 0.0 && !(one || last)
        } else if v == 0.0 {
            !one
        } else {
            u + v < PHYSICS.obstacles_pushes.beyond || !last
        }
    }

    /// Tells whether a capsule touches it (0x1800c1d40). It does if its first corner is near enough, or if there is room between both neither
    /// straight out of it nor along the shortest ways from the line in the capsule to its edges.
    fn is_touched(&self, line: [Small; 2], radius: f32) -> bool {
        let way = step(line[0], line[1]);
        let long = dot(way, way);
        let [first, second, third] = self.corners;
        let to_first = step(line[0], first);
        let along = dot(to_first, way);
        let on_way = if 0.0 < along {
            times(way, if along < long { along / long } else { 1.0 })
        } else {
            Small::default()
        };
        let rest = step(on_way, to_first);
        if dot(rest, rest) <= radius * radius {
            return true;
        }
        let normal = cross(step(second, first), step(third, first));
        let holds = |out: Small| {
            let [least, most] = ends(line.map(|end| dot(out, end)));
            let [low, high] = ends(self.corners.map(|corner| dot(out, corner)));
            let reach = dot(out, out).sqrt() * radius;
            reach + most >= low && high >= least - reach
        };
        let share = if long == 0.0 { 0.0 } else { 1.0 / long };
        holds(normal)
            && self
                .edges()
                .into_iter()
                .all(|edge| holds(shortest(edge, line[0], way, [long, share])))
    }

    /// Returns how far the places where the line in a capsule crosses its edges in a direction are behind these (0x18007f9c0 and 0x18007fd80). The line
    /// is a little longer there.
    fn beside(&self, [from, to]: [Small; 2], out: Small) -> impl Iterator<Item = f32> + use<> {
        let way = step(from, to);
        let length = dot(way, way).sqrt();
        let more = times(
            way,
            if 0.0 < length {
                PHYSICS.obstacles_pushes.longer / length
            } else {
                0.0
            },
        );
        let line = [step(more, from), moved(to, more)];
        self.edges()
            .into_iter()
            .filter_map(move |edge| meeting(edge, out, line))
    }

    /// Returns how far the ends of a line are in front of it in a direction, less than 0 behind it, for those that are above or below it that way. A
    /// small part of its height beyond each of its edges still belongs to it (0x180080150).
    fn before(&self, line: [Small; 2], out: Small) -> impl Iterator<Item = f32> + use<> {
        let numbers = &PHYSICS.obstacles_pushes;
        let [first, second, third] = self.corners;
        let [one, two] = [second, third].map(|corner| step(first, corner));
        let back = out.map(|part| -part);
        let side = cross(back, two);
        let area = dot(side, one);
        let [least, most] = [-(area * numbers.border), area * numbers.border + area];
        line.into_iter().filter_map(move |end| {
            let way = step(first, end);
            let other = cross(way, one);
            let [u, v] = [dot(way, side), dot(other, back)];
            let is_on =
                numbers.slope <= area && least <= u && u <= most && least <= v && v + u <= most;
            is_on.then(|| dot(other, two) * (1.0 / area))
        })
    }

    /// Returns the ways that push a capsule away from it at each place where it touches it, each as a direction and less than its length. Only a
    /// triangle in front of which the middle of the capsule is does so, also if it stops things from both sides (0x180080e80).
    fn pushes(&self, line: [Small; 2], radius: f32) -> impl Iterator<Item = (Small, f32)> + use<> {
        let triangle = *self;
        self.way(line, radius)
            .into_iter()
            .flat_map(move |(out, is_through)| {
                let aim = if is_through {
                    out.map(|part| -part)
                } else {
                    out
                };
                let beside = triangle.beside(line, aim);
                let beside = beside
                    .map(move |far| if is_through { -far } else { far })
                    .filter(move |far| is_through || *far < radius);
                let before = triangle.before(line, out).filter(move |far| *far < radius);
                beside.chain(before).map(move |far| (out, far - radius))
            })
    }

    /// Returns where it is the nearest to the middle of a ball, if it reaches it and that is not behind it (0x1800936c0). If something mirrors its mesh, two of its
    /// corners have changed places, but the library still takes their numbers from before (0x180093460).
    fn rolled(&self, middle: Small, radius: f32, is_mirrored: bool) -> Option<Rolled> {
        let [first, second, third] = self.corners;
        let spot = nearest_place(middle, self.corners);
        let way = step(middle, spot.place);
        let square = dot(way, way);
        let normal = cross(step(first, second), step(first, third));
        let is_met = square < radius * radius && dot(normal, first) <= dot(normal, middle);
        is_met.then(|| {
            let is_in = square <= PHYSICS.obstacles_pushes.inside;
            let long = if is_in { 0.0 } else { square.sqrt() };
            Rolled {
                square,
                push: (
                    if is_in {
                        unit(normal).map(|part| -part)
                    } else {
                        times(way, 1.0 / long)
                    },
                    long - radius,
                ),
                edge: spot.edge.map(|edge| {
                    edge.map(|corner| {
                        self.corners[if is_mirrored {
                            (3 - corner) % 3
                        } else {
                            corner
                        }]
                    })
                }),
                corners: self.corners,
            }
        })
    }

    /// Returns the direction of these pushes, and whether the line in the capsule goes through it.
    fn way(&self, ends: [Small; 2], radius: f32) -> Option<(Small, bool)> {
        let line = Line {
            from: ends[0],
            way: step(ends[0], ends[1]),
        };
        let near = self.nearest(&line);
        let [first, second, third] = self.corners;
        let normal = cross(step(first, second), step(first, third));
        let middle = times(moved(ends[0], ends[1]), 0.5);
        if near.square >= radius * radius || dot(normal, first) > dot(normal, middle) {
            return None;
        }
        if near.square <= PHYSICS.obstacles_pushes.through {
            return Some((self.across(ends, radius)?, true));
        }
        if self.is_flat_at(near.shares) {
            return Some((unit(normal), false));
        }
        let [u, v] = near.shares;
        let rest = 1.0 - u - v;
        let way: Small = array::from_fn(|axis| {
            (line.way[axis] * near.part + line.from[axis])
                - (u * second[axis] + rest * first[axis] + v * third[axis])
        });
        let length = dot(way, way).sqrt();
        (length != 0.0).then(|| (times(way, 1.0 / length), false))
    }
}

/// Where a line crosses the plane of a triangle.
struct Crossing {
    /// The step from the beginning of the line to the first corner.
    away: Small,
    /// The products of the ways of the line and both edges with each other: of the line, the line and each edge, and the edges.
    products: [f32; 6],
    /// The products of each of these ways with the step to the first corner.
    levels: [f32; 3],
    /// At which part of the line.
    part: f32,
    /// How much the second and the third corner count there.
    shares: [f32; 2],
}

impl Crossing {
    /// Finds it for a line with the square of its length, and for the first corner of a triangle and the steps from there to the others.
    fn new(line: &Line, long: f32, first: Small, [one, two]: [Small; 2]) -> Self {
        let away = step(line.from, first);
        let [a, b] = [-dot(one, line.way), -dot(two, line.way)];
        let [c, d, e] = [dot(one, one), dot(two, one), dot(two, two)];
        let levels = [-dot(away, line.way), dot(away, one), dot(away, two)];
        let parts = [e * c - d * d, d * b - e * a, d * a - c * b];
        let whole = parts[1] * a + parts[0] * long + parts[2] * b;
        let [f, g, h] = [e * long - b * b, b * a - d * long, c * long - a * a];
        let share = if whole == 0.0 { 0.0 } else { 1.0 / whole };
        let [x, y, z] = [
            -(share * levels[1]),
            -(share * levels[0]),
            -(share * levels[2]),
        ];
        Self {
            away,
            products: [long, a, b, c, d, e],
            levels,
            part: x * parts[1] + y * parts[0] + z * parts[2],
            shares: [x * f + y * parts[1] + z * g, x * g + y * parts[2] + z * h],
        }
    }

    /// Returns the square of the distance between the line and the triangle there, which only rounding keeps from being nothing.
    fn square(&self) -> f32 {
        let ([long, a, b, c, d, e], [first, second, third]) = (self.products, self.levels);
        let (part, [u, v], [x, y, z]) = (self.part, self.shares, self.away);
        let square = (u * a + part * long + v * b + (first + first)) * part
            + (u * c + part * a + v * d + (second + second)) * u
            + (u * d + part * b + v * e + (third + third)) * v
            + (y * y + x * x + z * z);
        if square <= 0.0 { 0.0 } else { square }
    }
}

/// Returns the shortest way from an edge to a line with a beginning and a way, for the square of its length and 1 divided by that. A part that is no number
/// counts as 0.
fn shortest([one, other]: [Small; 2], from: Small, way: Small, [long, share]: [f32; 2]) -> Small {
    let (edge, away) = (step(one, other), step(one, from));
    let [square, slope] = [dot(edge, edge), dot(edge, way)];
    let [on_edge, on_line] = [dot(away, edge), dot(away, way)];
    let held = |part: f32| if part > 0.0 { part.min(1.0) } else { 0.0 };
    let whole = square * long - slope * slope;
    let place = held(if whole == 0.0 {
        0.0
    } else {
        (on_edge * long - on_line * slope) / whole
    });
    let part = (place * slope - on_line) * share;
    let (part, place) = if part < 0.0 {
        (0.0, held(on_edge / square))
    } else if 1.0 < part {
        (1.0, held((on_edge + slope) / square))
    } else {
        (part, place)
    };
    array::from_fn(|axis| (part * way[axis] + away[axis]) - edge[axis] * place)
}

/// Tells whether a capsule touches one of some triangles (0x180101670).
pub(super) fn is_touching<'a>(
    frame: &Frame,
    capsule: &Capsule,
    mut triangles: impl Iterator<Item = &'a Triangle>,
) -> bool {
    let line = ends_of(capsule).map(|end| frame.seen(step(frame.place, end)));
    let [radius, _] = sizes(capsule);
    triangles.any(|triangle| triangle.stretched(frame.scale).is_touched(line, radius))
}

/// Returns how far a line goes in a direction until it meets one of some triangles, and where that is, if it does before a distance (0x180100db0). The first one
/// counts of several that are equally near.
pub(super) fn first_met<'a>(
    frame: &Frame,
    [from, way]: [Small; 2],
    far: f32,
    how: (f32, bool),
    triangles: impl Iterator<Item = &'a Triangle>,
) -> Option<(f32, Small)> {
    let (line, long) = frame.own_line(from, way);
    let far = if frame.scale == [1.0; 3] {
        far
    } else {
        long * far + PHYSICS.obstacles_pushes.border
    };
    let mets = triangles.filter_map(|triangle| triangle.met(line, far, how));
    let (length, place) = mets.reduce(|best, next| if next.0 < best.0 { next } else { best })?;
    Some((length * (1.0 / long), frame.shown(place)))
}

/// For how many triangles that a ball touches there is room, which is as many as the library has.
const ROOM: usize = 64;

/// Where a triangle is the nearest to the middle of a ball that reaches it.
#[derive(Clone, Copy, Default)]
struct Rolled {
    /// The square of the distance there.
    square: f32,
    /// The direction from the ball to it, and less than the length of the way away from it.
    push: (Small, f32),
    /// The corners of the edge on which the place is, or twice the corner that it is. There are none if it is inside of the triangle.
    edge: Option<[Small; 2]>,
    /// The corners of the triangle.
    corners: [Small; 3],
}

impl Rolled {
    /// Tells whether an edge or a corner also belongs to its triangle.
    fn has(&self, ends: [Small; 2]) -> bool {
        ends.iter().all(|end| self.corners.contains(end))
    }
}

/// Returns how far an edge is from a line in a direction, if it is there on its way (0x1800c2900).
fn meeting([one, other]: [Small; 2], out: Small, [from, to]: [Small; 2]) -> Option<f32> {
    let edge = step(one, other);
    let side = cross(edge, out);
    let level = -dot(one, side);
    let [begin, end] = [from, to].map(|place| dot(place, side) + level);
    let way = step(from, to);
    let slope = dot(way, side);
    if !(end * begin <= 0.0 && slope != 0.0) {
        return None;
    }
    let place = step(times(way, begin / slope), from);
    let [x, y, z] = side.map(f32::abs);
    let [near, last] = if y > x && y > z {
        [2, 0]
    } else if x < z {
        [0, 1]
    } else {
        [1, 2]
    };
    let above = (place[last] - one[last]) * edge[near] - (place[near] - one[near]) * edge[last];
    let far = above / (edge[near] * out[last] - edge[last] * out[near]);
    let foot = step(times(out, far), place);
    let is_met =
        0.0 <= far && dot(step(foot, one), step(foot, other)) < PHYSICS.obstacles_pushes.border;
    is_met.then_some(far)
}

/// Returns the way that the first pushes of some triangles give a capsule together, at most this many, if they do not cancel out, with its direction
/// (0x180024fc0).
pub(super) fn squeezed<'a>(
    frame: &Frame,
    capsule: &Capsule,
    triangles: impl Iterator<Item = &'a Triangle>,
    most: usize,
) -> Option<[Point; 2]> {
    let (line, [radius, _]) = (frame.line(capsule), sizes(capsule));
    let pushes =
        triangles.flat_map(|triangle| triangle.stretched(frame.scale).pushes(line, radius));
    joined(
        pushes
            .take(most)
            .map(|(out, far)| times(frame.turned(out), far)),
    )
}

/// Some triangles that a ball touches.
struct Touched {
    /// All of them, and then nothing.
    all: [Rolled; ROOM],
    /// How many there are.
    count: usize,
}

impl Touched {
    /// Collects those that the ball touches inside of them, or all others.
    fn collect(near: impl Iterator<Item = Rolled>, is_inside: bool) -> Self {
        let mut touched = Self {
            all: [Rolled::default(); ROOM],
            count: 0,
        };
        let near = near
            .filter(|own| own.edge.is_none() == is_inside)
            .take(ROOM);
        near.for_each(|own| {
            touched.all[touched.count] = own;
            touched.count += 1;
        });
        touched
    }

    /// Returns them.
    fn list(&self) -> &[Rolled] {
        &self.all[..self.count]
    }
}

/// Sorts some triangles by their distance as the library does, so that those that are equally far come in the same order (0x180092360 and 0x180092180).
fn sort(list: &mut [Rolled]) {
    let count = list.len();
    if count <= PHYSICS.obstacles_pushes.few {
        for start in 0..count {
            let least = (start + 1..count).fold(start, |least, next| {
                if list[next].square < list[least].square {
                    next
                } else {
                    least
                }
            });
            list.swap(start, least);
        }
        return;
    }
    let (middle, last) = ((count - 1) / 2, count - 1);
    for [one, other] in [[0, middle], [0, last], [middle, last]] {
        if list[other].square < list[one].square {
            list.swap(one, other);
        }
    }
    list.swap(middle, last - 1);
    let pivot = list[last - 1].square;
    let (mut from, mut to) = (0, last - 1);
    loop {
        from += 1;
        while list[from].square < pivot {
            from += 1;
        }
        to -= 1;
        while pivot < list[to].square {
            to -= 1;
        }
        if to <= from {
            break;
        }
        list.swap(from, to);
    }
    list.swap(from, last - 1);
    let (before, after) = list.split_at_mut(from);
    sort(before);
    sort(&mut after[1..]);
}

/// Returns the same for a ball. Those that it touches inside of them count first, and then the others, the nearest one first. One of these does not count if
/// the edge or corner that is the nearest also belongs to one that came before (0x1800275b0 and 0x180092cb0).
pub(super) fn rolled<'a>(
    frame: &Frame,
    ball: &Capsule,
    triangles: impl Iterator<Item = &'a Triangle> + Clone,
    most: usize,
) -> Option<[Point; 2]> {
    let (middle, radius) = (
        frame.seen(step(frame.place, small(ball.middle))),
        ball.radius as f32,
    );
    let [x, y, z] = frame.scale;
    let is_mirrored = x * y * z < 0.0;
    let near = triangles.filter_map(|triangle| {
        triangle
            .stretched(frame.scale)
            .rolled(middle, radius, is_mirrored)
    });
    let inside = Touched::collect(near.clone(), true);
    let mut beside = Touched::collect(near, false);
    sort(&mut beside.all[..beside.count]);
    let counts = |(index, own): &(usize, &Rolled)| {
        let mut before = inside
            .list()
            .iter()
            .chain(&beside.list()[..*index])
            .take(ROOM);
        !own.edge
            .is_some_and(|ends| before.any(|other| other.has(ends)))
    };
    let others = beside
        .list()
        .iter()
        .enumerate()
        .filter(counts)
        .map(|(_, own)| own);
    let pushes = inside.list().iter().chain(others).map(|own| own.push);
    joined(
        pushes
            .take(most)
            .map(|(into, far)| times(frame.led(into).map(|part| -part), far)),
    )
}

/// Tells whether a ball touches one of some triangles (0x180101570).
pub(super) fn is_rolling<'a>(
    frame: &Frame,
    ball: &Capsule,
    mut triangles: impl Iterator<Item = &'a Triangle>,
) -> bool {
    let (middle, radius) = (
        frame.seen(step(frame.place, small(ball.middle))),
        ball.radius as f32,
    );
    triangles.any(|triangle| {
        let way = step(
            middle,
            nearest_place(middle, triangle.stretched(frame.scale).corners).place,
        );
        dot(way, way) <= radius * radius
    })
}

/// Returns the one way that some pushes give together, if they do not cancel out, with its direction. In each direction of the room, the longest push to
/// each of both sides counts, and the middle between these if there are two (0x180027b90).
fn joined(pushes: impl Iterator<Item = Small>) -> Option<[Point; 2]> {
    let none = [Small::default(); 2];
    let [least, most] = pushes.fold(none, |[least, most], push| {
        [
            array::from_fn(|axis| least[axis].min(push[axis])),
            array::from_fn(|axis| most[axis].max(push[axis])),
        ]
    });
    let into = array::from_fn(|axis| {
        let [low, high] = [least[axis], most[axis]];
        let [one, other] = [
            if high == 0.0 { low } else { high },
            if low == 0.0 { high } else { low },
        ];
        (one + other) * 0.5
    });
    let square = dot(into, into);
    if square < PHYSICS.obstacles_pushes.nothing {
        return None;
    }
    let out = times(into, 1.0 / square.sqrt()).map(|part| -part);
    Some([point(times(out, square.sqrt())), point(out)])
}
