//! Reads a movement profile that repeats what a person did.

#[cfg(test)]
mod tests;

use crate::file::files::Profile;
use crate::file::format::{FString, Value};
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Half, Pattern, Recording, Step, recorded_swing};

/// Reason for a bot that repeats the movement of a player.
pub(crate) const RECORDED: &str = "the game plays short parts of the recorded movement in a random order, so it becomes a random one with similar times";

/// Number of steps that the game plays in a row from a random place.
pub(crate) const RUN: usize = 6;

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

/// Returns the steps that the game can play, if each takes some time. It never plays the last one of all
/// (docs/porting-followup.md, C-069).
fn recording(steps: &[Step], count: usize) -> Option<Recording> {
    let steps = steps.get(..count.saturating_sub(1))?;
    let is_usable = steps.len() >= RUN && steps.iter().all(|step| step.time > 0.0);
    is_usable.then(|| Recording {
        steps: steps.to_vec(),
        run: RUN,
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
