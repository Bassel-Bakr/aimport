//! Reads how long a run is, and how a scenario changes its bots by how well the player does (0x1411e9170, 0x140d28cd0 and 0x140d29350,
//! docs/porting-followup.md, C-107).

use super::controller::parts;
use super::worth;
use crate::file::format::{Document, decode_text};
use crate::file::kinds::{BOT, CHARACTER, ROTATION};
use crate::file::profiles::{Profiles, section_name};
use crate::file::{header, paces};
use simulation::arena::adapting::{Adapting, Dial, Measure, Whose};
use simulation::arena::role::Limits;
use support::settings::Settings;

/// The choices of `PerformanceMetricType`.
const MEASURES: [(&str, Measure); 3] = [
    ("Accuracy", Measure::Accuracy),
    ("DamageEfficiency", Measure::Damage),
    ("KillsPerSecond", Measure::Kills),
];

/// The choices of `TimeDilationType`.
const TIMES: [(&str, Whose); 2] = [
    ("TargetDilation", Whose::Bots),
    ("WorldDilation", Whose::Everybody),
];

/// By what a scenario of a kind (`AimTypeTag`) tells how well the player does, if it does not say it.
const KINDS: [(&str, Measure); 3] = [
    ("Tracking", Measure::Accuracy),
    ("Clicking", Measure::Kills),
    ("Target Switching", Measure::Kills),
];

/// Returns the choice with a name, whatever its case is.
fn named<T: Copy>(choices: &[(&str, T)], name: &str) -> Option<T> {
    let found = choices
        .iter()
        .find(|(choice, _)| choice.eq_ignore_ascii_case(name));
    found.map(|(_, choice)| *choice)
}

/// Returns by what a scenario tells how well the player does. A name that is none tells nothing (0x140d29350).
fn measure(top: &Settings) -> Measure {
    if let Some(name) = top.get("PerformanceMetricType") {
        return named(&MEASURES, name).unwrap_or(Measure::Nothing);
    }
    let usual = if top.flag("ScoreMultAccuracy") {
        Measure::Kills
    } else if top.flag("ScoreMultDamageEfficiency") {
        Measure::Damage
    } else {
        Measure::Accuracy
    };
    named(&KINDS, top.text("AimTypeTag")).unwrap_or(usual)
}

/// Returns the names of the characters of all bots in the file. The game also takes the names in rotations as such. Of names that only differ
/// in case, it keeps the last one (0x1411a16c0 and 0x1407ba990).
fn bodies<'a>(profiles: &Profiles<'a>) -> Vec<&'a str> {
    let of_kind = |name: &'static str| {
        profiles
            .sections
            .iter()
            .filter(move |section| section.name == name)
    };
    let bots = of_kind(BOT.name).map(|it| BOT.plain(Some(it)).text("CharacterProfile"));
    let rotations =
        of_kind(ROTATION.name).flat_map(|it| parts(ROTATION.plain(Some(it)).text("ProfileNames")));
    let mut names: Vec<&str> = Vec::new();
    for name in bots.chain(rotations) {
        match names
            .iter_mut()
            .find(|known| known.eq_ignore_ascii_case(name))
        {
            Some(known) => *known = name,
            None => names.push(name),
        }
    }
    names
}

/// Tells whether bots keep their height. If a scenario does not say it, they do if the bodies of all bots in the file are cylinders. Only the
/// first character whose name is the same to the letter counts for that (0x140d2aee0).
fn keeps_height(top: &Settings, profiles: &Profiles) -> bool {
    if top.get("IsHeightLocked").is_some() {
        return top.flag("IsHeightLocked");
    }
    let is_upright = |name: &str| {
        let mut bodies = profiles
            .sections
            .iter()
            .filter(|section| section.name == CHARACTER.name);
        let body = bodies.find(|body| section_name(body) == name);
        body.is_none_or(|body| {
            let body = CHARACTER.plain(Some(body));
            let shape = body.text("MainBBType");
            !["Spheroid", "Cuboid"]
                .iter()
                .any(|other| shape.eq_ignore_ascii_case(other))
        })
    };
    bodies(profiles).into_iter().all(is_upright)
}

/// Returns the text of a scenario whose bots have their size and the speed of their time by their own settings, with both factors, if they had them by settings for all of them.
pub(crate) fn settled(file: &[u8]) -> Option<(Vec<u8>, [f64; 2])> {
    let (_, text) = decode_text(file).ok()?;
    let document = Document::parse(&text).ok()?;
    let upright = keeps_height(&header::read(&document), &Profiles::new(&document.sections));
    let factors = paces::factors(file, upright)?;
    Some((
        paces::settled(file, factors)?,
        [factors.width, factors.pace],
    ))
}

/// Reads how a scenario changes its bots.
fn adapting(top: &Settings, profiles: &Profiles) -> Adapting {
    let number = |key: &str| top.signed(key);
    let dial = |switch, [base, least, most]: [&str; 3]| Dial {
        is_active: top.flag(switch),
        base: number(base),
        least: number(least),
        most: number(most),
    };
    let size = [
        "TargetSizeBaseMultiplier",
        "MinTargetSizeMultiplier",
        "MaxTargetSizeMultiplier",
    ];
    let pace = [
        "TimeDilationBaseMultiplier",
        "MinTargetSpeedMultiplier",
        "MaxTargetSpeedMultiplier",
    ];
    let whose = top
        .get("TimeDilationType")
        .map(|name| named(&TIMES, name).unwrap_or(Whose::Nobody));
    Adapting {
        size: dial("IsTargetSizeActive", size),
        pace: dial("IsTimeDilationActive", pace),
        keeps_height: keeps_height(top, profiles),
        whose: whose.unwrap_or_default(),
        measure: measure(top),
        goal: number("PerformanceTarget"),
        margin: number("PerformanceThreshold"),
        rate: number("AdjustmentRate"),
        interval: number("AdjustmentInterval"),
    }
}

/// Reads what ends a run, and how fast it goes. Its time is written in seconds of the game (0x1411e9170, 0x1411f1fb0 and 0x1411f2030).
pub(super) fn limits(top: &Settings, profiles: &Profiles) -> Limits {
    let number = |key: &str| top.signed(key);
    let (time, speed) = (number("Timelimit"), number("Timescale"));
    Limits {
        damage: number("EndChallengeAfterDamage"),
        kills: number("EndChallengeAfterKills").ceil() as u32,
        time: if speed == 0.0 { time } else { time / speed }.max(0.0),
        refill: number("TimeRefilledByKill"),
        spare: number("OvershotProtectionTimer"),
        speed,
        adapting: adapting(top, profiles),
        worth: worth::worth(top),
    }
}
