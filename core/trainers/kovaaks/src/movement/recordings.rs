//! Movement profiles that play a recording (docs/porting-followup.md, C-087).

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::file::format::{Document, Line, Section};
use crate::file::kinds::{BOT, DODGE};
use crate::file::names::weighted;
use crate::file::profiles::Profiles;
use crate::file::recordings::{EXTENSION, Recording, Step, read};
use crate::file::text::parse_vector;
use contracts::problem::Problem;
use contracts::scenario::profiles::{self, Half, Movement, Pattern, recorded_swing};
use contracts::scenario::{Scenario, Sourced};
use contracts::trainer::{FileName, FindFile};
use support::settings::Settings;

/// Reason for recordings that are not there.
const MISSING: &str =
    "the file with the recorded movement is missing; it belongs next to the scenario";

/// Reason for recordings that cannot be read.
const DAMAGED: &str = "the file with the recorded movement is damaged";

/// Reason for a character that plays a recording, as its table has it. It goes away if that is converted.
const RECORDED: &str = "recorded movement is not converted yet";

/// Reason for a recording that starts when a character appears, and has more than directions.
const ONLY_WAYS: &str = "only the directions of the recording are converted, but not its view, its shots, its abilities, jumping and \
     crouching";

/// The same for a player, who also jumps.
const WAYS_AND_JUMPS: &str = "only the directions of the recording and how often it jumps are converted, but not its view, its shots, its abilities and \
     crouching";

/// Reason for a recording that starts when a character appears, and ends.
const ONCE: &str = "the recording plays again and again, but only once in the source";

/// What a recording can take over besides the movement.
const OTHERS: [&str; 3] = [
    "PlaybackOptions.OverrideRotation",
    "PlaybackOptions.OverrideAbilities",
    "PlaybackOptions.OverrideWeapons",
];

/// Settings of a movement profile whose recording presses nothing. While it plays, the bot has no direction
/// of its own, keeps no distance, and neither jumps nor crouches by chance.
const STILL: [(&str, &str); 10] = [
    ("PlaybackProfile", ""),
    ("ToggleLeftRight", "false"),
    ("ToggleForwardBack", "false"),
    ("MinTargetDistance", "0.0"),
    ("MaxTargetDistance", "100000.0"),
    ("CounterStrafeOnCollision", "false"),
    ("BlockedMovementPercent", "0.0"),
    ("JumpFrequency", "0.0"),
    ("CrouchInAirFrequency", "0.0"),
    ("CrouchOnGroundFrequency", "0.0"),
];

