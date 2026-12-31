//! What has to come out of the conversion of a case.

use crate::case::{Case, Game, Settings};
use crate::files::Files;
use crate::lift::lift;
use crate::story::{self, Run};
use aimbeast::file::format::{Container, SaveObject, Value};
use aimbeast::file::schema::{CLASSES, SCENARIO};
use contracts::trainer::{FileName, Trainer};
use contracts::{Effort, NewScenario};
use kovaaks::file::format::{Document, Line, Section, decode_text};
use serde::Deserialize;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

/// What has to come out of a conversion.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Conversion {
    /// The rules that it tests, such as `C-102`. `core/tests/rules.rs` looks for them.
    pub rules: Vec<String>,
    /// The settings that the new files must have. A file is named by its kind, such as `bot` or `Bot Profile`, with a part of its name behind a colon if there are several.
    #[serde(default)]
    pub writes: BTreeMap<String, Settings>,
    /// How far a bot may be from that of the source, in centimetres, while both are there.
    #[serde(default)]
    pub apart: Option<f64>,
    /// Why they are apart at all.
    #[serde(default)]
    pub because: String,
    /// How far the eyes of the player may be from those of the source at the end, in centimetres.
    #[serde(default)]
    pub eyes: Option<f64>,
    /// How far its bots get from the player.
    #[serde(default)]
    pub reach: Option<Reach>,
    /// Why there is no way into the other game yet.
    #[serde(default)]
    pub open: String,
}

/// How far its bots get from the eyes of the player in several runs. On average, they come no nearer than in the nearest run of the source and get no farther than in the farthest one, and
/// their mean distance is one that the source has too.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reach {
    /// How many runs there are of both, each with other random numbers.
    pub runs: u64,
    /// Which of the three distances is not one of the source yet: `nearest`, `mean` or `farthest`.
    #[serde(default)]
    pub off: Vec<String>,
    /// Why that is so.
    #[serde(default)]
    pub because: String,
}

/// A new file or section: its kind, its name and its settings.
type Written = (String, String, Settings);

/// Returns a value of Aimbeast as in the file of a case.
fn json_of(value: &Value) -> Json {
    match value {
        Value::Bool(flag) => json!(flag),
        Value::Int(number) => json!(number),
        Value::Float(number) => json!(number),
        Value::Str(text) => json!(text.to_string()),
        Value::Ints(all) => json!(all),
        Value::Floats(all) => json!(all),
        Value::Strs(all) => json!(all.iter().map(ToString::to_string).collect::<Vec<_>>()),
        Value::Vector(_) | Value::Structs(_) | Value::Raw(_) => Json::Null,
    }
}

/// Lists the new files of Aimbeast with their records.
fn records(new: &NewScenario) -> Vec<Written> {
    let own = [(SCENARIO.extension, "", &new.content)];
    let parts = new.parts.iter();
    let parts = parts.map(|part| (part.extension, &part.name[..], &part.content));
    let files = own.into_iter().chain(parts);
    let files = files.filter_map(|(extension, name, content)| {
        let class = CLASSES.iter().find(|it| it.extension == extension)?;
        let container = Container::read(content).ok()?;
        let object = SaveObject::decode(&container.payload, class).ok()?;
        let records = object.records.iter();
        let records = records.map(|it| (it.name.to_string(), json_of(&it.value)));
        Some((extension.to_owned(), name.to_owned(), records.collect()))
    });
    files.collect()
}

/// Returns the settings in some lines of KovaaKs.
fn settings(lines: &[Line]) -> Settings {
    let pairs = lines.iter().filter_map(|line| match line {
        Line::Pair { key, value } => Some((key.to_string(), json!(value))),
        _ => None,
    });
    pairs.collect()
}

/// Lists the sections of a new scenario of KovaaKs.
fn sections(new: &NewScenario) -> Vec<Written> {
    let text = decode_text(&new.content).expect("the new file is text").1;
    let document = Document::parse(&text).expect("the new file is valid");
    let section = |section: &Section| {
        let settings = settings(&section.lines);
        let name = settings.get("Name").and_then(Json::as_str);
        let name = name.unwrap_or_default().to_owned();
        (section.name.to_string(), name, settings)
    };
    let top = (
        "scenario".to_owned(),
        String::new(),
        settings(&document.top),
    );
    let sections = document.sections.iter().map(section);
    [top].into_iter().chain(sections).collect()
}

