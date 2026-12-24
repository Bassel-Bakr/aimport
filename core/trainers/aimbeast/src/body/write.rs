//! Writes the player as a `.char` file, with a `.weap` file for the weapon
//! (docs/aimbeast-sgo-format.md, sections 7 and 8), and reads such files.

use crate::common::bodies::EYE_HEIGHT;
use crate::common::bodies::HALF_PLAYER;
use crate::common::bodies::PLAYER_RADIUS;
use contracts::model::profiles::Character;
use contracts::model::profiles::Hitbox;

/// Tells whether a character is as big as every player, with the eyes as high.
pub(crate) fn is_as_big(character: &Character) -> bool {
    let Hitbox { radius, height, .. } = character.hitbox;
    [radius, height, character.eye_height] == [PLAYER_RADIUS, 2.0 * HALF_PLAYER, EYE_HEIGHT]
}