/// A file with recordings that does not help, and the reason for that.
pub(crate) type Lost = (String, &'static str);

/// Changes each movement profile whose recording presses nothing into one without directions. Tells which
/// file is missing or damaged, if a profile needs it.
pub(crate) fn settle(document: &mut Document, name: &str, find_file: FindFile) -> Option<Lost> {
    let able = of_able_bots(&document.sections);
    let sections = document.sections.iter_mut();
    let mut users: Vec<_> = sections.filter(|section| plays(section)).collect();
    if users.is_empty() {
        return None;
    }
    match find(name, find_file) {
        Ok(recordings) => {
            let still = users
                .iter_mut()
                .filter(|it| is_still(it, &recordings, &able));
            still.for_each(|section| stop(section));
            None
        }
        Err(reason) => Some((format!("{name}.{EXTENSION}"), reason)),
    }
}

/// Tells whether a section is a movement profile that plays a recording.
fn plays(section: &Section) -> bool {
    section.name == DODGE.name && !DODGE.read(Some(section)).text("PlaybackProfile").is_empty()
}

/// Returns the names of the movement profiles of all bots that have an ability, which a recording could use.
fn of_able_bots(sections: &[Section]) -> Vec<String> {
    let profiles = Profiles::new(sections);
    let bots = sections.iter().filter(|section| section.name == BOT.name);
    let bots = bots.map(|bot| BOT.read(Some(bot)));
    let is_able = |bot: &Settings| {
        let body = profiles.character(bot.text("CharacterProfile"));
        let mut names = body.text("AbilityProfileNames").chars();
        names.any(|letter| !matches!(letter, ';' | ' '))
    };
    let dodges = bots.filter(is_able).flat_map(|bot| {
        let entries = weighted(&bot, "DodgeProfileNames", "DodgeProfileWeights");
        let names = entries.into_iter().map(|(name, _)| name.to_lowercase());
        names.collect::<Vec<_>>()
    });
    dodges.collect()
}

/// A recording that moves a character from the moment it appears.
struct Played {
    /// Its name.
    name: String,
    /// What it does again and again.
    recording: profiles::Recording,
    /// For how long somebody who plays it stands before each jump, if it has jumps.
    stands: Option<f64>,
    /// What it has that is not converted.
    caveats: Vec<&'static str>,
}

impl Played {
    /// Returns the recording that a character plays when it appears, if that moves it, or why it does not help.
    fn find(
        (character, movement): (&Settings, &Movement),
        name: &str,
        find_file: FindFile,
    ) -> Result<Option<Self>, &'static str> {
        let wanted = character.text("PlaybackOnSpawn");
        if wanted.is_empty() || !takes_over(character) {
            return Ok(None);
        }
        let recordings = find(name, find_file)?;
        let mut recordings = recordings.iter();
        let found = recordings.find(|it| it.name.eq_ignore_ascii_case(wanted));
        Ok(found.and_then(|found| {
            let played = Self::new(character, found)?;
            Some(Self {
                stands: stands(found, movement),
                ..played
            })
        }))
    }

    /// Returns what a recording does to a character, if it moves it at all.
    fn new(character: &Settings, found: &Recording) -> Option<Self> {
        let steps = directions(found);
        let run = steps.len();
        let keys = |it: &Step| it.jumps || it.crouches;
        let more = OTHERS.iter().any(|key| character.flag(key)) || found.steps.iter().any(keys);
        let once = !character.flag("PlaybackOptions.LoopUponCompletion");
        let caveats = [(more, ONLY_WAYS), (once, ONCE)].into_iter();
        let caveats = caveats.filter_map(|(is_so, reason)| is_so.then_some(reason));
        (run > 0).then(|| Self {
            name: found.name.clone(),
            recording: profiles::Recording { steps, run },
            stands: None,
            caveats: caveats.collect(),
        })
    }

    /// Returns the movement pattern of a bot that does nothing but play it.
    fn into_pattern(self, file: String) -> Sourced<Pattern> {
        let steps = &self.recording.steps;
        Sourced {
            value: Pattern {
                name: self.name,
                weight: 1.0,
                sideways: recorded_swing(steps, |step| step.sideways),
                forward: recorded_swing(steps, |step| step.forward),
                recording: Some(self.recording),
                ..Pattern::default()
            },
            sources: vec![file],
            caveats: self.caveats,
        }
    }

    /// Returns how it moves the player.
    fn into_possession(mut self, file: String) -> Sourced<profiles::Possession> {
        if self.stands.is_some() {
            let ways = self.caveats.iter_mut().filter(|it| **it == ONLY_WAYS);
            ways.for_each(|caveat| *caveat = WAYS_AND_JUMPS);
        }
        Sourced {
            value: profiles::Possession {
                name: self.name,
                recording: self.recording,
                turns: false,
                stands: self.stands,
                whims: None,
            },
            sources: vec![file],
            caveats: self.caveats,
        }
    }
}

