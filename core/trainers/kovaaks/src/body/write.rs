//! Writes the bodies of the player and the bots as character profiles
//! (docs/kovaaks-sce-format.md, section 4.4).

use crate::KOVAAKS;
use crate::common::rise::Rise;
use crate::file::sections::Pair;
use crate::file::text::{format_number, format_vector};
use contracts::scenario::profiles::{Character, ClearView, Hitbox, Range, Shape};

/// Number of weapons that a character can carry.
const WEAPONS: usize = 8;

/// What a character profile says besides the character itself.
pub(crate) struct Role<'a> {
    /// Names of the weapons.
    pub(crate) weapons: &'a [String],
    /// Time before a spawn.
    pub(crate) respawn_delay: Range,
    /// Radius around other characters in which it does not appear.
    pub(crate) free_radius: f64,
    /// Part of the view of this character in which no other one appears.
    pub(crate) clear_view: Option<ClearView>,
    /// Whether hits on the body do nothing.
    pub(crate) only_headshots: bool,
    /// Whether the character can crouch.
    pub(crate) can_crouch: bool,
    /// Whether the profile says that nothing takes health away.
    pub(crate) invincible: bool,
}

/// Returns the settings of a character that differ from the template, with these for its movement.
pub(crate) fn character(character: &Character, role: &Role, movement: Vec<Pair>) -> Vec<Pair> {
    let mut weapons = role.weapons.to_vec();
    weapons.resize(WEAPONS, String::new());
    let delay = |time: f64| format_number(time.max(KOVAAKS.file_text.shortest_delay));
    let invincible = role.invincible.to_string();
    let rise = Rise::of(&character.hitbox);
    let offset = format_vector([0.0, 0.0, -rise.body()]);
    let mut pairs = vec![
        ("MaxHealth", format_number(character.health)),
        ("WeaponProfileNames", weapons.join(";")),
        ("MinRespawnDelay", delay(role.respawn_delay.min)),
        ("MaxRespawnDelay", delay(role.respawn_delay.max)),
        ("BlockedSpawnRadius", format_number(role.free_radius)),
        (
            "CameraOffset",
            format_vector([0.0, 0.0, character.eye_height - rise.camera()]),
        ),
        ("SpawnOffsetMin", offset.clone()),
        ("SpawnOffsetMax", offset),
        ("HeadshotOnly", role.only_headshots.to_string()),
        ("CanCrouch", role.can_crouch.to_string()),
        ("InvinciblePlayer", invincible.clone()),
        ("InvincibleBots", invincible),
        ("HealthRegenPerSec", format_number(character.regeneration)),
        ("HealthRegenDelay", format_number(regain_delay(character))),
        ("DamageKnockbackFactor", format_number(character.knockback)),
    ];
    if let Some(view) = role.clear_view {
        pairs.push(("BlockSpawnFOV", format_number(view.angle)));
        pairs.push(("BlockSpawnDistance", format_number(view.reach)));
        pairs.push(("InvertBlockedSpawn", view.is_inverted.to_string()));
    }
    pairs.extend(hitbox(&character.hitbox));
    pairs.extend(movement);
    pairs
}

/// Returns the delay after a hit that costs a character as much of its gain of health. It only
/// counts for a gain, because hits never stop a loss in the neutral scenario.
fn regain_delay(character: &Character) -> f64 {
    if character.regeneration > 0.0 {
        (character.hit_pause - KOVAAKS.body.health_step / 2.0).max(0.0)
    } else {
        0.0
    }
}

/// Returns the settings of both hitboxes: for shots that hit at once and for
/// projectiles.
fn hitbox(hitbox: &Hitbox) -> Vec<Pair> {
    let shape = match hitbox.shape {
        Shape::Sphere => "Spheroid",
        Shape::Cylinder => "Cylindrical",
        Shape::Box => "Cuboid",
    };
    let mut pairs = Vec::new();
    for [kind, height, radius, has_head] in [
        [
            "MainBBType",
            "MainBBHeight",
            "MainBBRadius",
            "MainBBHasHead",
        ],
        [
            "ProjBBType",
            "ProjBBHeight",
            "ProjBBRadius",
            "ProjBBHasHead",
        ],
    ] {
        pairs.extend([
            (kind, shape.to_owned()),
            (height, format_number(hitbox.height)),
            (radius, format_number(hitbox.radius)),
            (has_head, hitbox.head.is_some().to_string()),
        ]);
    }
    if let Some(head) = hitbox.head {
        for [radius, offset] in [
            ["MainBBHeadRadius", "MainBBHeadOffset"],
            ["ProjBBHeadRadius", "ProjBBHeadOffset"],
        ] {
            pairs.push((radius, format_number(head.radius)));
            pairs.push((offset, format_number(head.offset - head.radius)));
        }
    }
    pairs
}
