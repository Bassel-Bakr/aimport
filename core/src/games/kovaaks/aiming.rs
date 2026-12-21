//! Reads where the shots of a weapon go besides its random spread and recoil
//! (docs/porting-followup.md, C-058).

use std::collections::HashMap;

use super::format::Section;
use super::kinds::pairs;
use super::profiles::split_names;
use crate::model::aiming::{Aiming, Pattern, Sights, Turn};
use crate::model::profiles::Spread;
use crate::settings::{Settings, parse_number, parse_signed};

/// Most bullets of one shot that get a place, so that a damaged file does not need much memory.
const MOST_BULLETS: usize = 1000;

/// Largest difference in degrees between two spreads that nobody notices.
const SAME_SPREAD: f64 = 0.01;

/// Reads where the shots of a weapon with these settings go, which come from this section. The
/// spreads are those from the hip and in the sights.
pub(super) fn read(
    profile: &Settings,
    section: Option<&Section>,
    [hip, sights]: [Spread; 2],
) -> Aiming {
    let pattern = pattern(profile, section);
    let recoil = if pattern.is_some() {
        "PSRADSScale"
    } else {
        "RecoilADSScale"
    };
    let factor = |key| usable(profile, key).unwrap_or(1.0);
    let sights = profile.flag("CanAimDownSight").then(|| Sights {
        speed: factor("ADSMoveFactor"),
        recoil: factor(recoil),
        spread: spread_factor(hip, sights),
    });
    Aiming {
        places: places(profile, section),
        pattern,
        sights: sights.unwrap_or_default(),
    }
}

/// Returns a number that a weapon has, if it is usable. The defaults of these settings are not known.
fn usable(profile: &Settings, key: &str) -> Option<f64> {
    profile.get(key).and_then(parse_number)
}

/// Returns the factor of the spread in the sights, which is that of a player who moves, unless there
/// is no spread then.
fn spread_factor(hip: Spread, sights: Spread) -> f64 {
    if hip.moving > 0.0 {
        sights.moving / hip.moving
    } else if hip.standing > 0.0 {
        sights.standing / hip.standing
    } else {
        1.0
    }
}

/// Lists what is lost about a weapon with this aiming, and these spreads from the hip and in the
/// sights. A second weapon that does nothing when it shoots too is not lost.
pub(super) fn losses(
    profile: &Settings,
    aiming: &Aiming,
    [hip, sights]: [Spread; 2],
    does_something: impl Fn(&str) -> bool,
) -> Vec<&'static str> {
    let has_sights = profile.flag("CanAimDownSight");
    let is_off = |own: f64, other: f64| (own * aiming.sights.spread - other).abs() > SAME_SPREAD;
    let has_other_spread =
        has_sights && (is_off(hip.standing, sights.standing) || is_off(hip.moving, sights.moving));
    let shoots = |key: &str| {
        let others = split_names(profile.text(key));
        others.into_iter().any(&does_something)
    };
    let shoots_other = shoots("AlsoShoot") || (has_sights && shoots("ADSShoot"));
    let losses = [
        (has_other_spread, "the spread in the sights is not the same"),
        (
            shoots_other,
            "the second weapon that shoots too is not converted yet",
        ),
        (
            starts_assistance(profile),
            "aim assistance is not converted yet",
        ),
    ];
    let losses = losses.into_iter();
    let losses = losses.filter_map(|(is_lost, loss)| is_lost.then_some(loss));
    losses.collect()
}

/// Tells whether shooting starts aim assistance that turns the view. Any other needs a key of its
/// own, which hardly depends on the weapon.
fn starts_assistance(profile: &Settings) -> bool {
    let is_on = |key: &str| usable(profile, key) != Some(0.0);
    let turns = |key: &str| profile.get(key).is_none() || profile.flag(key);
    profile.number("AAMode") == Some(1.0)
        && ["AAAlpha", "AAMaxSpeed", "AAFOV"].into_iter().all(is_on)
        && ["TrackHorizontal", "TrackVertical"].into_iter().any(turns)
}

/// Reads the recoil pattern of a weapon, if it has any that turns something.
fn pattern(profile: &Settings, section: Option<&Section>) -> Option<Pattern> {
    let entries = numbered(section, "PSR");
    let kicks = (0..).map_while(|index| entries.get(&index));
    let kicks: Vec<_> = kicks.map(|&[up, right]| Turn { up, right }).collect();
    let turns = kicks.iter().any(|kick| kick.size() > 0.0);
    let restart = usable(profile, "PSRLoopStartIndex").unwrap_or_default() as usize;
    let returns = profile.get("PSRAutoReset").is_none() || profile.flag("PSRAutoReset");
    let recovery = usable(profile, "PSRResetDegreesPerSec");
    (profile.flag("UsePerShotRecoil") && turns).then(|| Pattern {
        restart: restart.min(kicks.len() - 1),
        kicks,
        tracking: usable(profile, "PSRViewRecoilTracking").unwrap_or(1.0),
        time: usable(profile, "PSRTimeToPeak").unwrap_or_default(),
        recovery: recovery.filter(|speed| returns && *speed > 0.0),
        crouched: usable(profile, "PSRCrouchScale").unwrap_or(1.0),
    })
}

/// Reads the place of each bullet of a shot, if one of them does not fly to the crosshair.
fn places(profile: &Settings, section: Option<&Section>) -> Vec<Turn> {
    if !profile.flag("UsePerBulletSpread") {
        return Vec::new();
    }
    let bullets = profile.number("ShotsPerClick").unwrap_or_default().max(1.0) as usize;
    let entries = numbered(section, "PBS");
    let places = (0..bullets.min(MOST_BULLETS)).map(|index| {
        let [radius, angle] = entries.get(&index).copied().unwrap_or_default();
        let (sine, cosine) = angle.to_radians().sin_cos();
        Turn {
            up: radius * sine,
            right: radius * cosine,
        }
    });
    let places: Vec<_> = places.collect();
    if places.iter().all(|place| place.size() == 0.0) {
        Vec::new()
    } else {
        places
    }
}

/// Reads the settings of a section that have a prefix, a number and two numbers as their value. Only
/// the last one of repeated keys counts.
fn numbered(section: Option<&Section>, prefix: &str) -> HashMap<usize, [f64; 2]> {
    let lines = section.map_or(&[][..], |section| &section.lines);
    let entries = pairs(lines).filter_map(|(key, value)| {
        let index = key.strip_prefix(prefix)?.parse().ok()?;
        let (first, second) = value.split_once(',')?;
        Some((index, [parse_signed(first)?, parse_signed(second)?]))
    });
    entries.collect()
}