/// Lets recordings move the player and the bots whose characters play one when they appear (docs/porting-followup.md,
/// C-087 and C-094). Returns the file if it does not help.
pub(crate) fn possess(
    scenario: &mut Scenario,
    document: &Document,
    name: &str,
    find_file: FindFile,
) -> Option<Lost> {
    let profiles = Profiles::new(&document.sections);
    let file = format!("{name}.{EXTENSION}");
    let mut lost = None;
    let mut played = |character: &str, movement: &Movement| {
        let character = profiles.character(character);
        let found = Played::find((&character, movement), name, find_file);
        found.unwrap_or_else(|reason| {
            lost = Some((file.clone(), reason));
            None
        })
    };
    if let Some(player) = &mut scenario.player
        && let Some(found) = played(&scenario.character.value, &player.value.character.movement)
    {
        player.caveats.retain(|reason| *reason != RECORDED);
        player.value.possession = Some(found.into_possession(file.clone()));
    }
    if let Some(player) = &mut scenario.player {
        let character = profiles.character(&scenario.character.value);
        player.value.above = above(&character, name, find_file);
        if player.value.above.is_some() {
            player.caveats.retain(|reason| *reason != RECORDED);
        }
    }
    let bots = scenario.bots.value.kinds.iter_mut();
    for bot in bots.filter_map(|kind| kind.profile.as_mut()) {
        let character = &bot.value.character;
        if let Some(found) = played(&character.name, &character.movement) {
            bot.caveats.retain(|reason| *reason != RECORDED);
            bot.value.patterns = vec![found.into_pattern(file.clone())];
        }
    }
    lost
}

/// Returns how far above the eyes the camera of a character is and how far up it looks, if it is at the end of an arm behind them and a recording lets them look straight down all the time (docs/porting-followup.md, C-118). It can have that angle as 270° too.
fn above(character: &Settings, name: &str, find_file: FindFile) -> Option<[f64; 2]> {
    let is_behind = character.flag("ThirdPersonCamera")
        && character.flag("PlaybackOptions.OverrideRotation")
        && parse_vector(character.text("TPSOffset")).length() == 0.0;
    let wanted = character.text("PlaybackOnSpawn");
    if !is_behind || wanted.is_empty() {
        return None;
    }
    let recordings = find(name, find_file).ok()?;
    let mut recordings = recordings.iter();
    let found = recordings.find(|it| it.name.eq_ignore_ascii_case(wanted))?;
    let up = |step: &Step| (f64::from(step.view[0]) + 180.0).rem_euclid(360.0) - 180.0;
    let looks_down = |step: &Step| up(step) <= KOVAAKS.movement_recordings.down;
    let mut steps = found.steps.iter().skip(1).peekable();
    let first = up(steps.peek()?);
    let arm = character.number("TPSArmLength")?;
    (steps.all(looks_down) && arm > 0.0).then_some([arm, first])
}

/// Tells whether the recording of a profile presses the keys for the movement.
fn takes_over(profile: &Settings) -> bool {
    profile.text("PlaybackOptions.PlaybackMode") == "Input"
        && profile.flag("PlaybackOptions.OverrideMovement")
}

/// Returns the directions of a recording, each until the next step. The last step only tells where it ends.
fn directions(recording: &Recording) -> Vec<profiles::Step> {
    let ends = recording.steps.iter().skip(1);
    let steps = recording.steps.iter().zip(ends);
    let steps = steps.map(|(step, end)| profiles::Step {
        sideways: half(-step.right),
        forward: half(step.forward),
        time: f64::from(end.time - step.time),
    });
    steps.filter(|step| step.time > 0.0).collect()
}

/// Returns for how many seconds a character with some movement stands on average before each jump while it plays a recording, if it jumps at all. Each jump takes as long as a mean one, and the key counts by the rules of the game
/// (docs/porting-followup.md, C-011).
fn stands(recording: &Recording, movement: &Movement) -> Option<f64> {
    let flight = 2.0 * movement.jump_speed.mean() / movement.gravity;
    let remembers = movement.jump_key.is_some_and(|key| key.remembers);
    let (mut lands, mut waits, mut jumps) = (0.0, 0.0, 0_u32);
    let (mut was_held, mut is_new) = (false, false);
    for step in &recording.steps {
        let time = f64::from(step.time);
        let is_down = step.jumps && !was_held;
        is_new = step.jumps && (is_new || is_down && (remembers || time >= lands));
        was_held = step.jumps;
        if time >= lands && step.jumps && (is_new || movement.keeps_jumping) {
            waits += time - lands;
            jumps += 1;
            lands = time + flight;
            is_new = false;
        }
    }
    (jumps > 0 && flight > 0.0 && flight.is_finite()).then(|| waits / f64::from(jumps))
}

