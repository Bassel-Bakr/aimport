//! Movement profiles that play a recording (docs/porting-followup.md, C-087).

#[cfg(test)]
mod tests;

use crate::common::ability::is_along;
use crate::file::format::{Document, Line, Section};
use crate::file::kinds::{BOT, DASH, DODGE};
use crate::file::names::weighted;
use crate::file::profiles::{Profiles, show};
use crate::file::recordings::{EXTENSION, Recording, Step, read};
use contracts::scenario::profiles::{self, Bot, Half, Heading, Held, Pattern, recorded_swing};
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

/// Gives the movement patterns of a scenario their recordings, so that it can be played.
pub(crate) fn attach(
    scenario: &mut Scenario,
    document: &Document,
    name: &str,
    find_file: FindFile,
) {
    let sections = document.sections.iter().filter(|section| plays(section));
    let users: Vec<_> = sections.map(|section| DODGE.read(Some(section))).collect();
    if users.is_empty() {
        return;
    }
    let recordings = find(name, find_file).unwrap_or_default();
    let abilities = document.sections.iter();
    let abilities = abilities.filter(|it| it.name == DASH.name && is_along(&DASH.read(Some(it))));
    let along: Vec<_> = abilities.map(|it| show(DASH.name, it)).collect();
    let bots = scenario.bots.value.kinds.iter_mut();
    for bot in bots.filter_map(|kind| kind.profile.as_mut()) {
        let patterns = bot.value.patterns.iter_mut();
        patterns.for_each(|it| give(&mut it.value, &users, &recordings));
        if bot
            .value
            .patterns
            .iter()
            .any(|it| it.value.recording.is_some())
        {
            follow_keys(&mut bot.value, &along);
        }
    }
}

/// A recording that moves a character from the moment it appears.
struct Played {
    /// Its name.
    name: String,
    /// What it does again and again.
    recording: profiles::Recording,
    /// What it has that is not converted.
    caveats: Vec<&'static str>,
}

impl Played {
    /// Returns the recording that a character plays when it appears, if that moves it, or why it does not help.
    fn find(
        character: &Settings,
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
        Ok(found.and_then(|found| Self::new(character, found)))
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
    fn into_possession(self, file: String) -> Sourced<profiles::Possession> {
        Sourced {
            value: profiles::Possession {
                name: self.name,
                recording: self.recording,
                turns: false,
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
    let mut played = |character: &str| {
        let character = profiles.character(character);
        let found = Played::find(&character, name, find_file);
        found.unwrap_or_else(|reason| {
            lost = Some((file.clone(), reason));
            None
        })
    };
    if let Some(player) = &mut scenario.player
        && let Some(found) = played(&scenario.character.value)
    {
        player.caveats.retain(|reason| *reason != RECORDED);
        player.value.possession = Some(found.into_possession(file.clone()));
    }
    let bots = scenario.bots.value.kinds.iter_mut();
    for bot in bots.filter_map(|kind| kind.profile.as_mut()) {
        if let Some(found) = played(&bot.value.character.name) {
            bot.caveats.retain(|reason| *reason != RECORDED);
            bot.value.patterns = vec![found.into_pattern(file.clone())];
        }
    }
    lost
}

/// Tells whether the recording of a profile presses the keys for the movement.
fn takes_over(profile: &Settings) -> bool {
    profile.text("PlaybackOptions.PlaybackMode") == "Input"
        && profile.flag("PlaybackOptions.OverrideMovement")
}

/// Gives a pattern its recording, if one of these profiles is its own and plays one.
fn give(pattern: &mut Pattern, users: &[Settings], recordings: &[Recording]) {
    let own = |user: &&Settings| user.text("Name").eq_ignore_ascii_case(&pattern.name);
    let user = users.iter().find(own);
    let found = user.and_then(|user| Some((user, recording_of(user, recordings)?)));
    if let Some((user, recording)) = found {
        repeat(pattern, user, recording);
    }
}

/// Lets the dash and the push of a bot follow the keys of its recordings, if they are of one of these abilities. The
/// game asks for the pressed keys, whether a profile or a recording presses them.
fn follow_keys(bot: &mut Bot, along: &[String]) {
    let is_along = |sources: &[String]| sources.iter().any(|source| along.contains(source));
    if let Some(dash) = bot.dash.as_mut().filter(|it| is_along(&it.sources)) {
        dash.value.heading = Heading::Moving;
    }
    let boost = bot.boost.as_mut().filter(|it| is_along(&it.sources));
    if let Some(push) = boost.and_then(|boost| boost.value.along.as_mut()) {
        push.heading = Heading::Moving;
    }
}

/// Lets a pattern repeat a recording. While that plays, the game ignores walls, hits and the distance, and the bot
/// neither jumps nor crouches by chance. Only keys that take turns go on.
fn repeat(pattern: &mut Pattern, profile: &Settings, recording: &Recording) {
    let steps = directions(recording);
    if steps.is_empty() {
        return;
    }
    let run = steps.len();
    let in_turns = profile.flag("AlterateJumpCrouchInput");
    pattern.recording = Some(profiles::Recording { steps, run });
    pattern.upward = pattern.upward.filter(|_| in_turns);
    pattern.jumps = pattern
        .jumps
        .filter(|jumps| matches!(jumps.held, Held::InTurns { .. }));
    pattern.distance = None;
    pattern.walls = None;
    pattern.reaction = None;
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
fn find(name: &str, find_file: FindFile) -> Result<Vec<Recording>, &'static str> {
    let name = FileName::new(name, EXTENSION).ok_or(MISSING)?;
    let file = find_file(&name).ok_or(MISSING)?;
    read(&file).map_err(|_| DAMAGED)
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
