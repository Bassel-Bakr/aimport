//! Reads a movement profile that repeats what a person did.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::file::files::Profile;
use crate::file::format::{FString, Value};
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Half, Pattern, Recording, Step, recorded_swing};
use simulation::zones::takes::{List, Takes};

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

/// The names of the lists for the directions of the player, in the order of [`Takes::led`].
const LED: [&str; 8] = [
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
/// directions of the player count if that for the left has more than one step.
pub(crate) fn takes(profile: &Profile) -> Takes {
    Takes {
        usual: list(profile, "Idle"),
        led: is_led(profile).then(|| LED.map(|name| list(profile, name))),
        run: AIMBEAST.movement_recordings.run,
    }
}

/// Reads a list of steps. What is missing in it counts as 0, so the last step has no time.
fn list(profile: &Profile, name: &str) -> List {
    let Some(Value::Floats(times)) = profile.value(&format!("A_{name}_Times")) else {
        return List::default();
    };
    let actions = match profile.value(&format!("A_{name}_Actions")) {
        Some(Value::Strs(actions)) => actions.as_slice(),
        _ => &[],
    };
    let ends = times.iter().skip(1).copied().chain([0.0]);
    let steps = times.iter().zip(ends).enumerate();
    let steps = steps.map(|(number, (start, end))| {
        let [sideways, forward] = ways(&actions.get(number)?.to_string())?;
        Some(Step {
            sideways,
            forward,
            time: f64::from(end - start),
        })
    });
    steps.collect()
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
