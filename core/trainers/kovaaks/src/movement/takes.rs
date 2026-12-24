//! Saves movement as a recording and as a movement profile that plays it again and again (docs/app.md).

#[cfg(test)]
mod tests;

use crate::file::format::{Line, Section};
use crate::file::recordings::{self, Recording, Step};
use crate::file::sections::{Sections, profile_name};
use crate::file::templates::DODGE;
use contracts::Part;
use contracts::scenario::profiles::Half;
use contracts::scene::Press;
use contracts::take::{Moves, Saved, Spot, Take};

/// Extension of a recording of the player.
pub(crate) const RECORDING: &str = "plbck";

/// Extension of a movement profile.
pub(crate) const PROFILE: &str = "dodge";

/// Mark at the start of a movement profile, which says that it is in UTF-8.
const MARK: &str = "\u{feff}";

/// Reason for a bot that presses the same keys somewhere else.
const FREE: &str = "the bot presses the same keys, but its own speed and the walls decide where it gets, and it no longer turns \
     around at walls or keeps a distance";

/// Reason for a bot that is put at places.
const FIXED: &str = "the bot is always at these places of the map, and nothing stops or pushes it";

/// How the profile plays the recording. The bot still looks, shoots and uses abilities by itself.
const PLAYS: [(&str, &str); 5] = [
    ("PlaybackOptions.OverrideRotation", "false"),
    ("PlaybackOptions.OverrideAbilities", "false"),
    ("PlaybackOptions.OverrideWeapons", "false"),
    ("PlaybackOptions.OverrideMovement", "true"),
    ("PlaybackOptions.LoopUponCompletion", "true"),
];

/// Returns both files of a movement.
pub(crate) fn save(take: &Take) -> Saved {
    let name = profile_name(&take.name);
    let (steps, mode, loss) = match &take.moves {
        Moves::Keys(holds) => (steps(holds), "Input", FREE),
        Moves::Places(spots) => (spots.iter().map(stop).collect(), "AbsolutePosition", FIXED),
    };
    let recording = Recording {
        name: name.clone(),
        steps,
    };
    let part = |extension, content| Part {
        name: name.clone(),
        extension,
        content,
    };
    Saved {
        parts: vec![
            part(RECORDING, recordings::write_one(&recording)),
            part(PROFILE, profile(&name, mode).into_bytes()),
        ],
        losses: vec![loss],
    }
}

/// Returns a step for each change of the keys, and one without any at the end.
fn steps(holds: &[(Press, f64)]) -> Vec<Step> {
    let mut time = 0.0;
    let mut steps = Vec::with_capacity(holds.len() + 1);
    for (press, length) in holds {
        steps.push(step(press, time));
        time += length;
    }
    steps.push(step(&Press::default(), time));
    steps
}

/// Returns the step in which somebody begins to hold some keys.
fn step(press: &Press, time: f64) -> Step {
    Step {
        time: time as f32,
        forward: axis(press.forward),
        right: -axis(press.sideways),
        jumps: press.jumps,
        crouches: press.crouches,
        ..Step::default()
    }
}

/// Returns the step in which somebody is at a place.
fn stop(spot: &Spot) -> Step {
    Step {
        time: spot.time as f32,
        place: spot.place.axes().map(|part| part as f32),
        speed: spot.speed.axes().map(|part| part as f32),
        ..Step::default()
    }
}

/// Returns the number for a half of a way.
fn axis(half: Option<Half>) -> f32 {
    match half {
        Some(Half::There) => 1.0,
        Some(Half::Back) => -1.0,
        None => 0.0,
    }
}

/// Returns the text of a movement profile that plays the recording with its own name in one of the ways of the game.
fn profile(name: &str, mode: &str) -> String {
    let mut sections = Sections::default();
    let plays = PLAYS.map(|(key, value)| (key, value.to_owned()));
    let pairs = plays.into_iter().chain([
        ("PlaybackProfile", name.to_owned()),
        ("PlaybackOptions.PlaybackMode", mode.to_owned()),
    ]);
    sections.add(&DODGE, name, pairs.collect());
    let sections = sections.into_sections();
    let lines = sections.iter().flat_map(lines).collect::<Vec<_>>();
    format!("{MARK}{}", lines.join("\r\n"))
}

/// Returns the lines of a section with their settings.
fn lines(section: &Section) -> Vec<String> {
    let pairs = section.lines.iter().filter_map(|line| match line {
        Line::Pair { key, value } => Some(format!("{key}={value}")),
        Line::Other(_) => None,
    });
    pairs.collect()
}
