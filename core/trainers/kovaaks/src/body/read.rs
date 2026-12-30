//! Reads the body of a character: its size, its eyes and its health.

use crate::KOVAAKS;
use crate::common::rise::Rise;
use crate::file::text::parse_vector;
use contracts::scenario::profiles::{Character, Head, Hitbox, Movement, Shape};
use support::settings::Settings;

/// Reason for a character that hits or kills others to get health back.
pub(crate) const HEALING: &str = "its hits and kills give it no health back";

/// Reads a character that moves like this. If nothing can hurt it, it also loses no health by itself, because the game deals that as damage (0x1410703a0, 0x14106bbf0).
pub(crate) fn character(
    name: &str,
    profile: &Settings,
    invincible: bool,
    movement: Movement,
) -> Character {
    let gain = profile.signed("HealthRegenPerSec");
    Character {
        name: name.to_owned(),
        hitbox: hitbox(profile),
        eye_height: parse_vector(profile.text("CameraOffset")).z + Rise::read(profile).camera(),
        health: profile.number("MaxHealth").unwrap_or_default(),
        regeneration: if invincible { gain.max(0.0) } else { gain },
        hit_pause: hit_pause(profile),
        invincible,
        knockback: profile.number("DamageKnockbackFactor").unwrap_or_default(),
        movement,
    }
}

/// Tells whether a character gets health back for its hits or kills.
pub(crate) fn heals(profile: &Settings) -> bool {
    let mut keys = ["HealthRegainedonkill", "LifeStealPercent"].into_iter();
    keys.any(|key| !profile.is_default(key))
}

/// Reads how much of its gain of health a character loses by a hit. Without a delay, hits do not
/// touch the gain. With one, the steps start again after it, so half a step is lost on top.
fn hit_pause(profile: &Settings) -> f64 {
    let delay = profile.number("HealthRegenDelay").unwrap_or_default();
    if delay > 0.0 {
        delay + KOVAAKS.body.health_step / 2.0
    } else {
        0.0
    }
}

/// Reads the main hitbox. A ball ignores its height. No size is below 0 (0x142b26770).
pub(crate) fn hitbox(profile: &Settings) -> Hitbox {
    let number = |key| profile.number(key).unwrap_or_default();
    let radius = number("MainBBRadius").max(0.0);
    let shape = match profile.text("MainBBType") {
        "Spheroid" => Shape::Sphere,
        "Cuboid" => Shape::Box,
        _ => Shape::Cylinder,
    };
    let given_height = number("MainBBHeight").max(0.0);
    let height = if shape == Shape::Sphere {
        radius * 2.0
    } else {
        given_height
    };
    let head_radius = number("MainBBHeadRadius");
    let gap = profile.signed("MainBBHeadOffset") + (given_height - height) / 2.0;
    Hitbox {
        shape,
        radius,
        height,
        head: profile.flag("MainBBHasHead").then_some(Head {
            radius: head_radius,
            offset: gap + head_radius,
        }),
        only_headshots: profile.flag("HeadshotOnly"),
    }
}
