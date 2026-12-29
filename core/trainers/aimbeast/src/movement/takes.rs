//! Saves movement as a recording that a bot repeats (docs/app.md).
//!
//! The game plays six steps from a random place, but never the last one of all (docs/porting-followup.md, C-069).
//! So there is one without a direction at the end.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::file::format::{FString, Value};
use crate::file::parts::{NamedValue, encode, number};
use crate::file::schema::RECORDING;

use contracts::Part;
use contracts::scenario::profiles::{Half, Possession, Recording};
use contracts::scene::Press;
use contracts::take::{Moves, Saved, Take};
use std::error::Error;

/// Name of a step without a direction.
const IDLE: &str = "Idle";

/// Version of the newest known recordings.
const VERSION: f64 = 1.0;

/// Reason for a bot that presses the same keys somewhere else.
const FREE: &str = "the bot goes in the same directions, but its own speed and the walls decide where it gets, and it no longer \
     turns around at walls or keeps a distance";

/// Reason for the order of the steps.
const MIXED: &str = "the game plays 6 directions in a row from a random place of the recording, and then 6 from another one";

/// Reason for a player who stands still in a part of a recording.
const PAUSES: &str = "where the recording has no direction, Aimbeast moves the player away from the middle of the map";

/// Reason for a player whom a recording moves near walls.
const TURNS: &str =
    "nearer than 3 m to a wall beside or behind the player, the next direction leads away from it";

/// Reason for a player whom a recording moves, and who could jump.
const NO_JUMPS: &str = "the player cannot jump or crouch while the recording plays";

/// Reason for a player whom a recording moves, and who jumps.
const JUMPS: &str = "every 0.2 s, chance decides whether the player jumps, so the jumps come at other moments than in the recording, and all are equally high";

/// Reason for places, which no recording has.
const PLACES: &str = "a recording of this game only has directions, but no places";

/// Reason for keys that a recording has no place for.
const LEVEL: &str = "a recording of this game only has directions on the ground, so jumping, crouching and flying up and down are left out";

/// Numbers before the steps, which turn off what happens by chance.
const BEFORE: [&str; 4] = [
    "JumpChance",
    "CrouchChance",
    "CrouchMinTime",
    "CrouchMaxTime",
];

/// Numbers after the steps, which do the same.
const AFTER: [&str; 3] = ["IdleChance", "IdleMinTime", "IdleMaxTime"];

/// Other steps for each direction of the player. No known recording has any.
const TRACKS: [[&str; 2]; 8] = [
    ["A_Right_Times", "A_Right_Actions"],
    ["A_Left_Times", "A_Left_Actions"],
    ["A_Forward_Times", "A_Forward_Actions"],
    ["A_Backwards_Times", "A_Backwards_Actions"],
    ["A_Right_Forward_Times", "A_Right_Forward_Actions"],
    ["A_Left_Forward_Times", "A_Left_Forward_Actions"],
    ["A_Right_Backwards_Times", "A_Right_Backwards_Actions"],
    ["A_Left_Backwards_Times", "A_Left_Backwards_Actions"],
];

/// Returns the file of a movement, which only holds its directions.
pub(crate) fn save(take: &Take) -> Result<Saved, Box<dyn Error>> {
    let Moves::Keys(holds) = &take.moves else {
        return Err(PLACES.into());
    };
    let is_level = |(press, _): &(Press, f64)| !press.jumps && !press.crouches;
    let level = (!holds.iter().all(is_level)).then_some(LEVEL);
    let steps = enough(steps(holds));
    let part = Part {
        name: take.name.clone(),
        extension: RECORDING.extension,
        content: encode(&RECORDING, records(&steps))?,
    };
    Ok(Saved {
        parts: vec![part],
        losses: [FREE, MIXED].into_iter().chain(level).collect(),
    })
}