/// Tells whether a setting has a value. KovaaKs only has text, so its numbers count as such.
fn is_value(wanted: &Json, found: &Json) -> bool {
    let number = |value: &Json| match value {
        Json::String(text) => text.parse::<f64>().ok(),
        value => value.as_f64(),
    };
    match (number(wanted), number(found)) {
        (Some(wanted), Some(found)) => {
            (wanted - found).abs() <= f64::from(f32::EPSILON) * wanted.abs()
        }
        _ => wanted == found || found.as_str() == Some(&wanted.to_string()),
    }
}

/// Returns what is wrong about the new settings.
fn unwritten(conversion: &Conversion, written: &[Written]) -> Vec<String> {
    let mut wrong = Vec::new();
    for (file, settings) in &conversion.writes {
        let (kind, part) = file.split_once(": ").unwrap_or((file, ""));
        let files = written.iter();
        let files = files.filter(|it| it.0 == kind && it.1.contains(part));
        let files: Vec<_> = files.collect();
        if files.is_empty() {
            wrong.push(format!("the conversion has no {file}"));
        }
        for ((_, name, found), (key, value)) in files
            .iter()
            .flat_map(|file| settings.iter().map(move |setting| (*file, setting)))
        {
            let found = found.get(key).unwrap_or(&Json::Null);
            if !is_value(value, found) {
                wrong.push(format!(
                    "{key} in {kind} {name} should be {value} and is {found}"
                ));
            }
        }
    }
    wrong
}

/// Returns the largest distance of a bot from that of the source while both are there, if the whole map may be higher by so much, and the picture of that.
fn gap(old: &Run, new: &Run, lift: f64) -> Option<(f64, usize)> {
    let pairs = old.as_ref().ok()?.iter().zip(new.as_ref().ok()?);
    let gaps = pairs.enumerate().flat_map(|(picture, (old, new))| {
        let bots = old.bots.iter().zip(&new.bots);
        bots.filter_map(move |(old, new)| {
            let [old, new] = [old.as_ref()?.place, new.as_ref()?.place];
            Some((distance(old, new, lift), picture))
        })
    });
    gaps.max_by(|one, other| one.0.total_cmp(&other.0))
}

/// Returns the distance between two places, of which the second one may be higher by so much because the whole map is.
fn distance(old: [f32; 3], new: [f32; 3], lift: f64) -> f64 {
    let [x, y, z] = [0, 1, 2].map(|axis| f64::from(new[axis] - old[axis]));
    (x * x + y * y + (z - lift) * (z - lift)).sqrt()
}

/// Returns how far the eyes of the player are from those of the source at the end of both runs, if the whole map may be higher by so much.
fn eyes_apart(old: &Run, new: &Run, lift: f64) -> Option<f64> {
    let [old, new] = [old, new].map(|run| run.as_ref().ok()?.last()?.eyes);
    Some(distance(old?, new?, lift))
}

/// Returns the nearest, the mean and the farthest distance of the bots of a run from the eyes of the player, if there are any.
fn distances(run: &Run) -> Option<[f64; 3]> {
    let moments = run.as_ref().ok()?.iter();
    let all: Vec<_> = moments
        .flat_map(|moment| {
            let bots = moment.bots.iter().flatten();
            bots.filter_map(|bot| Some(distance(moment.eyes?, bot.place, 0.0)))
        })
        .collect();
    let nearest = all.iter().copied().min_by(f64::total_cmp)?;
    let farthest = all.iter().copied().max_by(f64::total_cmp)?;
    Some([
        nearest,
        all.iter().sum::<f64>() / all.len() as f64,
        farthest,
    ])
}

/// Returns these distances for several runs, each with other random numbers.
fn all_distances(game: &dyn Trainer, files: &Files, case: &Case, runs: u64) -> Vec<[f64; 3]> {
    let seeds = case.seed..case.seed + runs;
    seeds
        .filter_map(|seed| distances(&story::play_again(game, files, case, seed)))
        .collect()
}

