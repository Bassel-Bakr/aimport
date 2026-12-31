//! Reads the values of a scenario as the game does when it loads one (0x1411a03e0, 0x1411a06a0, 0x14119d4a0, 0x1411a15d0, 0x1411a1180,
//! 0x1411a0730 and 0x1411a04f0, docs/porting-followup.md, C-107).
//!
//! It writes down what the game takes from each value, so that everything that plays the scenario reads the same. What is empty or no
//! number counts as 0 then, and only a setting that is missing has its usual value.

use crate::file::format::{Document, Line, Section};
use crate::file::header;
use crate::file::kinds::{self, CHARACTER, Kind};
use crate::file::profiles::{Profiles, section_name};
use crate::play::controller::parts;
use geometry::maths::Maths;
use support::settings::Settings;

/// The settings that are whole numbers. Those of a weapon ability and of a character with the same name are too.
const WHOLE: [&str; 13] = [
    "AAMode",
    "AirJumpCount",
    "AmmoPerShot",
    "AmmoRegainedOnKill",
    "AmmoReloadedOnKill",
    "BounceCount",
    "BurstShotCount",
    "IncReloadAmmoPerLoop",
    "MagazineMax",
    "PSRLoopStartIndex",
    "PlayerMaxLives",
    "PlayerTeam",
    "ShotsPerClick",
];

/// The settings that are yes or no, but whose usual value does not say so (0x1411b5550 and 0x141183980).
const FLAGS: [&str; 2] = ["DisableCharacterSkinOverrides", "IsChallenge"];

/// The settings that are lists of whole numbers.
const WHOLE_LISTS: [&str; 2] = ["BotMaxLives", "BotTeams"];

/// The settings that are lists of numbers.
const LISTS: [&str; 3] = [
    "DodgeProfileWeights",
    "ProfileWeights",
    "WeaponProfileWeights",
];

/// The numbers whose usual value is that of another setting (0x1411a0470).
const DEPENDENT: [&str; 2] = ["CrouchingAcceleration", "JumpVelocity"];

/// What a setting is besides a number, if its text is one of these in any case (0x14157e8d0).
const YES: [&str; 4] = ["T", "True", "Yes", "On"];

/// The axes of a vector.
const AXES: [&str; 3] = ["X=", "Y=", "Z="];

/// How a number in another base than ten begins.
const HEXADECIMAL: [&str; 2] = ["0x", "0X"];

/// Returns the hexadecimal number with which a text begins, which may have a fraction and a power of 2 behind a `p`.
fn hexadecimal(text: &str) -> f64 {
    let (mut amount, mut share, mut is_behind) = (0.0, 1.0, false);
    for (place, letter) in text.char_indices() {
        if let Some(digit) = letter.to_digit(16) {
            amount = amount * 16.0 + f64::from(digit);
            share *= if is_behind { 16.0 } else { 1.0 };
        } else if letter == '.' && !is_behind {
            is_behind = true;
        } else {
            let power = text[place..].strip_prefix(['p', 'P']).map_or(0, whole);
            return amount / share * 2.0_f64.whole_power(power);
        }
    }
    amount / share
}

/// Returns the number with which a text begins, or 0 if it does not begin with one (`_wtof` of the Windows library that the game uses, by what
/// it returns for such texts).
pub(crate) fn number(text: &str) -> f64 {
    let text = text.trim_start();
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    let digits = HEXADECIMAL
        .iter()
        .find_map(|start| digits.strip_prefix(start));
    if let Some(digits) = digits {
        let amount = hexadecimal(digits);
        return if text.starts_with('-') {
            -amount
        } else {
            amount
        };
    }
    let starts = (1..=text.len()).rev().filter_map(|end| text.get(..end));
    let mut numbers = starts.filter_map(|start| start.parse().ok());
    numbers.next().unwrap_or_default()
}

/// Returns the whole number with which a text begins, or 0 if it does not begin with one (`_wtoi`).
fn whole(text: &str) -> i32 {
    let text = text.trim_start();
    let sign = usize::from(text.starts_with(['+', '-']));
    let digits = text
        .bytes()
        .skip(sign)
        .take_while(u8::is_ascii_digit)
        .count();
    let amount: f64 = text[..sign + digits].parse().unwrap_or_default();
    amount as i32
}

/// Tells whether a text switches something on (0x14119d4a0).
fn flag(text: &str) -> bool {
    YES.iter().any(|yes| yes.eq_ignore_ascii_case(text)) || whole(text) != 0
}