/// Returns the records of the recording that moves a player, and what the game does otherwise with it. It plays one
/// of its own just like the source did (docs/porting-followup.md, C-094). The player's own keys do nothing meanwhile, so
/// a player who can jump no longer does.
pub(crate) fn possession(
    possession: &Possession,
    can_jump: bool,
) -> (Vec<NamedValue>, Vec<&'static str>) {
    let (mut records, mixed) = profile(&possession.recording);
    if let Some(stands) = possession.stands {
        let numbers = &AIMBEAST.movement_recordings;
        let chance = numbers.jump_try / (stands + numbers.jump_try / 2.0);
        let jumps = records.iter_mut().filter(|(name, _)| *name == BEFORE[0]);
        jumps.for_each(|(_, value)| *value = number(chance.min(1.0)));
    }
    let jumps = possession.stands.is_some();
    let mut steps = possession.recording.steps.iter();
    let pauses = steps.any(|step| step.forward.is_none() && step.sideways.is_none());
    let reasons = [
        (!possession.turns, TURNS),
        (can_jump && !jumps, NO_JUMPS),
        (jumps, JUMPS),
        (pauses, PAUSES),
    ]
    .into_iter();
    let reasons = reasons.filter_map(|(is_so, reason)| is_so.then_some(reason));
    (records, mixed.into_iter().chain(reasons).collect())
}

/// Returns the records of a recording that a character repeats, and what the game does otherwise with it.
pub(crate) fn profile(recording: &Recording) -> (Vec<NamedValue>, Option<&'static str>) {
    let holds = recording.steps.iter().map(|step| {
        let press = Press {
            forward: step.forward,
            sideways: step.sideways,
            ..Press::default()
        };
        (press, step.time)
    });
    let is_own = recording.run == AIMBEAST.movement_recordings.run && recording.places() > 1;
    let steps = if is_own {
        holds.map(|(press, time)| (name(&press), time)).collect()
    } else {
        enough(steps(&Vec::from_iter(holds)))
    };
    let is_mixed = !is_own && steps.len() > AIMBEAST.movement_recordings.run;
    (records(&steps), is_mixed.then_some(MIXED))
}

/// Returns the name of each direction after another one, and for how many seconds it lasts.
fn steps(holds: &[(Press, f64)]) -> Vec<(&'static str, f64)> {
    let mut steps: Vec<(&str, f64)> = Vec::new();
    for (press, time) in holds {
        let name = name(press);
        match steps.last_mut().filter(|(last, _)| *last == name) {
            Some((_, whole)) => *whole += time,
            None => steps.push((name, *time)),
        }
    }
    steps
}

/// Splits the longest steps until there are as many as the game plays in a row. The bot goes on in the same
/// direction, so nobody sees that.
fn enough(mut steps: Vec<(&'static str, f64)>) -> Vec<(&'static str, f64)> {
    while !steps.is_empty() && steps.len() < AIMBEAST.movement_recordings.run {
        let each = steps.iter().enumerate();
        let longest = each.max_by(|(_, one), (_, other)| one.1.total_cmp(&other.1));
        let index = longest.map_or(0, |(index, _)| index);
        steps[index].1 /= 2.0;
        steps.insert(index, steps[index]);
    }
    steps
}

/// Returns the name of the direction that somebody holds.
fn name(press: &Press) -> &'static str {
    use Half::{Back, There};
    match (press.forward, press.sideways) {
        (None, None) => IDLE,
        (None, Some(There)) => "Left",
        (None, Some(Back)) => "Right",
        (Some(There), None) => "Forward",
        (Some(There), Some(There)) => "Forward Left",
        (Some(There), Some(Back)) => "Forward Right",
        (Some(Back), None) => "Back",
        (Some(Back), Some(There)) => "Back Left",
        (Some(Back), Some(Back)) => "Back Right",
    }
}

/// Returns the records of a file with some steps, and one at the end that is never played.
fn records(steps: &[(&'static str, f64)]) -> Vec<NamedValue> {
    let mut time = 0.0;
    let mut times = Vec::with_capacity(steps.len() + 1);
    let mut actions = Vec::with_capacity(steps.len() + 1);
    for (name, length) in steps.iter().chain([&(IDLE, 0.0)]) {
        times.push(time as f32);
        actions.push(FString::from(*name));
        time += length;
    }
    let off = |key| (key, number(0.0));
    let track = |[times, actions]: [&'static str; 2]| {
        [
            (times, Value::Floats(Vec::new())),
            (actions, Value::Strs(Vec::new())),
        ]
    };
    let mut records = Vec::from(BEFORE.map(off));
    records.extend([
        ("TotalTimeRecorded", number(time)),
        ("A_Idle_Times", Value::Floats(times)),
        ("A_Idle_Actions", Value::Strs(actions)),
    ]);
    records.extend(TRACKS.into_iter().flat_map(track));
    records.extend(AFTER.map(off));
    records.push(("GameVersion", number(VERSION)));
    records
}
