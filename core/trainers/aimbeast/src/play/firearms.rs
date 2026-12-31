//! Reads what a weapon of the player does when its key is held (`AB_C_Trainer`, docs/app.md).

use crate::AIMBEAST;
use crate::file::files::Profile;
use crate::play::curve;
use crate::play::customs::{interval, thrown};
use crate::weapon::aiming::read::points;
use crate::weapon::read::longest_reload;
use simulation::stage::containers::Ease;
use simulation::stage::firearms::{Back, Firearm, Kick, Mode, Path, Recoil, Refill};

/// Reads a weapon in the hands of a player (`UpdateCharacter` 6806 to 9939, `Override Weapon` 71 to 3204). The game takes all numbers as they are, also below 0.
/// Those that only count something mean the same as 0 then.
pub(super) fn firearm(weapon: &Profile, player: &Profile) -> Firearm {
    let number = |key: &str| weapon.number(key);
    let refill = |switch: &str, amount: &str| {
        if weapon.flag(switch) {
            Refill::All
        } else {
            Refill::Some(weapon.signed(amount) as i32)
        }
    };
    let speed = |key: &str| player.signed(key);
    let kind = weapon.text("WeaponType");
    let shoots = ["HITSCAN", "PROJECTILE"]
        .iter()
        .any(|name| kind.eq_ignore_ascii_case(name));
    Firearm {
        mode: mode(&weapon.text("WeaponCategory")),
        pulls: mode(&weapon.text("WeaponCategory").to_ascii_uppercase()),
        shoots,
        bullets: number("BulletsPerShot").trunc() as i32,
        burst: (
            number("BurstBulletsCount").trunc() as u32,
            number("BurstInterval"),
        ),
        interval: interval(weapon.signed("FireRate")),
        ammo: number("AmmoCount").round() as i32,
        is_endless: weapon.flag("InfiniteAmmo?"),
        reload: ["ReloadTime", longest_reload(weapon)].map(|key| weapon.signed(key)),
        refills: [
            refill("RefillAmmoOnHit?", "RefillAmmoOnHitAmount"),
            refill("RefillAmmoOnKill?", "RefillAmmoOnKillAmount"),
        ],
        spread: ["Spread", "SpreadMoving"]
            .map(|key| weapon.signed(key) / AIMBEAST.weapon_write.spread_per_degree),
        spread_factors: [
            [1.0, weapon.signed("SpreadADS")],
            [
                weapon.signed("SpreadCrouch"),
                weapon.signed("SpreadADSCrouch"),
            ],
        ],
        speeds: [
            [speed("MovSpeed"), speed("ADSMovSpeed")],
            [speed("CrouchMovSpeed"), speed("ADSCrouchMovSpeed")],
        ],
        recoil: recoil(weapon),
        toss: kind
            .eq_ignore_ascii_case("PROJECTILE")
            .then(|| thrown(weapon)),
    }
}

/// Returns what a weapon of a category does, if the game knows that.
fn mode(category: &str) -> Option<Mode> {
    match category {
        "FULL AUTO" => Some(Mode::Auto),
        "SEMI AUTO" => Some(Mode::Single),
        "BURST" => Some(Mode::Burst),
        _ => None,
    }
}

/// Reads how a weapon turns the view. With a speed below 0, a time line goes back from its start, so it ends at once (`UpdateCharacter` 9814 and 9897, 0x143079cb0).
fn recoil(weapon: &Profile) -> Recoil {
    let rate =
        |key: &str| f64::from(weapon.signed(key) as f32 * AIMBEAST.play_firearms.recoil_rate);
    let points = points(weapon);
    Recoil {
        is_on: weapon.flag("EnableRecoil?"),
        is_split: weapon.text("RecoilType") == "PREDICTIVE (Multishot)",
        places: places(&points),
        kick: kick(weapon, &points),
        scales: [
            [
                weapon.signed("RecoilScale"),
                weapon.signed("RecoilScaleADS"),
            ],
            [
                weapon.signed("RecoilScaleCrouch"),
                weapon.signed("RecoilScaleADSCrouch"),
            ],
        ],
        rate: rate("RecoilSpeed"),
        ease: ease(
            weapon,
            [
                "RecoilInterpolationType",
                "RecoilInterpolationEaseExp",
                "RecoilInterpolationSteps",
            ],
        ),
        back: weapon.flag("ResetRecoil?").then(|| Back {
            pause: weapon.number("RecoilResetDelay"),
            rate: rate("RecoilResetSpeed"),
            ease: ease(
                weapon,
                [
                    "RecoilResetInterpolation",
                    "RecoilResetInterpolationEaseExp",
                    "RecoilResetInterpolationSteps",
                ],
            ),
        }),
    }
}

/// Reads how far the points of a pattern are from the first one (`UpdateMultishotRecoilOffset`).
fn places(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let [x, y] = points.first().copied().unwrap_or_default();
    let part = 1.0 / AIMBEAST.weapon_aiming_write.place;
    points
        .iter()
        .map(|point| [(point[0] - x) * part, (point[1] - y) * part])
        .collect()
}

/// Reads where a weapon turns the view (`GetRecoilYawAndPitchStrenght`). A strength of 1 is one degree by
/// chance, because the game multiplies it by 0.4 and the controller by 2.5. For points, that is 5 of 500 times 2.5.
fn kick(weapon: &Profile, points: &[[f64; 2]]) -> Kick {
    let ranges = ["Horizontal", "Vertical"]
        .map(|axis| ["Min", "Max"].map(|end| weapon.signed(&format!("{end}Recoil{axis}Strength"))));
    let kind = weapon.text("RecoilType");
    let leads = kind == "PREDICTIVE (CSGO)";
    if !["PREDICTIVE", "PREDICTIVE (CSGO)"]
        .iter()
        .any(|name| kind.eq_ignore_ascii_case(name))
    {
        return Kick::Random(ranges);
    }
    let part = 1.0 / AIMBEAST.weapon_aiming_write.per_degree;
    Kick::Path(Path {
        points: points.iter().map(|[x, y]| [x * part, -y * part]).collect(),
        ring: ["RecoilLoopRangeStart", "RecoilLoopRangeEnd"].map(|key| weapon.signed(key) as i32),
        leads,
    })
}

/// Reads how evenly something goes (`EEasingFunc`).
fn ease(weapon: &Profile, [name, power, steps]: [&str; 3]) -> Ease {
    let name = weapon.text(name);
    let name = name
        .rsplit("::")
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    if name == "STEP" {
        return Ease::Steps(weapon.signed(steps));
    }
    curve(&name, weapon.signed(power)).map_or(Ease::Even, Ease::Curved)
}

#[cfg(test)]
mod tests;
