//! Compares what a player who stands still sees of the targets of a scenario and of its conversion.
//!
//! The report cannot tell that. A bot that stands still instead of flying around had some reason in it in every case that somebody found, so the check of the report was content.
//! `core/tests/recorded/looks.tsv` lists the scenarios whose targets still look much different, each with what is different and why.

use contracts::Effort;
use contracts::scene::{Scene, Show, Wish};
use contracts::trainer::{FileName, Trainer};
use simulation::session::finish;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Which part of the larger value two looks may be apart. They come from other draws, so they never are the same.
const FAR: f64 = 0.5;

/// From which part on a scenario on the list still belongs there.
const NEAR: f64 = 0.25;

/// Seconds of each run.
const TIME: f64 = 30.0;

/// How long each target lives in the two runs that are compared: until it dies by itself, and for some seconds.
const LIVES: [Option<f64>; 2] = [None, Some(2.0)];

/// What is compared, and below which value it does not count: how fast targets go to the sides and up and down in degrees a second, their radius in degrees, and how many there are.
const KINDS: [(&str, f64); 4] = [
    ("sides", 1.0),
    ("height", 1.0),
    ("size", 0.05),
    ("count", 0.3),
];

/// From which speed on a step is a jump to another place, in degrees a second.
const JUMP: f64 = 400.0;

/// From which one on it is one in centimetres a second.
const LEAP: f64 = 12_000.0;

/// How close something may be to the eyes that still counts, in centimetres.
const CLOSE: f64 = 100.0;

/// What the eyes see of a target: its angles to the side and up in degrees, its radius in degrees, and which part of its distance is level.
type Seen = [f64; 4];

/// Returns what the eyes of a scene see of a target at a moment of its track, if one is there.
fn seen(scene: &Scene, moment: &[f32; 6]) -> Option<Seen> {
    let [kind, x, y, z, size, _] = moment.map(f64::from);
    let bot = scene.bots.get(kind as usize);
    let bot = bot.filter(|bot| kind >= 0.0 && !bot.is_helper)?;
    let eyes = scene.eyes.map(f64::from);
    let [x, y, z] = [x - eyes[0], y - eyes[1], z - eyes[2]];
    let level = x.hypot(y);
    let far = level.hypot(z);
    let radius = (f64::from(bot.radius) * size / far).min(1.0).asin();
    let angles = [y.atan2(x), z.atan2(level), radius].map(f64::to_degrees);
    (far > CLOSE).then_some([angles[0], angles[1], angles[2], level / far])
}

/// Returns how fast a target goes to the side and up or down between two moments, unless it jumps to another place.
fn speeds([one, other]: [&[f32; 6]; 2], [from, to]: [Seen; 2], rate: f64) -> Option<[f64; 2]> {
    let step = |axis: usize| f64::from(other[axis] - one[axis]) * rate;
    let turn = (to[0] - from[0] + 540.0).rem_euclid(360.0) - 180.0;
    let speeds = [turn.abs() * from[3] * rate, (to[1] - from[1]).abs() * rate];
    let is_near =
        step(1).hypot(step(2)).hypot(step(3)) <= LEAP && speeds.iter().all(|it| *it <= JUMP);
    (one[0] == other[0] && is_near).then_some(speeds)
}

/// Returns the mean of each of [`KINDS`] in a scene until its run is over.
fn look(scene: &Scene) -> [f64; 4] {
    let whole = scene.time_limit.unwrap_or(f64::INFINITY) * scene.rate;
    let (mut moving, mut there, mut moments) = (0.0_f64, 0.0_f64, 0_usize);
    let mut sums = [0.0; 3];
    for track in &scene.tracks {
        let track = track.as_chunks::<6>().0;
        let track = &track[..track.len().min(whole as usize)];
        moments = moments.max(track.len());
        for [one, other] in track.array_windows() {
            let Some(from) = seen(scene, one) else {
                continue;
            };
            there += 1.0;
            sums[2] += from[2];
            let speeds =
                seen(scene, other).and_then(|to| speeds([one, other], [from, to], scene.rate));
            if let Some([side, up]) = speeds {
                moving += 1.0;
                sums = [sums[0] + side, sums[1] + up, sums[2]];
            }
        }
    }
    let [side, up, size] = sums;
    let (moving, all) = (moving.max(1.0), there.max(1.0));
    [
        side / moving,
        up / moving,
        size / all,
        there / moments.saturating_sub(1).max(1) as f64,
    ]
}

/// Plays a scenario with targets that live for some time, and returns what somebody sees of them.
fn watch(
    game: &dyn Trainer,
    file: &[u8],
    name: &str,
    find: &dyn Fn(&FileName) -> Option<Vec<u8>>,
    life: Option<f64>,
) -> Option<[f64; 4]> {
    let wish = Wish {
        time: TIME,
        life,
        seed: 1,
        frames: None,
        is_plain: false,
        is_uneven: false,
    };
    let scene = finish(game.play(file, name, find, Show::Watch(wish)))?.ok()?;
    Some(look(&scene))
}

/// Converts a scenario and returns the kinds in which its targets look different by more than a part of the larger value in both runs, with both values of the first run.
fn differences(
    [source, target]: [&dyn Trainer; 2],
    file: &[u8],
    name: &str,
    find: &dyn Fn(&FileName) -> Option<Vec<u8>>,
    far: f64,
) -> Option<BTreeMap<&'static str, [f64; 2]>> {
    let (new, _) =
        convert::convert(source, target, file, name, "File", find, Effort::Quick).ok()?;
    let parts = |name: &FileName| {
        let mut parts = new.parts.iter();
        let part = parts.find(|part| part.file_name().eq_ignore_ascii_case(&name.to_string()));
        part.map(|part| part.content.clone())
    };
    let runs = LIVES.map(|life| {
        let old = watch(source, file, name, find, life)?;
        Some([old, watch(target, &new.content, "File", &parts, life)?])
    });
    let [Some(whole), Some(short)] = runs else {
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

/// Returns the kinds in which the targets of each scenario on the list may look different.
fn known() -> BTreeMap<&'static str, BTreeSet<&'static str>> {
    let lines = include_str!("../recorded/looks.tsv").lines().skip(1);
    let rows = lines.filter_map(|line| {
        let mut cells = line.split('\t');
        Some((cells.next()?, cells.next()?.split(',').collect()))
    });
    rows.collect()
}

/// Checks that the targets of a scenario look like those of its conversion, unless the list has it.
pub fn check(
    games: [&dyn Trainer; 2],
    path: &Path,
    file: &[u8],
    find: &dyn Fn(&FileName) -> Option<Vec<u8>>,
) -> Result<BTreeSet<String>, String> {
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let known = known().remove(&*name).unwrap_or_default();
    let far = if known.is_empty() { FAR } else { NEAR };
    let Some(found) = differences(games, file, &name, find, far) else {
        return Ok(BTreeSet::from(["cannot be compared".to_owned()]));
    };
    if !known.is_empty() && found.is_empty() {
        return Err("BLOCKED: its targets look alike now. Take it out of core/tests/recorded/looks.tsv, so that it stays that way.".to_owned());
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
        "BLOCKED: its targets look much different from those of the source: {}. Find the setting behind that in the code of both games and convert it, whatever the report says. Only if the new game has nothing like it, add a line with the reason to core/tests/recorded/looks.tsv.",
        new.join(", ")
    ))
}
