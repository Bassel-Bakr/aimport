//! Reads a movement profile that repeats what a person did.

use crate::file::files::Profile;
use crate::file::format::FString;
use crate::file::format::Value;
use contracts::model::Sourced;
use contracts::model::profiles::Pattern;
use contracts::model::profiles::Range;
use contracts::model::profiles::Swing;

/// Reason for a bot that repeats the movement of a player.
pub(crate) const RECORDED: &str = "the game plays short parts of the recorded movement in a random order, so it becomes a random one with similar times";

/// Reads a movement profile that repeats what a person did. Only how long each
/// direction lasts is kept, unless that is no usable time.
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
    let steps: Vec<_> = actions.iter().map(String::as_str).zip(steps).collect();
    let pattern = Pattern {
        sideways: recorded_swing(&steps, ["Left", "Right"]),
        forward: recorded_swing(&steps, ["Forward", "Back"]),
        ..Pattern::default()
    };
    let mut caveats = vec![RECORDED];
    let happens = |key| matches!(profile.value(key), Some(Value::Float(chance)) if *chance > 0.0);
    if ["JumpChance", "CrouchChance", "IdleChance"]
        .into_iter()
        .any(happens)
    {
        caveats.push("the bot does not jump, crouch or stop by chance yet");
    }
    profile.sourced(pattern, caveats)
}

/// Returns how long a recorded movement goes in one of two opposite directions,
/// if it does. Steps in the same direction count as one, and the time in neither
/// is a pause after each change.
fn recorded_swing(steps: &[(&str, f64)], directions: [&str; 2]) -> Option<Swing> {
    let mut times = [Vec::new(), Vec::new()];
    let mut idle = 0.0;
    let mut last = None;
    for (action, time) in steps {
        let direction = directions.iter().position(|name| action.contains(name));
        match direction {
            None => idle += time,
            Some(direction) if last == Some(direction) => {
                if let Some(longest) = times[direction].last_mut() {
                    *longest += time;
                }
            }
            Some(direction) => times[direction].push(*time),
        }
        last = direction;
    }
    let changes = times[0].len() + times[1].len();
    let [there, back] = times.map(|times| similar(&times));
    (changes > 0).then(|| Swing {
        there,
        back,
        pause: Range::new(0.0, 2.0 * idle / changes as f64),
    })
}

/// Returns the range with the same mean and deviation as some times.
fn similar(times: &[f64]) -> Range {
    let count = times.len().max(1) as f64;
    let mean = times.iter().sum::<f64>() / count;
    let squares = times.iter().map(|time| (time - mean).powi(2)).sum::<f64>();
    let half = (3.0 * squares / count).sqrt().min(mean);
    Range::new(mean - half, mean + half)
}
