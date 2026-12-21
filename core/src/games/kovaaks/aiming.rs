//! Reads where the shots of a weapon go besides its random spread and recoil
//! (docs/porting-followup.md, C-058).

use std::collections::HashMap;

use super::format::Section;
use super::kinds::pairs;
use crate::model::aiming::{Aiming, Turn};
use crate::settings::{Settings, parse_signed};

/// Most bullets of one shot that get a place, so that a damaged file does not need much memory.
const MOST_BULLETS: usize = 1000;

/// Reads where the shots of a weapon with these settings go, which come from this section.
pub(super) fn read(profile: &Settings, section: Option<&Section>) -> Aiming {
    Aiming {
        places: places(profile, section),
    }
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