/// Compares how far the bots of a case and of its conversion get from the player. Returns what is written down about that, and what the source never does.
fn check_reach(reach: &Reach, case: &Case, files: [&Files; 2]) -> (String, Vec<String>) {
    let games = [case.trainer(), case.other()];
    let [old, new] = [0, 1].map(|side| all_distances(games[side], files[side], case, reach.runs));
    if old.is_empty() || new.is_empty() {
        return (String::new(), vec!["no bot is there".to_owned()]);
    }
    let found = [0, 1, 2].map(|at| {
        let of = |runs: &[[f64; 3]]| runs.iter().map(|run| run[at]).collect::<Vec<_>>();
        let (old, new) = (of(&old), of(&new));
        let least = old.iter().copied().fold(f64::INFINITY, f64::min);
        let most = old.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        (least, most, new.iter().sum::<f64>() / new.len() as f64)
    });
    let names = ["nearest", "mean", "farthest"];
    let lines = names.iter().zip(found).map(|(name, (least, most, new))| {
        format!("{name} distance {least:.3} to {most:.3} cm, converted {new:.3} cm\n")
    });
    let lines: Vec<_> = lines.collect();
    let [nearest, mean, farthest] = found;
    let is_wrong = [
        nearest.2 < nearest.0,
        mean.2 < mean.0 || mean.2 > mean.1,
        farthest.2 > farthest.1,
    ];
    let all = names.iter().zip(&lines).zip(is_wrong);
    let wrong = all.filter_map(|((name, line), is_wrong)| {
        let is_known = reach.off.iter().any(|off| off == name);
        match (is_wrong, is_known) {
            (true, false) => Some(format!("too far off: {}", line.trim_end())),
            (false, true) => Some(format!(
                "the {name} distance is right now. FIX: take it out of `off`"
            )),
            _ => None,
        }
    });
    let mut wrong: Vec<_> = wrong.collect();
    if reach.off.is_empty() != reach.because.is_empty() {
        wrong.push("a distance that is off has a reason".to_owned());
    }
    (lines.concat(), wrong)
}

/// Converts a case. Returns what is written down about that, and what does not come out as it should.
pub fn check(
    case: &Case,
    conversion: &Conversion,
    files: &Files,
    old: &Run,
) -> (String, Vec<String>) {
    let find = |name: &FileName| files.parts.get(&name.to_string().to_lowercase()).cloned();
    let [game, other] = [case.trainer(), case.other()];
    let converted = convert::convert(
        game,
        other,
        &files.scenario,
        "File",
        "File",
        &find,
        Effort::Quick,
    );
    let (new, report) = match converted {
        Ok(converted) => converted,
        Err(error) => {
            let text = format!("it cannot be converted: {error}");
            return (format!("{text}\n"), vec![text]);
        }
    };
    let written = match case.game {
        Game::KovaaKs => records(&new),
        Game::Aimbeast => sections(&new),
    };
    let mut wrong = unwritten(conversion, &written);
    if conversion.rules.is_empty() || conversion.apart.is_some() == conversion.because.is_empty() {
        wrong.push("a conversion names its rules, and why its bots are apart".to_owned());
    }
    let parts = new.parts.iter();
    let converted = Files {
        scenario: new.content.clone(),
        parts: parts
            .map(|part| (part.file_name().to_lowercase(), part.content.clone()))
            .collect(),
    };
    let run = story::play(other, &converted, case);
    let gap = gap(old, &run, lift(&report));
    let (far, picture) = gap.unwrap_or_default();
    if conversion
        .apart
        .is_some_and(|apart| far > apart || gap.is_none())
    {
        wrong.push(format!(
            "a bot is {far} cm from that of the source in picture {picture}"
        ));
    }
    let eyes = eyes_apart(old, &run, lift(&report));
    if conversion
        .eyes
        .is_some_and(|most| eyes.is_none_or(|eyes| eyes > most))
    {
        wrong.push(format!(
            "the eyes are {eyes:?} cm from those of the source at the end"
        ));
    }
    let reach = conversion.reach.as_ref();
    let reach = reach.map(|reach| check_reach(reach, case, [files, &converted]));
    let (reached, broken) = reach.unwrap_or_default();
    wrong.extend(broken);
    if !conversion.open.is_empty() {
        wrong = match wrong.is_empty() {
            true => {
                vec!["there is a way into the other game now. FIX: take `open` away".to_owned()]
            }
            false => Vec::new(),
        };
    }
    let story = story::tell(&run);
    let text =
        format!("\n{reached}converted, at most {far:.3} cm apart in picture {picture}:\n{story}");
    (text, wrong)
}
