//! Gives the bots of a scenario by their own settings the size and the speed that two settings give all of them (docs/porting-followup.md, C-124).
//!
//! `TargetSizeBaseMultiplier` is a factor for the size of every bot, and `TimeDilationBaseMultiplier` one for how fast its time goes. No other game has them. So all sizes, times, speeds and
//! accelerations in the sections of the bots change instead. `constants/kovaaks/paces.json` lists these settings.

#[cfg(test)]
mod tests;

use crate::file::format::{MAP_SECTION, decode_text};
use crate::file::lengths::scaled;
use constants::Numbers;
use serde::Deserialize;

/// Settings of bots that change with their size and with the speed of their time.
static PACES: Numbers<Paces> = Numbers::new("kovaaks/paces");

/// The factor for the size of all bots.
const SIZE: &str = "TargetSizeBaseMultiplier";

/// The factor for the speed of their time.
const PACE: &str = "TimeDilationBaseMultiplier";

/// The kind of a section with a character.
const CHARACTER: &str = "Character Profile";

/// What lets one of these change during a run.
const ACTIVE: [&str; 2] = ["IsTargetSizeActive", "IsTimeDilationActive"];

/// The steps from a spawn point to where a character appears. They only count together.
const OFFSETS: [&str; 2] = ["SpawnOffsetMin", "SpawnOffsetMax"];

/// The step up of older files, which counts without these.
const OLD_OFFSET: &str = "VerticalSpawnOffset";

/// The settings of bots that change.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Paces {
    /// Those in seconds.
    times: Vec<String>,
    /// Those in centimetres a second.
    speeds: Vec<String>,
    /// Those in centimetres a second squared, or factors for them.
    accelerations: Vec<String>,
    /// Those that say how often or how much of something happens in a second.
    rates: Vec<String>,
    /// Widths of a body.
    widths: Vec<String>,
    /// Heights of a body.
    heights: Vec<String>,
}

/// The factors of all bots.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Factors {
    /// How wide they are.
    pub width: f64,
    /// How high they are.
    pub height: f64,
    /// How fast their time goes.
    pub pace: f64,
}

impl Factors {
    /// Returns the factor for a setting in a section of a bot.
    fn of(&self, key: &str) -> f64 {
        let Paces {
            times,
            speeds,
            accelerations,
            rates,
            widths,
            heights,
        } = &*PACES;
        let kinds = [
            (times, self.pace.recip()),
            (speeds, self.pace),
            (accelerations, self.pace * self.pace),
            (rates, self.pace),
            (widths, self.width),
            (heights, self.height),
        ];
        let own = kinds
            .iter()
            .find(|(names, _)| names.iter().any(|name| name == key));
        own.map_or(1.0, |(_, factor)| *factor)
    }
}

/// A section of a scenario with its lines.
#[derive(Debug, Clone, Copy)]
struct Part<'a> {
    /// Its kind, such as `Bot Profile`. The settings before the first section have none.
    kind: &'a str,
    /// The text from its first line to the next section.
    text: &'a str,
}

impl<'a> Part<'a> {
    /// Returns the sections in a text.
    fn all(text: &'a str) -> Vec<Self> {
        let starts = text.match_indices('[').map(|(index, _)| index);
        let mut starts: Vec<_> = starts
            .filter(|index| text[..*index].ends_with('\n') || *index == 0)
            .collect();
        starts.insert(0, 0);
        starts.dedup();
        let ends = starts.iter().skip(1).copied().chain([text.len()]);
        let parts = starts.iter().zip(ends).map(|(start, end)| {
            let text = &text[*start..end];
            let kind = text
                .strip_prefix('[')
                .and_then(|rest| Some(rest.split_once(']')?.0));
            Self {
                kind: kind.unwrap_or_default(),
                text,
            }
        });
        parts.collect()
    }

    /// Returns the first value of a setting, or nothing.
    fn get(&self, key: &str) -> &'a str {
        let mut pairs = self.text.lines().filter_map(|line| line.split_once('='));
        let found = pairs.find(|(name, _)| name.trim() == key);
        found.map_or("", |(_, value)| value.trim())
    }

    /// Returns the number of a setting, or 1 if it has none.
    fn factor(&self, key: &str) -> f64 {
        self.get(key).parse().unwrap_or(1.0)
    }

    /// Returns the names in a list, without what they end with.
    fn names(&self, key: &str) -> impl Iterator<Item = &'a str> {
        let names = self.get(key).split(';');
        let names = names.map(|name| name.rsplit_once('.').map_or(name, |(own, _)| own));
        names.filter(|name| !name.is_empty())
    }
}

/// Which sections belong to somebody, by their places.
struct Owned<'a> {
    /// All sections.
    parts: &'a [Part<'a>],
    /// Those that have been found.
    found: Vec<usize>,
}

impl Owned<'_> {
    /// Adds the sections with a name whose kind ends like this, and returns the first one.
    fn add(&mut self, kind: &str, name: &str) -> Option<usize> {
        let is_it = |part: &Part| {
            part.kind.ends_with(kind) && part.get("Name").eq_ignore_ascii_case(name.trim())
        };
        let place = self.parts.iter().position(is_it)?;
        if !self.found.contains(&place) {
            self.found.push(place);
        }
        Some(place)
    }

    /// Adds a character with its abilities and weapons.
    fn add_character(&mut self, name: &str) {
        let Some(place) = self.add(CHARACTER, name) else {
            return;
        };
        let part = self.parts[place];
        for name in part.names("AbilityProfileNames") {
            self.add("Ability Profile", name);
        }
        for name in part.names("WeaponProfileNames") {
            self.add("Weapon Profile", name);
        }
    }

    /// Adds a bot with its character and all that it does.
    fn add_bot(&mut self, name: &str) {
        let Some(place) = self.add("Bot Profile", name) else {
            return;
        };
        let part = self.parts[place];
        self.add_character(part.get("CharacterProfile"));
        for name in part.names("DodgeProfileNames") {
            self.add("Dodge Profile", name);
        }
        for name in part.names("AimingProfileNames") {
            self.add("Aim Profile", name);
        }
    }
}

