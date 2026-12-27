//! The size of the player and of the bodies that move, as several features need it.

use crate::AIMBEAST;
use contracts::scenario::profiles::{Head, Hitbox, Player, Shape};

/// Ball that looks as large as the head of a human body.
pub(crate) const HUMAN_HEAD: Head = Head {
    radius: 14.4,
    offset: 8.0,
};

/// Tells whether the player cannot walk.
pub(crate) fn is_still(player: &Player) -> bool {
    player.character.movement.speed == 0.0
}

/// Returns half the height of the body that moves for a bot with this target. Such
/// a body is a capsule, which is at least as high as it is wide.
pub(crate) fn half_body(target: &Hitbox) -> f64 {
    target.radius.max(target.height / 2.0)
}

/// Tells whether a body becomes a capsule. With a head, every one does, because only capsules have
/// heads.
pub(crate) fn is_capsule(hitbox: &Hitbox) -> bool {
    hitbox.shape == Shape::Cylinder || hitbox.head.is_some()
}

/// Returns the radius and half of the height of the capsule with which a bot of some size moves. Only a
/// human body has another size than that.
pub(crate) fn mover(is_human: bool, hitbox: &Hitbox) -> [f64; 2] {
    if is_human {
        AIMBEAST
            .common_bodies
            .human_mover
            .map(|size| size * hitbox.height / AIMBEAST.common_bodies.human_height)
    } else {
        [hitbox.radius, hitbox.height / 2.0]
    }
}
