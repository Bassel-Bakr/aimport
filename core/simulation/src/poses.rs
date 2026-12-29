//! The parts that the poses of a model are made of, as the engine of KovaaKs has them (docs/porting-followup.md, C-111).
//!
//! AimPort has no animations of the games. So whoever uses this brings the sequences, the grids of the blend spaces and the states with their
//! rules.
//!
//! A pose has one [`Bone`] for each bone of the model, in the order of its joints. Each is seen from the bone that it hangs on, until
//! [`whole`] puts them together.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

pub mod choices;
pub mod easing;
pub mod limbs;
pub mod mixing;
pub mod sequences;
pub mod spaces;
pub mod states;

use crate::SIMULATION;
use crate::arena::skins::{Bone, Joint};
use geometry::space::{Point, Rotation};

/// Puts bones that are seen from the ones that they hang on together, so that they are seen from the model (0x140f2adc0). The model has
/// no bone with a scale below 0, for which the game has a way of its own.
pub fn whole(joints: &[Joint], pose: &[Bone], bones: &mut Vec<Bone>) {
    bones.clear();
    for (joint, own) in joints.iter().zip(pose) {
        let bone = joint
            .parent
            .map_or(*own, |parent| hang(&bones[parent], own));
        bones.extend([bone]);
    }
}

/// Moves a bone of a pose to a place, and turns it in addition, both seen from the model (`ModifyBone`, 0x14265e710). All bones that hang on it go with
/// it. The bones are only a place to work with.
pub fn shift(
    joints: &[Joint],
    pose: &mut [Bone],
    bones: &mut Vec<Bone>,
    (index, place, turn): (usize, Point, Rotation),
) {
    whole(joints, pose, bones);
    let own = Bone {
        place,
        turn: turn.after(bones[index].turn),
        ..bones[index]
    };
    pose[index] = joints[index]
        .parent
        .map_or(own, |parent| seen_from(&own, &bones[parent]));
}

/// Returns a bone as it is seen from another one (0x14154bf10).
pub fn seen_from(bone: &Bone, parent: &Bone) -> Bone {
    let back = parent.turn.inverse();
    let share = |part: f64| {
        if part.abs() <= SIMULATION.poses.flat {
            0.0
        } else {
            part.recip()
        }
    };
    let [x, y, z] = parent.scale.axes().map(share);
    let shrink = Point::new(x, y, z);
    Bone {
        place: back.apply(bone.place - parent.place).scaled(shrink),
        turn: back.after(bone.turn),
        scale: bone.scale.scaled(shrink),
    }
}

/// Returns a bone that hangs on another one, seen from where that one is seen from.
pub fn hang(parent: &Bone, own: &Bone) -> Bone {
    Bone {
        place: parent.place + parent.turn.apply(own.place.scaled(parent.scale)),
        turn: parent.turn.after(own.turn),
        scale: own.scale.scaled(parent.scale),
    }
}