/// Returns the half of a movement to which a key leads, if it is held.
fn half(way: f32) -> Option<Half> {
    if way > 0.0 {
        Some(Half::There)
    } else {
        (way < 0.0).then_some(Half::Back)
    }
}

/// Returns the recording that takes over the movement of a profile, if one does.
fn recording_of<'a>(profile: &Settings, recordings: &'a [Recording]) -> Option<&'a Recording> {
    let name = profile.text("PlaybackProfile");
    let mut recordings = recordings.iter();
    let found = recordings.find(|it| it.name.eq_ignore_ascii_case(name));
    found.filter(|_| takes_over(profile))
}

/// Finds and reads the recordings of a scenario, or says why that does not work.
pub(crate) fn find(name: &str, find_file: FindFile) -> Result<Vec<Recording>, &'static str> {
    let name = FileName::new(name, EXTENSION).ok_or(MISSING)?;
    let file = find_file(&name).ok_or(MISSING)?;
    read(&file).map_err(|_| DAMAGED)
}

/// Reads the recordings next to a scenario as the game does when it loads one. Without such a file, there are none, and a damaged one keeps the
/// scenario from loading (0x14116a9b0).
pub(crate) fn beside(name: &str, find_file: FindFile) -> Result<Vec<Recording>, Problem> {
    let file = FileName::new(name, EXTENSION).and_then(|name| find_file(&name));
    let recordings = file.map_or(Ok(Vec::new()), |file| read(&file));
    recordings.map_err(|problem| Problem {
        message: format!(
            "the game does not load a scenario with a damaged .bin file: {}",
            problem.message
        ),
        ..problem
    })
}

/// Tells whether a bot stands still for as long as it has a movement profile, because the recording of that
/// takes over its movement and presses nothing. A key for an ability only counts if a bot with this profile has one.
fn is_still(section: &Section, recordings: &[Recording], able: &[String]) -> bool {
    let profile = DODGE.read(Some(section));
    let can_act = able.contains(&profile.text("Name").to_lowercase());
    let is_idle = |it: &Recording| {
        let acts = can_act && it.steps.iter().any(|step| step.acts);
        presses_nothing(it) && !acts && lasts(it, &profile)
    };
    recording_of(&profile, recordings).is_some_and(is_idle)
}

/// Tells whether a recording has neither a direction nor a jump.
fn presses_nothing(recording: &Recording) -> bool {
    let is_idle =
        |step: &Step| step.forward == 0.0 && step.right == 0.0 && !step.jumps && !step.crouches;
    recording.steps.iter().all(is_idle)
}

/// Tells whether a recording plays until the bot takes another profile.
fn lasts(recording: &Recording, profile: &Settings) -> bool {
    let time = profile.signed("MaxProfileChangeTime");
    let end = recording
        .steps
        .last()
        .map_or(0.0, |step| f64::from(step.time));
    profile.flag("PlaybackOptions.LoopUponCompletion") || time > 0.0 && time <= end
}

/// Lets a bot stand still with a movement profile.
fn stop(section: &mut Section) {
    let is_known = |line: &Line| match line {
        Line::Pair { key, .. } => STILL
            .iter()
            .any(|(known, _)| key.eq_ignore_ascii_case(known)),
        Line::Other(_) => false,
    };
    section.lines.retain(|line| !is_known(line));
    let lines = STILL.map(|(key, value)| Line::Pair {
        key: key.into(),
        value: value.into(),
    });
    section.lines.extend(lines);
}
