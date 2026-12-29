//! Points, turns, convex bodies and rays. Nothing here is from the converter, so that a mistake
//! in its geometry cannot hide itself.

use geometry::maths::Maths;
use std::f64::consts::PI;

/// A place or a step in centimetres: forward, to the right and up.
pub type Vector = [f64; 3];

/// Smallest distance that is not only there because numbers are rounded.
const TINY: f64 = 1e-6;

/// Smallest scale. Something with the scale 0 is still seen as a plane.
const THIN: f64 = 0.01;

/// Share of the size of a body by which a corner may miss a side.
const MISS: f64 = 1e-7;

/// Smallest sine of the angle between two edges that decide the direction of a side.
const NARROW: f64 = 1e-6;

/// Largest sine of the angle between a ray and a side along which it goes.
const ALONG: f64 = 1e-12;

/// Returns one vector plus another one.
pub fn add(one: Vector, other: Vector) -> Vector {
    [0, 1, 2].map(|axis| one[axis] + other[axis])
}

/// Returns one vector minus another one.
pub fn sub(one: Vector, other: Vector) -> Vector {
    [0, 1, 2].map(|axis| one[axis] - other[axis])
}

/// Returns a vector that is longer by a factor.
pub fn times(one: Vector, factor: f64) -> Vector {
    one.map(|part| part * factor)
}

/// Returns the length of one vector along another one, times the length of that.
pub fn dot(one: Vector, other: Vector) -> f64 {
    one.iter().zip(other).map(|(one, other)| one * other).sum()
}

/// Returns a vector at right angles to two others.
fn cross(one: Vector, other: Vector) -> Vector {
    let part = |a: usize, b: usize| one[a] * other[b] - one[b] * other[a];
    [part(1, 2), part(2, 0), part(0, 1)]
}

/// Returns the length of a vector.
pub fn length(one: Vector) -> f64 {
    dot(one, one).sqrt()
}

/// How something is turned, as the directions of its own axes.
#[derive(Debug, Clone, Copy)]
pub struct Turn([Vector; 3]);

impl Turn {
    /// No turn.
    pub const NONE: Self = Self([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);

    /// Reads a rotator of the engine in degrees.
    pub fn rotator([roll, pitch, yaw]: [f64; 3]) -> Self {
        let [(sr, cr), (sp, cp), (sy, cy)] =
            [roll, pitch, yaw].map(|angle| angle.to_radians().sine_cosine());
        Self([
            [cp * cy, cp * sy, sp],
            [sr * sp * cy - cr * sy, sr * sp * sy + cr * cy, -sr * cp],
            [-(cr * sp * cy + sr * sy), cy * sr - cr * sp * sy, cr * cp],
        ])
    }

    /// Reads a quaternion of the engine.
    pub fn quaternion(parts: [f64; 4]) -> Self {
        let size = parts.iter().map(|part| part * part).sum::<f64>().sqrt();
        let [x, y, z, w] = parts.map(|part| part / size.max(TINY));
        Self([
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y + z * w),
                2.0 * (x * z - y * w),
            ],
            [
                2.0 * (x * y - z * w),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z + x * w),
            ],
            [
                2.0 * (x * z + y * w),
                2.0 * (y * z - x * w),
                1.0 - 2.0 * (x * x + y * y),
            ],
        ])
    }

    /// Turns a vector.
    pub fn apply(&self, one: Vector) -> Vector {
        let parts = one.iter().zip(self.0);
        parts.fold([0.0; 3], |sum, (part, axis)| add(sum, times(axis, *part)))
    }

    /// Returns a turned vector in its own axes again.
    pub fn undo(&self, one: Vector) -> Vector {
        self.0.map(|axis| dot(axis, one))
    }

    /// Returns the angle in degrees of the front, seen from above.
    pub fn yaw(&self) -> f64 {
        let [front, ..] = self.0;
        front[1].arctangent_over(front[0]).to_degrees()
    }
}

/// A flat side of a body.
#[derive(Debug, Clone, Copy)]
struct Side {
    /// Direction away from the body, of length 1.
    normal: Vector,
    /// Distance from the origin along the normal.
    distance: f64,
}

/// A convex body, as everything that is behind all of its sides.
#[derive(Debug, Clone)]
pub struct Body {
    /// The sides. The same one may be there twice.
    sides: Vec<Side>,
}

impl Body {
    /// Builds the smallest body around some corners, unless it is flat. Only some of them count if
    /// there are many, because the time grows with the fourth power of their number.
    pub fn around(corners: &[Vector]) -> Option<Self> {
        let corners = &outermost(corners)[..];
        let size = corners.iter().map(|one| length(sub(*one, corners[0])));
        let miss = size.fold(0.0, f64::max) * MISS;
        let mut sides: Vec<Side> = Vec::new();
        for (index, a) in corners.iter().enumerate() {
            for (next, b) in corners.iter().enumerate().skip(index + 1) {
                for c in &corners[next + 1..] {
                    let Some(side) = side([*a, *b, *c]) else {
                        continue;
                    };
                    let (low, high) = side.reach(corners);
                    if low >= -miss && high <= miss {
                        return None;
                    }
                    if high <= miss {
                        add_side(&mut sides, side, miss);
                    } else if low >= -miss {
                        add_side(&mut sides, side.reversed(), miss);
                    }
                }
            }
        }
        (sides.len() > 3).then_some(Self { sides })
    }