/// Returns the factors of a scenario that stay the same during a run, unless they change nothing. `keeps_height` says whether its bots keep their height.
pub(crate) fn factors(file: &[u8], keeps_height: bool) -> Option<Factors> {
    let (_, text) = decode_text(file).ok()?;
    let top = *Part::all(&text).first()?;
    let is_active = ACTIVE
        .iter()
        .any(|key| top.get(key).eq_ignore_ascii_case("true"));
    let is_for_bots = matches!(top.get("TimeDilationType"), "" | "TargetDilation");
    let width = top.factor(SIZE);
    let factors = Factors {
        width,
        height: if keeps_height { 1.0 } else { width },
        pace: top.factor(PACE),
    };
    let changes = factors.width != 1.0 || factors.pace != 1.0;
    let is_usable = factors.width > 0.0 && factors.pace > 0.0;
    (changes && is_usable && !is_active && is_for_bots).then_some(factors)
}

/// Returns the text of a scenario whose bots have these factors in their own settings. There is none if the player shares a character with a bot.
pub(crate) fn settled(file: &[u8], factors: Factors) -> Option<Vec<u8>> {
    let (_, text) = decode_text(file).ok()?;
    let start = text.find(&format!("[{MAP_SECTION}]"))?;
    let (settings, map) = text.split_at(start);
    let parts = Part::all(settings);
    let bots = of_bots(&parts)?;
    let mut new = String::with_capacity(text.len());
    for (place, part) in parts.iter().enumerate() {
        if place == 0 {
            new.push_str(&reset(part.text));
        } else if bots.contains(&place) {
            new.push_str(&changed(part, factors));
        } else {
            new.push_str(part.text);
        }
    }
    Some((new + map).into_bytes())
}

/// Returns the places of all sections that only belong to bots, unless the player is one of their characters.
fn of_bots(parts: &[Part]) -> Option<Vec<usize>> {
    let owned = || Owned {
        parts,
        found: Vec::new(),
    };
    let (top, mut bots, mut player) = (parts.first()?, owned(), owned());
    for entry in top.get("AddedBots").split(';') {
        let name = entry.rsplit_once('.').map_or(entry, |(name, _)| name);
        if !entry.ends_with(".rot") {
            bots.add_bot(name);
        } else if let Some(place) = bots.add("Bot Rotation Profile", name) {
            parts[place]
                .names("ProfileNames")
                .for_each(|name| bots.add_bot(name));
        }
    }
    player.add_character(top.get("PlayerProfile"));
    let is_shared = player
        .found
        .first()
        .is_some_and(|own| bots.found.contains(own));
    bots.found.retain(|place| !player.found.contains(place));
    (!is_shared).then_some(bots.found)
}

/// Returns the settings before the first section without the factors.
fn reset(text: &str) -> String {
    let lines = text.split_inclusive('\n').map(|line| {
        let is_factor = [SIZE, PACE].iter().any(|key| {
            line.split_once('=')
                .is_some_and(|(own, _)| own.trim() == *key)
        });
        if is_factor {
            line.replace(
                line.split_once('=').map_or("", |(_, value)| value.trim()),
                "1.0",
            )
        } else {
            line.to_owned()
        }
    });
    lines.collect()
}

/// Returns the text of a section of a bot with these factors. The game puts the middle of a body its written height above its place (C-018), so a higher one has to appear lower by the
/// difference.
fn changed(part: &Part, factors: Factors) -> String {
    let is_body = part.kind == CHARACTER;
    let rise = if is_body {
        (1.0 - factors.height) * height(part)
    } else {
        0.0
    };
    let has_offsets = OFFSETS.iter().all(|key| !part.get(key).is_empty());
    let mut has_risen = rise == 0.0;
    let lines = part.text.split_inclusive('\n').map(|line| {
        let Some((key, value)) = line.split_once('=') else {
            return line.to_owned();
        };
        let (name, factor) = (key.trim(), factors.of(key.trim()));
        let rises = if has_offsets {
            OFFSETS.contains(&name)
        } else {
            name == OLD_OFFSET
        };
        if rises && rise != 0.0 {
            has_risen = true;
            format!("{key}={}", risen(value, rise))
        } else if factor == 1.0 {
            line.to_owned()
        } else {
            format!("{key}={}", scaled(value, factor))
        }
    });
    let mut new: String = lines.collect();
    if !has_risen {
        let end = new.trim_end().len();
        new.insert_str(end, &format!("\r\n{OLD_OFFSET}={rise}"));
    }
    new
}

/// Returns the height of the body in a section of a character. A ball is as high as wide, or higher if it says so.
fn height(part: &Part) -> f64 {
    let number = |key: &str| part.get(key).parse::<f64>().unwrap_or_default();
    let height = number("MainBBHeight");
    if part.get("MainBBType").eq_ignore_ascii_case("Spheroid") {
        height.max(2.0 * number("MainBBRadius"))
    } else {
        height
    }
}

/// Returns a step up, or one such as `X=1.0 Y=2.0 Z=3.0`, that leads up by so much more.
fn risen(value: &str, rise: f64) -> String {
    let (before, up) = value
        .rsplit_once('=')
        .map_or((String::new(), value), |(before, up)| {
            (format!("{before}="), up)
        });
    let own = up.trim();
    let height = own.parse::<f64>().unwrap_or_default() + rise;
    format!("{before}{height}{}", &up[up.trim_end().len()..])
}
