//! Reads what a hit does to its target: its damage, and how it pushes and slows it down.

#[cfg(test)]
mod tests;

use crate::weapon::OUT_OF_REACH;
use contracts::model::HitDamage;
use contracts::model::profiles::{Falloff, Knockback, Slowdown};
use support::settings::Settings;

/// Reads the damage of a bullet.
pub(crate) fn damage(profile: &Settings) -> HitDamage {
    let body = profile.number("DamagePerShot").unwrap_or_default();
    let factor = if profile.flag("HeadshotCapable") {
        profile.number("HeadshotMultiplier").unwrap_or(1.0)
    } else {
        1.0
    };
    HitDamage {
        body,
        head: body * factor,
    }
}

/// Reads how a weapon loses damage, if that starts within reach.
pub(crate) fn falloff(profile: &Settings) -> Option<Falloff> {
    let number = |key| profile.number(key).unwrap_or_default();
    let falloff = Falloff {
        start: number("DamageFalloffStartDistance"),
        end: number("DamageFalloffStopDistance"),
        damage: profile.number("DamageAtMaxRange")?,
    };
    let matters = falloff.start < OUT_OF_REACH && falloff.damage != number("DamagePerShot");
    matters.then_some(falloff)
}

/// Reads how a hit pushes its target. Only a part of that depends on the damage
/// (docs/porting-followup.md, C-009).
pub(crate) fn knockback(profile: &Settings) -> Option<Knockback> {
    let damage = damage(profile);
    let level = ["FlatKnockbackHorizontalMin", "FlatKnockbackHorizontal"];
    let up = ["FlatKnockbackVerticalMin", "FlatKnockbackVertical"];
    let knockback = Knockback {
        ground: damage.body * profile.signed("KnockbackFactor"),
        air: damage.body * profile.signed("KnockbackFactorAir"),
        head_factor: if damage.body > 0.0 {
            damage.head / damage.body
        } else {
            1.0
        },
        level: profile.range(level[0], level[1]),
        up: profile.range(up[0], up[1]),
    };
    knockback.if_any()
}

/// Reads how a hit slows down its target. It only does that if both factors are below 1.
pub(crate) fn slowdown(profile: &Settings) -> Option<Slowdown> {
    let time = profile.number("TaggingDuration")?;
    let factor = profile.number("TaggingHitFactor")?;
    let least = profile.number("TaggingMaxFactor")?;
    let slows = time > 0.0 && factor < 1.0 && least < 1.0;
    slows.then_some(Slowdown::Gradual {
        factor,
        least,
        time,
    })
}