    /// Builds a body around a triangle that is only so thick that a ray cannot miss it, unless its corners are in a
    /// line.
    pub fn thin(corners: [Vector; 3]) -> Option<Self> {
        /// Half of its thickness as a share of its size.
        const HALF: f64 = 1e-4;
        let size = length(sub(corners[1], corners[0])).max(length(sub(corners[2], corners[0])));
        let step = times(side(corners)?.normal, HALF * size);
        let both = corners.map(|corner| [add(corner, step), sub(corner, step)]);
        Self::around(both.as_flattened())
    }

    /// Builds a ball of radius 0.5 around the origin. Its flat sides are as far inside of the real
    /// ball as outside.
    pub fn ball() -> Self {
        /// Number of the flat sides.
        const SIDES: usize = 160;
        /// Distance of the sides from the middle.
        const DISTANCE: f64 = 0.496;
        let sides = directions(SIDES).into_iter().map(|normal| Side {
            normal,
            distance: DISTANCE,
        });
        Self {
            sides: sides.collect(),
        }
    }

    /// Returns the body stretched along its own axes, then turned, then moved.
    pub fn placed(&self, scale: Vector, turn: &Turn, place: Vector) -> Self {
        let scale = scale.map(|part| part.abs().max(THIN).copysign(part));
        let sides = self.sides.iter().map(|side| {
            let normal = [0, 1, 2].map(|axis| side.normal[axis] / scale[axis]);
            let size = length(normal);
            let normal = times(turn.apply(normal), 1.0 / size);
            Side {
                normal,
                distance: side.distance / size + dot(normal, place),
            }
        });
        Self {
            sides: sides.collect(),
        }
    }

    /// Returns how far a ray goes until it enters the body. One that starts in it never does.
    pub fn enter(&self, eye: Vector, direction: Vector) -> Option<f64> {
        let (mut near, mut far) = (f64::NEG_INFINITY, f64::INFINITY);
        for side in &self.sides {
            let along = dot(side.normal, direction);
            let left = side.distance - dot(side.normal, eye);
            if along.abs() <= ALONG {
                if left < 0.0 {
                    return None;
                }
            } else if along < 0.0 {
                near = near.max(left / along);
            } else {
                far = far.min(left / along);
            }
            if near > far {
                return None;
            }
        }
        (near > TINY).then_some(near)
    }

    /// Returns the shortest way out of the body for an upright capsule with a radius and half of its height, or none if
    /// it does not touch the body. If its middle is outside, only the sides count that it is in front of
    /// (docs/porting-followup.md, "Way out of triangles").
    pub fn way_out(&self, middle: Vector, [radius, half]: [f64; 2]) -> Option<Vector> {
        let depths = self.sides.iter().map(|side| {
            let reach = radius + (half - radius).max(0.0) * side.normal[2].abs();
            let left = side.distance - dot(side.normal, middle);
            (left + reach, side.normal, side.distance)
        });
        let is_in_front =
            |(_, normal, distance): &(f64, Vector, f64)| dot(*normal, middle) > *distance;
        let is_outside = depths.clone().any(|it| is_in_front(&it));
        if depths.clone().any(|(depth, ..)| depth <= 0.0) {
            return None;
        }
        let sides = depths.filter(|it| !is_outside || is_in_front(it));
        let least = sides.min_by(|one, other| one.0.total_cmp(&other.0))?;
        Some(times(least.1, least.0))
    }
}

impl Side {
    /// Returns the lowest and the highest distance of some corners from the side.
    fn reach(&self, corners: &[Vector]) -> (f64, f64) {
        let distances = corners
            .iter()
            .map(|one| dot(self.normal, *one) - self.distance);
        distances.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), one| {
            (low.min(one), high.max(one))
        })
    }

    /// Returns the side with the body on its other side.
    fn reversed(self) -> Self {
        Self {
            normal: times(self.normal, -1.0),
            distance: -self.distance,
        }
    }
}

/// Returns the corners that are farthest in some direction if there are many, which only round
/// bodies have.
fn outermost(corners: &[Vector]) -> Vec<Vector> {
    /// Most corners that all count, and the number of directions for more of them.
    const MOST: usize = 100;
    if corners.len() <= MOST {
        return corners.to_vec();
    }
    let farthest = directions(MOST).into_iter().filter_map(|direction| {
        let corners = corners.iter().copied();
        corners.max_by(|one, other| dot(*one, direction).total_cmp(&dot(*other, direction)))
    });
    let mut found: Vec<_> = farthest.collect();
    found.sort_by(|one, other| one.partial_cmp(other).expect("the corners are numbers"));
    found.dedup();
    found
}

/// Returns the flat side through three corners, unless they are in a line.
fn side([a, b, c]: [Vector; 3]) -> Option<Side> {
    let [one, other] = [sub(b, a), sub(c, a)];
    let normal = cross(one, other);
    let size = length(normal);
    if size <= NARROW * length(one) * length(other) {
        return None;
    }
    let normal = times(normal, 1.0 / size);
    Some(Side {
        normal,
        distance: dot(normal, a),
    })
}

/// Adds a side, unless it is there already.
fn add_side(sides: &mut Vec<Side>, side: Side, miss: f64) {
    let is_same = |other: &Side| {
        let turned = length(sub(other.normal, side.normal)) < MISS;
        turned && (other.distance - side.distance).abs() <= miss
    };
    if !sides.iter().any(is_same) {
        sides.push(side);
    }
}

/// Returns directions that are spread evenly.
pub fn directions(count: usize) -> Vec<Vector> {
    let turn = PI * (1.0 + 5.0_f64.sqrt());
    let directions = (0..count).map(|index| {
        let place = index as f64 + 0.5;
        let height = 1.0 - 2.0 * place / count as f64;
        let width = (1.0 - height * height).sqrt();
        let (sin, cos) = (turn * place).sine_cosine();
        [width * cos, width * sin, height]
    });
    directions.collect()
}
