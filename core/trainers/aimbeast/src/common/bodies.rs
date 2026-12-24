//! The size of the player and of the bodies that move, as several features need it.

use contracts::model::profiles::Hitbox;
use contracts::model::profiles::Player;
use contracts::model::profiles::Shape;

/// Radius of every player.
pub(crate) const PLAYER_RADIUS: f64 = 26.0;

/// Half the height of the player in centimetres.
pub(crate) const HALF_PLAYER: f64 = 85.0;

/// How far the player's eyes are above the middle of the body.
pub(crate) const EYE_HEIGHT: f64 = 75.0;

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
