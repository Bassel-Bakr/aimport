//! How the engine of both games reckons turns, with its own sine, arc sine and arc tangent and with numbers of 32 bits. The last bits of a turn decide which way
//! leads out of triangles (docs/porting-followup.md, "Way out of triangles").

use crate::GEOMETRY;
use crate::space::Rotation;

/// A turn, whose last number is the part without an axis.
pub type Turn = [f32; 4];

/// Returns a sum of the powers of a number with these factors, beginning with that of the number itself.
fn powers(factors: &[f32], square: f32) -> f32 {
    factors
        .iter()
        .rev()
        .copied()
        .reduce(|sum, factor| sum * square + factor)
        .unwrap_or_default()
}

/// Returns the sine and the cosine of half of an angle in degrees.
fn halved(angle: f32) -> [f32; 2] {
    let numbers = &GEOMETRY.turns;
    let rounds = angle / numbers.whole;
    let rounds = if rounds.abs() < numbers.large {
        rounds.trunc()
    } else {
        rounds
    };
    let own = (angle - rounds * numbers.whole)
        .min(numbers.whole)
        .max(-numbers.whole)
        * numbers.half_degree;
    let own = own - (numbers.per_round * own).round_ties_even() * numbers.round;
    let is_far = own.abs() > numbers.quarter_round;
    let own = if is_far {
        numbers.half_round.copysign(own) - own
    } else {
        own
    };
    let square = own * own;
    [
        powers(&numbers.sine, square) * own,
        powers(&numbers.cosine, square) * if is_far { -1.0 } else { 1.0 },
    ]
}

/// Returns the turn by a pitch, a yaw and a roll in degrees (0x141553770, and 0x1415501f0 for the same with the roll first).
pub fn quaternion(angles: [f32; 3]) -> Turn {
    let [[sp, cp], [sy, cy], [sr, cr]] = angles.map(halved);
    [
        sy * sp * cr - cy * cp * sr,
        -(cy * sp * cr) - sy * cp * sr,
        sy * cp * cr - cy * sp * sr,
        cy * cp * cr + sy * sp * sr,
    ]
}

/// Returns the angle whose tangent is the quotient of two numbers (0x1414ad670).
fn arc_tangent(y: f32, x: f32) -> f32 {
    let numbers = &GEOMETRY.turns;
    let [long, short] = [y.abs().max(x.abs()), y.abs().min(x.abs())];
    if long == 0.0 {
        return 0.0;
    }
    let part = short / long;
    let angle = part * powers(&numbers.arc_tangent, part * part);
    let angle = if y.abs() > x.abs() {
        numbers.quarter_round - angle
    } else {
        angle
    };
    let angle = if x < 0.0 {
        numbers.half_round - angle
    } else {
        angle
    };
    if y < 0.0 { -angle } else { angle }
}

/// Returns the angle whose sine is a number (in 0x141554360).
fn arc_sine(sine: f32) -> f32 {
    let numbers = &GEOMETRY.turns;
    let part = sine.abs();
    let angle = (1.0 - part).max(0.0).sqrt() * powers(&numbers.arc_sine, part);
    let right = numbers.arc_sine[0];
    if sine >= 0.0 {
        right - angle
    } else {
        angle - right
    }
}

/// Returns an angle in degrees between -180 and 180 (0x1414ad760 and what follows it).
fn wound(angle: f32) -> f32 {
    let whole = GEOMETRY.turns.whole;
    let rounds = angle / whole;
    let rounds = if rounds.abs() < GEOMETRY.turns.large {
        rounds.trunc()
    } else {
        rounds
    };
    let past = rounds * whole;
    let left = angle
        - if past.abs() > angle.abs() {
            angle
        } else {
            past
        };
    let left = if left >= -whole {
        left.min(whole)
    } else {
        -whole
    };
    let left = if left < 0.0 { left + whole } else { left };
    if left > whole / 2.0 {
        left - whole
    } else {
        left
    }
}

/// Returns the pitch, the yaw and the roll of a turn in degrees (0x141554360).
fn angles([x, y, z, w]: Turn) -> [f32; 3] {
    let numbers = &GEOMETRY.turns;
    let degree = numbers.degrees;
    let upright = x * z - y * w;
    let yaw = arc_tangent(
        (w * z + w * z) + (x * y + x * y),
        1.0 - ((z * z + z * z) + (y * y + y * y)),
    ) * degree;
    let right = numbers.upright.copysign(upright);
    if upright.abs() > numbers.steep {
        let twice = arc_tangent(x, w) * numbers.two_degrees;
        return [
            right,
            yaw,
            wound(if upright < 0.0 { -yaw } else { yaw } - twice),
        ];
    }
    let roll = arc_tangent(
        y * z * -2.0 - (x * w + x * w),
        1.0 - ((x * x + x * x) + (y * y + y * y)),
    );
    [arc_sine(upright + upright) * degree, yaw, roll * degree]
}

/// Returns the turn by a pitch, a yaw and a roll in degrees that somebody has made a turn before, and angles of that again.
pub fn remade(angles_of: [f32; 3]) -> Turn {
    quaternion(angles(quaternion(angles_of)))
}

/// Returns a turn with the same numbers.
pub fn exact(turn: Turn) -> Rotation {
    let [x, y, z, w] = turn.map(f64::from);
    Rotation { x, y, z, w }
}
