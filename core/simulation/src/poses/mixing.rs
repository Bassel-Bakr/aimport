//! Poses that are mixed or added to each other.

use crate::SIMULATION;
use crate::arena::skins::Bone;
use geometry::space::{Point, Rotation};

/// Moves a pose some share of the way to another one (0x142a4e730). The lengths of the turns are only right after [`tidy`].
pub fn lean(pose: &mut [Bone], to: &[Bone], share: f64) {
    for (bone, to) in pose.iter_mut().zip(to) {
        *bone = joined(&part(bone, 1.0 - share), to, share);
    }
}

/// Mixes poses by their weights, which make 1 together (0x142a17270, 0x142a176c0, 0x1402970a0 and 0x140296ff0).
pub fn mix<'a>(mut parts: impl Iterator<Item = (&'a [Bone], f64)>, pose: &mut Vec<Bone>) {
    pose.clear();
    let Some((first, weight)) = parts.next() else {
        return;
    };
    pose.extend(first.iter().map(|bone| part(bone, weight)));
    let mut is_mixed = false;
    for (other, weight) in parts {
        is_mixed = true;
        for (bone, other) in pose.iter_mut().zip(other) {
            *bone = joined(bone, other, weight);
        }
    }
    if is_mixed {
        tidy(pose);
    }
}

/// Adds a pose that only says what changes to another one, by some share (0x142a13f20, 0x142a13ff0 and 0x140295340).
pub fn add(pose: &mut [Bone], extra: &[Bone], share: f64) {
    let numbers = &SIMULATION.poses;
    if share > numbers.nothing {
        for (bone, extra) in pose.iter_mut().zip(extra) {
            let turn = if share >= numbers.whole {
                extra.turn
            } else {
                unit(eased(extra.turn, share))
            };
            *bone = Bone {
                place: bone.place + extra.place * share,
                turn: turn.after(bone.turn),
                scale: bone
                    .scale
                    .scaled(extra.scale * share + Point::new(1.0, 1.0, 1.0)),
            };
        }
    }
    tidy(pose);
}

/// Gives all turns of a pose the length 1 again (0x142a9eb30).
pub fn tidy(pose: &mut [Bone]) {
    for bone in pose {
        bone.turn = unit(bone.turn);
    }
}

/// Returns a turn with the length 1, or none if it is too short for that (0x1404d5f20).
pub(super) fn unit(turn: Rotation) -> Rotation {
    let square = alike(turn, turn);
    if square < SIMULATION.poses.flat {
        return Rotation::default();
    }
    times(turn, square.sqrt().recip())
}

/// Returns some share of a turn, whose length is not 1 then. It goes the shorter way.
fn eased(turn: Rotation, share: f64) -> Rotation {
    let still = if turn.w < 0.0 {
        share - 1.0
    } else {
        1.0 - share
    };
    let part = times(turn, share);
    Rotation {
        w: part.w + still,
        ..part
    }
}

/// Returns a bone with everything multiplied by a weight.
fn part(bone: &Bone, weight: f64) -> Bone {
    Bone {
        place: bone.place * weight,
        turn: times(bone.turn, weight),
        scale: bone.scale * weight,
    }
}

/// Adds a bone with a weight to a sum, with its turn on the side that is nearer to that of the sum.
fn joined(sum: &Bone, other: &Bone, weight: f64) -> Bone {
    let other = part(other, weight);
    let side = if alike(other.turn, sum.turn) < 0.0 {
        -1.0
    } else {
        1.0
    };
    let turn = times(other.turn, side);
    Bone {
        place: sum.place + other.place,
        turn: Rotation {
            x: sum.turn.x + turn.x,
            y: sum.turn.y + turn.y,
            z: sum.turn.z + turn.z,
            w: sum.turn.w + turn.w,
        },
        scale: sum.scale + other.scale,
    }
}

/// Returns the sum of the products of the parts of two turns.
pub(super) fn alike(one: Rotation, other: Rotation) -> f64 {
    one.x * other.x + one.y * other.y + one.z * other.z + one.w * other.w
}

/// Returns a turn with all of its parts multiplied by a number.
pub(super) fn times(turn: Rotation, by: f64) -> Rotation {
    Rotation {
        x: turn.x * by,
        y: turn.y * by,
        z: turn.z * by,
        w: turn.w * by,
    }
}
