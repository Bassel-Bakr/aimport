//! Compares what a player who stands still sees of the targets of a scenario and of its conversion.
//!
//! The report cannot tell that. A bot that stands still instead of flying around had some reason in it in every case that somebody found, so the check of the report was content.
//! `core/tests/sight/looks.tsv` lists the scenarios whose targets still look much different, each with what is different and why.

/// How straight a bot goes that glides.
pub mod lines;
/// How a player who stands still sees a played run.
mod look;

use crate::memory::{Deed, Memory, Run, listener::Listener};
use contracts::Effort;
use contracts::trainer::{FileName, Trainer};
use look::{numbers, text, watch};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Which part of the larger value two looks may be apart. They come from other draws, so they never are the same.
const FAR: f64 = 0.5;

/// From which part on a scenario on the list still belongs there.
const NEAR: f64 = 0.25;

/// How long each target lives in the two runs that are compared: until it dies by itself, and for some seconds.
const LIVES: [Option<f64>; 2] = [None, Some(2.0)];

/// What is compared, and below which value it does not count: how fast targets go to the sides and up and down in degrees a second, their radius in degrees, and how many there are.
const KINDS: [(&str, f64); 4] = [
    ("sides", 1.0),
    ("height", 1.0),
    ("size", 0.05),
    ("count", 0.3),
];

/// The kinds in which targets look different, with both values.
type Differences = BTreeMap<&'static str, [f64; 2]>;

/// Converts a scenario and returns the kinds in which its targets look different by more than a part of the larger value in both runs, with both values of the first run.
fn differences(
    memory: &Memory,
    [source, target]: [&dyn Trainer; 2],
    file: &[u8],
    name: &str,
    find: &dyn Fn(&FileName) -> Option<Vec<u8>>,
    far: f64,
) -> Option<Differences> {
    let listener = Listener::new(source, memory);
    let given = || listener.given(file, name, find);
    let old = LIVES.map(|life| watch(memory, (source, file, name), find, life, &given));
    let (new, _) =
        convert::convert(&listener, target, file, name, "File", find, Effort::Quick).ok()?;
    let parts = |name: &FileName| {
        let mut parts = new.parts.iter();
        let part = parts.find(|part| part.file_name().eq_ignore_ascii_case(&name.to_string()));
        part.map(|part| part.content.clone())
    };
    let new = LIVES.map(|life| {
        let own = (target, &*new.content, "File");
        watch(memory, own, &parts, life, &|| [0; 2])
    });
    let mut runs = old.into_iter().zip(new);
    let mut both = || runs.next().and_then(|(old, new)| Some([old?, new?]));
    let [Some(whole), Some(short)] = [both(), both()] else {
        return None;
    };
    let kinds = KINDS.iter().enumerate().filter(|(index, (_, least))| {
        [whole, short].iter().all(|[old, new]| {
            let most = old[*index].max(new[*index]);
            most >= *least && (old[*index] - new[*index]).abs() > far * most
        })
    });
    Some(
        kinds
            .map(|(index, (kind, _))| (*kind, [whole[0][index], whole[1][index]]))
            .collect(),
    )
}

/// Returns the same, but only converts a scenario if it is not remembered.
fn remembered(
    memory: &Memory,
    games: [&dyn Trainer; 2],
    file: &[u8],
    name: &str,
    find: &dyn Fn(&FileName) -> Option<Vec<u8>>,
    far: f64,
) -> Option<Differences> {
    let run = Run {
        game: games[0],
        file,
        name,
        find,
        deed: Deed::Compare(far),
        viewer: concat!(include_str!("mod.rs"), include_str!("look.rs")),
        given: &|| [0; 2],
    };
    let found = memory.look(&run, |find| {
        let found = differences(memory, games, file, name, find, far)?;
        let kinds = found.into_iter();
        let kinds = kinds.map(|(kind, values)| format!("{kind} {};", text(values)));
        Some(kinds.collect())
    })?;
    let kinds = found.split_terminator(';').map(|line| {
        let (kind, values) = line.split_once(' ')?;
        let (kind, _) = KINDS.iter().find(|(known, _)| *known == kind)?;
        Some((*kind, numbers(values)?))
    });
    Some(kinds.collect::<Option<_>>().expect("it was written here"))
}

/// Returns the kinds in which the targets of each scenario on the list may look different.
fn known() -> BTreeMap<&'static str, BTreeSet<&'static str>> {
    let lines = include_str!("looks.tsv").lines().skip(1);
    let rows = lines.filter_map(|line| {
        let mut cells = line.split('\t');
        Some((cells.next()?, cells.next()?.split(',').collect()))
    });
    rows.collect()
}

/// Checks that the targets of a scenario look like those of its conversion, unless the list has it.
pub fn check(
    memory: &Memory,
    games: [&dyn Trainer; 2],
    path: &Path,
    file: &[u8],
    find: &dyn Fn(&FileName) -> Option<Vec<u8>>,
) -> Result<BTreeSet<String>, String> {
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let known = known().remove(&*name).unwrap_or_default();
    let far = if known.is_empty() { FAR } else { NEAR };
    let Some(found) = remembered(memory, games, file, &name, find, far) else {
        return Ok(BTreeSet::from(["cannot be compared".to_owned()]));
    };
    if !known.is_empty() && found.is_empty() {
        return Err("BLOCKED: its targets look alike now. Take it out of core/tests/sight/looks.tsv, so that it stays that way.".to_owned());
    }
    let far = found.iter().filter(|(kind, [old, new])| {
        !known.contains(*kind) && (old - new).abs() > FAR * old.max(*new)
    });
    let new: Vec<_> = far
        .map(|(kind, [old, new])| format!("{kind} {old:.1} -> {new:.1}"))
        .collect();
    if new.is_empty() {
        let outcome = if known.is_empty() {
            "look alike"
        } else {
            "are on the list"
        };
        return Ok(BTreeSet::from([outcome.to_owned()]));
    }
    Err(format!(
        "BLOCKED: its targets look much different from those of the source: {}. Find the setting behind that in the code of both games and convert it, whatever the report says. Only if the new game has nothing like it, add a line with the reason to core/tests/sight/looks.tsv.",
        new.join(", ")
    ))
}
