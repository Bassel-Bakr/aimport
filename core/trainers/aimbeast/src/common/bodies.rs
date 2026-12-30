//! The size of the player and of the bodies that move, as several features need it.

use crate::AIMBEAST;
use contracts::scenario::Scenario;
use contracts::scenario::profiles::{Head, Hitbox, Player, Shape};
use geometry::space::Point;

/// Ball that looks as large as the head of a human body.
pub(crate) const HUMAN_HEAD: Head = Head {
    radius: 14.4,
    offset: 8.0,
};

/// Tells whether the player cannot get anywhere: neither by walking, nor by the push of their own shots.
pub(crate) fn is_still(player: &Player) -> bool {
    player.character.movement.speed == 0.0 && player.rocket.is_none()
}

/// Tells whether no key of the player does anything but shoot. `DisablePlayerMovement?` also stops jumps (`AB_C_Trainer` 16304), so it is not for somebody who can only jump.
pub(crate) fn is_fixed(player: &Player) -> bool {
    let movement = &player.character.movement;
    is_still(player) && !(movement.can_jump && movement.jump_speed.max > 0.0)
}

/// Returns where the eyes of the player are, if the player cannot move, so that nothing gets between them and a target.
pub(crate) fn player_eyes(scenario: &Scenario) -> Option<Point> {
    let player = &scenario.player.as_ref()?.value.character;
    let spawn = scenario.geometry.as_ref()?.value.player_spawns.first()?;
    let eyes = spawn.position + Point::new(0.0, 0.0, player.eye_height);
    (player.movement.speed <= 0.0).then_some(eyes)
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
