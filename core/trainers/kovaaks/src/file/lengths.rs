//! Makes everything in a scenario larger by the same factor, with all speeds and accelerations (docs/porting-followup.md, C-117).
//!
//! All angles and times stay the same, so it looks and plays as before. The map has a setting for that, `MapScale`. All other lengths are single settings, which `constants/kovaaks/lengths.json` lists.

#[cfg(test)]
mod tests;

use crate::file::format::{MAP_SECTION, decode_text};
use constants::Numbers;
use serde::Deserialize;

/// Settings that are lengths, speeds or accelerations.
static LENGTHS: Numbers<Lengths> = Numbers::new("kovaaks/lengths");

/// Name of the setting with the recording that a character plays. It comes before those that say how.
const RECORDING: &str = "PlaybackOnSpawn";

/// Name of the setting that scales the map.
const MAP_SCALE: &str = "MapScale";

/// The settings that change with the size of everything.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lengths {
    /// Those whose unit has centimetres.
    lengths: Vec<String>,
    /// Those that are factors for something with centimetres.
    others: Vec<String>,
    /// Those that give points for distances. No factor makes up for these.
    distances: Vec<String>,
    /// How many decimals of a number are written.
    decimals: usize,
}

/// Returns the text of a scenario in which everything is larger by a factor. There is none if it cannot be read, or if it counts distances or plays recorded places, which would stay as they are.
pub(crate) fn enlarged(file: &[u8], factor: f64) -> Option<Vec<u8>> {
    let (_, text) = decode_text(file).ok()?;
    let start = text.find(&format!("[{MAP_SECTION}]"))?;
    let (settings, map) = text.split_at(start);
    let mut new = String::with_capacity(text.len());
    let mut has_scale = false;
    let mut plays = false;
    for line in settings.split_inclusive('\n') {
        plays &= !line.starts_with('[');
        let Some((key, value)) = line.split_once('=') else {
            new.push_str(line);
            continue;
        };
        if key.trim() == RECORDING {
            plays = !value.trim().is_empty();
        }
        if stays(key.trim(), value.trim(), plays) {
            return None;
        }
        has_scale |= key.trim() == MAP_SCALE;
        new.push_str(key);
        new.push('=');
        if grows(key.trim()) {
            new.push_str(&scaled(value, factor));
        } else {
            new.push_str(value);
        }
    }
    let scale = (!has_scale).then(|| format!("{MAP_SCALE}={factor}\r\n"));
    Some(
        [scale.unwrap_or_default().as_str(), &new, map]
            .concat()
            .into_bytes(),
    )
}

/// Tells whether a setting is a length, a speed or an acceleration.
fn grows(key: &str) -> bool {
    let names = LENGTHS.lengths.iter().chain(&LENGTHS.others);
    names.into_iter().any(|name| name == key)
}

/// Tells whether a setting has something that cannot grow: points for a distance, or places from a recording, if its character plays one.
fn stays(key: &str, value: &str, plays: bool) -> bool {
    let counts = LENGTHS.distances.iter().any(|name| name == key);
    let is_place = plays && key == "PlaybackOptions.PlaybackMode" && value == "AbsolutePosition";
    counts && value.parse::<f64>().is_ok_and(|value| value != 0.0) || is_place
}

/// Multiplies all numbers in a value, which can be a list or have axes, such as `X=1.0 Y=2.0 Z=3.0`.
pub(super) fn scaled(value: &str, factor: f64) -> String {
    let mut new = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find(|it: char| it.is_ascii_digit() || it == '-') {
        let (before, number) = rest.split_at(start);
        let is_part = |it: char| it.is_ascii_digit() || matches!(it, '.' | '-' | '+' | 'e' | 'E');
        let end = number.find(|it| !is_part(it)).unwrap_or(number.len());
        let (number, after) = number.split_at(end);
        new.push_str(before);
        match number.parse::<f64>() {
            Ok(old) => new.push_str(&format!("{:.*}", LENGTHS.decimals, old * factor)),
            Err(_) => new.push_str(number),
        }
        rest = after;
    }
    new + rest
}
