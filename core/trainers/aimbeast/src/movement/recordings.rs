//! Reads a movement profile that repeats what a person did.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::file::files::Profile;
use crate::file::format::{FString, Value};
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Half, Pattern, Recording, Step, recorded_swing};
use simulation::zones::takes::{LISTS, List, Takes};

/// Reason for a bot that repeats the movement of a player.
pub(crate) const RECORDED: &str = "the game plays short parts of the recorded movement in a random order, so it becomes a random one with similar times";

/// Reads a movement profile that repeats what a person did, and how long each direction lasts in it, unless
/// that is no usable time.
pub(crate) fn read(profile: &Profile) -> Sourced<Pattern> {
    let actions = match profile.value("A_Idle_Actions") {
        Some(Value::Strs(actions)) => actions.iter().map(FString::to_string).collect(),
        _ => Vec::new(),
    };
    let starts = match profile.value("A_Idle_Times") {
        Some(Value::Floats(starts)) => starts.as_slice(),
        _ => &[],
    };
    let steps = starts.windows(2).map(|pair| f64::from(pair[1] - pair[0]));
    let is_usable = |time: f64| time > 0.0 && time.is_finite();
    let steps = steps.map(|time| if is_usable(time) { time } else { 0.0 });
    let steps = actions.iter().zip(steps).map(|(action, time)| Step {
        sideways: half(action, ["Left", "Right"]),
        forward: half(action, ["Forward", "Back"]),
        time,
    });
    let steps: Vec<_> = steps.collect();
    let pattern = Pattern {
        sideways: recorded_swing(&steps, |step| step.sideways),
        forward: recorded_swing(&steps, |step| step.forward),
        recording: recording(&steps, actions.len()),
        ..Pattern::default()
    };
    let is_random = pattern.recording.is_none();
    let mut caveats = Vec::from_iter(is_random.then_some(RECORDED));
    let happens = |key| matches!(profile.value(key), Some(Value::Float(chance)) if *chance > 0.0);
    if ["JumpChance", "CrouchChance", "IdleChance"]
        .into_iter()
        .any(happens)
    {
        caveats.push("it does not jump, crouch or stop by chance yet");
    }
    profile.sourced(pattern, caveats)
}

/// The names of the lists, in the order of [`Takes::lists`].
const NAMES: [&str; LISTS] = [
    "Idle",
    "Right",
    "Left",
    "Forward",
    "Backwards",
    "Right_Forward",
    "Left_Forward",
    "Right_Backwards",
    "Left_Backwards",
];

/// Tells whether the lists for the directions of the player count.
pub(crate) fn is_led(profile: &Profile) -> bool {
    matches!(profile.value("A_Left_Times"), Some(Value::Floats(times)) if times.len() > 1)
}

/// Reads everything that a person recorded, for a scenario that is played (`UpdateMovementTDS` in `AB_M_BOT`). The lists for the
/// directions of the player count if that for the left has more than one step. All others are there too, because a step of the last recording can go on in one of them.
pub(crate) fn takes(profile: &Profile) -> Takes {
    Takes {
        lists: NAMES.map(|name| list(profile, name)),
        is_led: is_led(profile),
        run: AIMBEAST.movement_recordings.run,
    }
}

/// Reads a list of steps, with one for each action and each time. A time that is missing counts as 0, so the last step has no time, and neither has an action behind
/// all times (21307 to 21467 in `AB_M_BOT`, 15468 to 15628 in `AB_C_Trainer`).
fn list(profile: &Profile, name: &str) -> List {
    let times = match profile.value(&format!("A_{name}_Times")) {
        Some(Value::Floats(times)) => times.as_slice(),
        _ => &[],
    };
    let actions = match profile.value(&format!("A_{name}_Actions")) {
        Some(Value::Strs(actions)) => actions.as_slice(),
        _ => &[],
    };
    let time = |number: usize| times.get(number).copied().unwrap_or_default();
    let steps = (0..times.len().max(actions.len())).map(|number| {
        let [sideways, forward] = ways(&actions.get(number)?.to_string())?;
        Some(Step {
            sideways,
            forward,
            time: f64::from(time(number + 1) - time(number)),
        })
    });
    List {
        steps: steps.collect(),
        times: times.len(),
    }
}

/// Returns where an action leads to the sides and ahead or back, if the game knows it.
fn ways(action: &str) -> Option<[Option<Half>; 2]> {
    let [left, right] = [Some(Half::There), Some(Half::Back)];
    let [ahead, back] = [left, right];
    let ways = match action.to_ascii_lowercase().as_str() {
        "idle" => [None, None],
        "forward" => [None, ahead],
        "back" => [None, back],
        "right" => [right, None],
        "left" => [left, None],
        "forward right" => [right, ahead],
        "forward left" => [left, ahead],
        "back right" => [right, back],
        "back left" => [left, back],
        _ => return None,
    };
    Some(ways)
}

/// Returns the steps that the game can play, if each takes some time. It never plays the last one of all
/// (docs/porting-followup.md, C-069).
fn recording(steps: &[Step], count: usize) -> Option<Recording> {
    let steps = steps.get(..count.saturating_sub(1))?;
    let is_usable =
        steps.len() >= AIMBEAST.movement_recordings.run && steps.iter().all(|step| step.time > 0.0);
    is_usable.then(|| Recording {
        steps: steps.to_vec(),
        run: AIMBEAST.movement_recordings.run,
    })
}

/// Returns which of two opposite directions a step has, if it has one.
fn half(action: &str, [there, back]: [&str; 2]) -> Option<Half> {
    if action.contains(there) {
        Some(Half::There)
    } else {
        action.contains(back).then_some(Half::Back)
    }
}