/// Returns the number behind a name in a text. No letter or digit may be right before the name (0x141599fe0).
fn behind(text: &str, name: &str) -> Option<f64> {
    let mut before = None;
    for (place, letter) in text.char_indices() {
        let is_free = before.is_none_or(|letter: char| !letter.is_ascii_alphanumeric());
        let rest = &text[place..];
        let is_there = rest
            .get(..name.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(name));
        if is_free && is_there {
            return Some(number(&rest[name.len()..]));
        }
        before = Some(letter);
    }
    None
}

/// Writes a number as the game keeps it, with half of the usual exactness.
fn written(number: f64) -> String {
    (number as f32).clamp(f32::MIN, f32::MAX).to_string()
}

/// Writes a vector. An axis that is missing is 0, and so are those behind it (0x1411a15d0).
fn vector(text: &str) -> String {
    let mut axes = AXES.iter().map_while(|axis| behind(text, axis));
    let axes = AXES.map(|axis| format!("{axis}{}", written(axes.next().unwrap_or_default())));
    axes.join(" ")
}

/// Writes the four numbers of a spread, which are all 0 if there are fewer (0x141185450).
fn spread(text: &str) -> String {
    let mut numbers: Vec<_> = text
        .split(',')
        .filter(|part| !part.is_empty())
        .map(number)
        .collect();
    if numbers.len() < 4 {
        numbers.clear();
    }
    numbers.resize(4, 0.0);
    let numbers: Vec<_> = numbers.into_iter().map(written).collect();
    numbers.join(",")
}

/// Writes a list whose parts are read in some way. Empty parts keep their place.
fn list(text: &str, read: impl Fn(&str) -> String) -> String {
    let parts: Vec<_> = parts(text).map(read).collect();
    parts.join(";")
}

/// Returns what the game takes from a value, if it does not take it as a text. The usual value tells what it is.
fn taken(key: &str, usual: &str, value: &str) -> Option<String> {
    let is_in = |keys: &[&str]| keys.iter().any(|it| it.eq_ignore_ascii_case(key));
    let is_number = usual.parse::<f64>().is_ok() || is_in(&DEPENDENT);
    if is_in(&WHOLE) {
        Some(whole(value).to_string())
    } else if is_in(&WHOLE_LISTS) {
        Some(list(value, |part| whole(part).to_string()))
    } else if is_in(&LISTS) {
        Some(list(value, |part| written(number(part))))
    } else if is_number {
        Some(written(number(value)))
    } else if ["true", "false"].contains(&usual) || is_in(&FLAGS) {
        Some(flag(value).to_string())
    } else if usual.starts_with(AXES[0]) {
        Some(vector(value))
    } else {
        usual.contains(',').then(|| spread(value))
    }
}

/// Replaces the values in some lines by what the game takes from them.
fn settle(lines: &mut [Line], usual: &Settings) {
    for line in lines {
        if let Line::Pair { key, value } = line
            && let Some(taken) = taken(key, usual.text(key), value)
        {
            *value = taken.into();
        }
    }
}

/// Returns a scenario with the values that the game takes from its settings.
pub(crate) fn plain<'a>(document: &Document<'a>) -> Document<'a> {
    let mut document = document.clone();
    settle(&mut document.top, &header::plain(&[]));
    for section in &mut document.sections {
        if let Some(kind) = kinds::named(&section.name) {
            settle(&mut section.lines, &kind.plain(None));
        }
    }
    document
}

/// Returns the first section of a kind that has a name, in any case (0x14115ca70). Without a name, the game finds none, not even one that has
/// none either (0x141169d50, 0x14116c430 and 0x141168690).
pub(crate) fn section<'a>(
    profiles: &Profiles<'a>,
    kind: &Kind,
    name: &str,
) -> Option<&'a Section<'a>> {
    (!name.is_empty())
        .then(|| same(profiles, kind, name))
        .flatten()
}

/// Returns the first section of a kind that has a name, also if that is empty and the section has none either. The game finds the profile of a character like that (0x1411eed50).
fn same<'a>(profiles: &Profiles<'a>, kind: &Kind, name: &str) -> Option<&'a Section<'a>> {
    let mut sections = profiles
        .sections
        .iter()
        .filter(|section| section.name == kind.name);
    sections.find(|section| section_name(section).eq_ignore_ascii_case(name))
}

/// Reads the profile of the character that has a name, or the first one without any if the name is empty (0x14106f7a0).
pub(crate) fn character<'a>(profiles: &Profiles<'a>, name: &str) -> Option<Settings<'a>> {
    same(profiles, &CHARACTER, name).map(|section| CHARACTER.plain(Some(section)))
}

/// Reads the first profile of a kind that has a name, if the scenario has one.
pub(crate) fn find<'a>(
    profiles: &Profiles<'a>,
    kind: &'static Kind,
    name: &str,
) -> Option<Settings<'a>> {
    section(profiles, kind, name).map(|section| kind.plain(Some(section)))
}

#[cfg(test)]
mod tests;
