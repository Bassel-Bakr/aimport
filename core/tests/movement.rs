//! Compares how the bots of all installed scenarios move in both versions.

use std::fs;
use std::path::{Path, PathBuf};

use contracts::Effort;
use contracts::scenario::Scenario;
use contracts::scenario::map::Map;
use contracts::scenario::profiles::Bot;
use contracts::scenario::profiles::Directions;
use contracts::trainer::{FileName, find_nothing};
use convert::{convert, find};
use physics::obstacles::Obstacles;
use simulation::zones::habits::{Habit, play};
use support::parallel::in_parallel;

/// The folders with the scenarios of KovaaKs, and how deep they are.
const FOLDERS: [&str; 2] = [
    r"C:\Program Files (x86)\Steam\steamapps\common\FPSAimTrainer\FPSAimTrainer\Saved\SaveGames\Scenarios",
    r"C:\Program Files (x86)\Steam\steamapps\workshop\content\824270",
];

/// Number of places of a habit that are compared.
const STEPS: usize = 200;

/// Lists all scenario files below a folder.
fn files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, found);
        } else if path.extension().is_some_and(|it| it == "sce") {
            found.push(path);
        }
    }
}

/// Returns how far the places of two habits are apart on average, along each axis.
fn gaps(one: &Habit, other: &Habit) -> [f64; 3] {
    let at = |all: &[f64], share: f64| all.get((all.len() as f64 * share) as usize).copied();
    [0, 1, 2].map(|axis| {
        let shares = (0..STEPS).map(|step| (step as f64 + 0.5) / STEPS as f64);
        let pairs = shares
            .filter_map(|share| at(&one.places[axis], share).zip(at(&other.places[axis], share)));
        pairs.map(|(a, b)| (a - b).abs()).sum::<f64>() / STEPS as f64
    })
}

/// Names what a bot has that this check does not play, or that a conversion replaces on purpose.
fn features(name: &str, bot: &Bot, map: &Map) -> String {
    let movement = &bot.character.movement;
    let patterns = || bot.patterns.iter().map(|it| &it.value);
    let has_path = map
        .spawn_groups
        .iter()
        .any(|group| group.path.is_some() && group.bots.iter().any(|it| it == name));
    let known = [
        (has_path, "path"),
        (bot.boost.is_some(), "boost"),
        (bot.dash.is_some(), "dash"),
        (bot.approach.is_some(), "approach"),
        (movement.jetpack.is_some(), "jetpack"),
        (movement.flight.is_some(), "flies"),
        (movement.bounces, "bounces"),
        (!bot.pushes.is_empty(), "pushes"),
        (bot.waits, "waits"),
        (bot.keeps_view, "view"),
        (patterns().any(|it| it.walls.is_some()), "walls"),
        (patterns().any(|it| it.distance.is_some()), "distance"),
        (patterns().any(|it| it.forward.is_some()), "forward"),
        (patterns().any(|it| it.jumps.is_some()), "jumps"),
        (movement.air_friction > 0.0, "air"),
        (movement.directions != Directions::default(), "directions"),
        (bot.patterns.len() > 1, "several"),
    ];
    let known = known.iter().filter(|(is_there, _)| *is_there);
    known.map(|(_, name)| *name).collect::<Vec<_>>().join("+")
}

/// Reads a converted scenario back.
fn converted(file: &[u8], name: &str) -> Option<Scenario> {
    let [source, target] = ["sce", "scen"].map(|it| find(it).expect("the game is known"));
    let new = convert(
        source,
        target,
        file,
        name,
        "New",
        &find_nothing,
        Effort::Quick,
    )
    .ok()?
    .0;
    let part = |wanted: &FileName| {
        let mut parts = new.parts.iter();
        let found = parts.find(|part| part.file_name().eq_ignore_ascii_case(&wanted.to_string()));
        found.map(|part| part.content.clone())
    };
    Some(target.read(&new.content, "New", &part).ok()?.0)
}

/// Returns what is different for the bots of a file, one line for each bot.
fn check(path: &Path) -> Vec<String> {
    let name = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let Ok(file) = fs::read(path) else {
        return Vec::new();
    };
    let source = find("sce").expect("the game is known");
    let Ok((before, _)) = source.read(&file, &name, &find_nothing) else {
        return Vec::new();
    };
    let Some(after) = converted(&file, &name) else {
        return vec![format!("FAILED|{name}")];
    };
    let Some((old, new)) = before.geometry.as_ref().zip(after.geometry.as_ref()) else {
        return Vec::new();
    };
    let [solid, new_solid] = [old, new].map(|map| Obstacles::of(&map.value));
    let kinds = before.bots.value.kinds.iter();
    let lines = kinds.filter_map(|kind| {
        let bot = &kind.profile.as_ref()?.value;
        let ending = format!("- {}", kind.name);
        let mut others = after.bots.value.kinds.iter();
        let other = others.find(|it| it.name.ends_with(&ending))?;
        let twin = &other.profile.as_ref()?.value;
        let own = play(&kind.name, bot, &old.value, &solid, 0)?;
        let again = play(&kind.name, bot, &old.value, &solid, 1)?;
        let Some(theirs) = play(&other.name, twin, &new.value, &new_solid, 2) else {
            return Some(format!("STANDS|{name}|{}|{:.0}", kind.name, own.speed));
        };
        let [luck, real] = [gaps(&own, &again), gaps(&own, &theirs)];
        Some(format!(
            "BOT|{name}|{}|{:.0}|{:.0}|{:.2}|{:.2}|{:.0}|{:.0}|{:.0}|{:.0}|{:.0}|{:.0}|{}",
            kind.name,
            own.speed,
            theirs.speed,
            own.falls,
            theirs.falls,
            luck[0],
            real[0],
            luck[1],
            real[1],
            luck[2],
            real[2],
            features(&kind.name, bot, &old.value)
        ))
    });
    lines.collect()
}

/// Prints how the bots of all installed scenarios move in both versions.
#[test]
#[ignore = "plays all installed scenarios"]
fn bots_move_the_same() {
    let mut found = Vec::new();
    FOLDERS
        .iter()
        .for_each(|folder| files(Path::new(folder), &mut found));
    for line in in_parallel(&found, |path| check(path)).concat() {
        println!("{line}");
    }
}
