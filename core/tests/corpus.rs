//! Runs the codecs and every conversion over the scenarios installed on this
//! computer. The files are only read. Each check passes with a note if its
//! folders are missing.
//!
//! Run with `cargo test --package aimport-tests --test corpus -- --ignored --nocapture`.
//!
//! While working on something, only convert the scenarios that it changes: set `AIMPORT_ONLY` to a text
//! that their names or contents have, such as `NoAiming=true`, and run `corpora_convert`. Run everything
//! once before a commit.

use geometry::maths::Maths;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::future::ready;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{LazyLock, Mutex};

use aimbeast::file::format::{Container, SaveObject, StructArray, Tag, TagValue, Value};
use aimbeast::file::schema::{BOT, CHARACTER, CLASSES, Class, MAP, SCENARIO};
use contracts::choices::{Choice, Choices};
use contracts::report::Report;
use contracts::run::Later;
use contracts::scene::{Scene, Show, Wish};
use contracts::trainer::{FileName, FindFile, Trainer, find_nothing};
use contracts::{Effort, NewScenario, Options};
use convert::{TRAINERS, convert, find};
use kovaaks::file::format::{Document, Line, Map, Section, decode_text};
use memory::Memory;
use physics::obstacles::Obstacles;
use replay::known::{TO_AIMBEAST, TO_KOVAAKS};
use simulation::session::finish;
use support::parallel::in_parallel;

mod aimbeast_map;
mod common;
mod drafts;
mod drift;
mod feel;
mod lines;
mod memory;
mod replay;
mod sense;
mod sight;
mod starts;

/// KovaaKs scenario locations, the same as in `scripts/check_kovaaks.py`.
const KOVAAKS_PATHS: [&str; 4] = [
    r"C:\Program Files (x86)\Steam\steamapps\common\FPSAimTrainer\FPSAimTrainer\Saved\SaveGames\Scenarios",
    r"C:\Program Files (x86)\Steam\steamapps\common\FPSAimTrainer\FPSAimTrainer\Content\Application\Data\ModelTest.sce",
    r"C:\Program Files (x86)\Steam\steamapps\common\FPSAimTrainer\FPSAimTrainer\Saved\tmp",
    r"C:\Program Files (x86)\Steam\steamapps\workshop\content\824270",
];

/// Extension of the scenarios of KovaaKs.
const KOVAAKS: &str = "sce";

/// The program of KovaaKs.
const KOVAAKS_PROGRAM: &str = r"C:\Program Files (x86)\Steam\steamapps\common\FPSAimTrainer\FPSAimTrainer\Binaries\Win64\FPSAimTrainer-Win64-Shipping.exe";

/// Files of Aimbeast with the Blueprints of its bots, and of the blocks of its maps.
const AIMBEAST_PAKS: [&str; 2] = [
    r"C:\Program Files (x86)\Steam\steamapps\common\Aimbeast\Aimbeast\Content\Paks\pakchunk102-WindowsNoEditor.pak",
    r"C:\Program Files (x86)\Steam\steamapps\common\Aimbeast\Aimbeast\Content\Paks\pakchunk104-WindowsNoEditor.pak",
];

/// The tables with what the functions of KovaaKs return.
const RECORDED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/recorded");

/// The tables with what the bytecode of Aimbeast does.
const RECORDED_AIMBEAST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/recorded/aimbeast");

/// Aimbeast scenario locations, the same as in `docs/aimbeast-scen-format.md`.
const AIMBEAST_PATHS: [&str; 2] = [
    r"C:\Program Files (x86)\Steam\steamapps\common\Aimbeast\Aimbeast\Trainer",
    r"C:\Program Files (x86)\Steam\steamapps\workshop\content\1100990",
];

/// Least share of the KovaaKs scenarios in which a falling player must start near the ground.
/// Today it is 0.814.
const KOVAAKS_LOW_PLAYERS: f64 = 0.79;

/// Least share of the KovaaKs scenarios in which falling bots must start near the ground. Today
/// it is 0.422.
const KOVAAKS_LOW_BOTS: f64 = 0.39;

/// Least share of the KovaaKs scenarios in which nobody may appear in a block. Today it is
/// 0.784.
const KOVAAKS_ROOM: f64 = 0.76;

/// Least share of the KovaaKs scenarios in which the player must see a target. Today it is
/// 0.974.
const KOVAAKS_SIGHT: f64 = 0.95;

/// Least share of the KovaaKs scenarios in which no round body may be wider than high. Today it
/// is 1.
const KOVAAKS_UPRIGHT: f64 = 0.99;

/// Least share of the Aimbeast scenarios in which a falling player must start near the ground.
/// Today it is 0.969.
const AIMBEAST_LOW_PLAYERS: f64 = 0.9;

/// Least share of the Aimbeast scenarios in which falling bots must start near the ground. Today
/// it is 0.556.
const AIMBEAST_LOW_BOTS: f64 = 0.4;

/// Least share of the Aimbeast scenarios in which nobody may appear in a block. Today it is
/// 0.935.
const AIMBEAST_ROOM: f64 = 0.88;

/// Least share of the Aimbeast scenarios in which the player must see a target. Today it is 1.
const AIMBEAST_SIGHT: f64 = 0.95;

/// Least share of the Aimbeast scenarios in which no round body may be wider than high. Today it
/// is 1.
const AIMBEAST_UPRIGHT: f64 = 0.95;

/// The installed scenarios of a game.
struct Corpus {
    /// Extension of the files.
    extension: &'static str,
    /// Where the files are.
    paths: &'static [&'static str],
    /// Lists everything in a file that a report must account for: the settings
    /// in lower case, and the kinds of sections in brackets.
    list_settings: fn(&[u8]) -> BTreeSet<String>,
    /// Describes the name and type of everything in a file, in order.
    describe_schema: fn(&[u8]) -> Vec<String>,
    /// Checks the files that a new scenario needs, and returns what is worth
    /// counting.
    check_parts: fn(&NewScenario) -> Result<BTreeSet<String>, String>,
    /// Least share of the scenarios in which each of [`sense::NAMES`] must be true.
    least_sense: [f64; sense::NAMES.len()],
}

/// The installed scenarios of each game.
static CORPORA: [Corpus; 2] = [
    Corpus {
        extension: "sce",
        paths: &KOVAAKS_PATHS,
        list_settings: list_sce_settings,
        describe_schema: describe_sce_schema,
        check_parts: check_kovaaks_profiles,
        least_sense: [
            KOVAAKS_LOW_PLAYERS,
            KOVAAKS_LOW_BOTS,
            KOVAAKS_ROOM,
            KOVAAKS_SIGHT,
            KOVAAKS_UPRIGHT,
        ],
    },
    Corpus {
        extension: "scen",
        paths: &AIMBEAST_PATHS,
        list_settings: list_scen_settings,
        describe_schema: |file| describe_save_schema(&SCENARIO, file),
        check_parts: check_aimbeast_parts,
        least_sense: [
            AIMBEAST_LOW_PLAYERS,
            AIMBEAST_LOW_BOTS,
            AIMBEAST_ROOM,
            AIMBEAST_SIGHT,
            AIMBEAST_UPRIGHT,
        ],
    },
];

/// Adds the files with an extension at or below `path` to `files`.
fn collect(path: &Path, extension: &str, files: &mut Vec<PathBuf>) {
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries {
            collect(
                &entry.expect("the folder is readable").path(),
                extension,
                files,
            );
        }
    } else if path.is_file()
        && path
            .extension()
            .is_some_and(|found| found.eq_ignore_ascii_case(extension))
    {
        files.push(path.to_owned());
    }
}

/// Finds all files with an extension.
fn find_files(paths: &[&str], extension: &str) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for path in paths {
        collect(Path::new(path), extension, &mut files);
    }
    files
}

/// Text that a file must have in its name or its content to be checked, if only some of them are.
static ONLY: LazyLock<Option<String>> = LazyLock::new(|| std::env::var("AIMPORT_ONLY").ok());

/// Tells whether a file is one of those to check (see [`ONLY`]).
fn is_chosen(file: &Path, content: &[u8]) -> bool {
    let Some(text) = ONLY.as_deref().filter(|text| !text.is_empty()) else {
        return true;
    };
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let mut parts = content.windows(text.len());
    name.contains(text) || parts.any(|part| part == text.as_bytes())
}

/// Checks every chosen file with an extension, prints how many had each outcome, and
/// fails if any check failed. A file may have several outcomes. Returns how many were checked.
fn check_corpus(
    paths: &[&str],
    extension: &str,
    check: impl Fn(&Path, &[u8]) -> Result<BTreeSet<String>, String> + Sync,
) -> usize {
    let files = find_files(paths, extension);
    if files.is_empty() {
        println!("skipped: no .{extension} files are installed");
        return 0;
    }
    let found = for_all(&files, |file| {
        let bytes = fs::read(file).expect("the file is readable");
        is_chosen(file, &bytes).then(|| check(file, &bytes))
    });
    let found = files.iter().zip(found);
    let found: Vec<_> = found.filter_map(|(file, it)| Some((file, it?))).collect();
    let checked = found.len();
    let mut outcomes = BTreeMap::<String, usize>::new();
    let mut failures = Vec::new();
    for (file, result) in found {
        match result {
            Ok(found) => {
                for outcome in found {
                    *outcomes.entry(outcome).or_default() += 1;
                }
            }
            Err(reason) => failures.push(format!("{}: {reason}", file.display())),
        }
    }
    println!("{checked} .{extension} files, {} failed", failures.len());
    for (outcome, count) in outcomes {
        println!("  {count} {outcome}");
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    checked
}

/// Tells whether two texts only differ in how their lines end.
fn have_same_lines(one: &str, other: &str) -> bool {
    one.lines().eq(other.lines())
}

/// Parses and writes one `.sce` file. The written text must equal the decoded
/// text, but always has the line endings of the game (docs/kovaaks-sce-format.md,
/// section 2). Reading it again must give the same document.
fn check_sce(_: &Path, file: &[u8]) -> Result<BTreeSet<String>, String> {
    let (encoding, text) = decode_text(file).map_err(|problem| problem.to_string())?;
    let document = Document::parse(&text).map_err(|problem| problem.to_string())?;
    let written = document.to_string();
    if !have_same_lines(&written, &text) {
        return Err("the written text differs".to_owned());
    }
    let (_, reread) = decode_text(written.as_bytes()).map_err(|problem| problem.to_string())?;
    if Document::parse(&reread) != Ok(document) {
        return Err("reading the written file gives another document".to_owned());
    }
    let bytes = if written.as_bytes() == file {
        "same bytes"
    } else if written == text {
        "same text, other bytes"
    } else {
        "same lines, other line endings"
    };
    Ok(BTreeSet::from([format!("{encoding}: {bytes}")]))
}

/// Decodes and encodes one Aimbeast file. The payload must stay the same, also
/// after compressing it again, and every property must be known.
fn check_save(class: &Class, file: &[u8]) -> Result<BTreeSet<String>, String> {
    let container = Container::read(file).map_err(|problem| problem.to_string())?;
    let object = SaveObject::decode(&container.payload, class);
    let object = object.map_err(|problem| problem.to_string())?;
    let payload = object.encode().map_err(|problem| problem.to_string())?;
    if payload != container.payload {
        return Err("the encoded payload differs".to_owned());
    }
    let written = container.write().map_err(|error| error.to_string())?;
    if Container::read(&written) != Ok(container) {
        return Err("reading the written file gives another payload".to_owned());
    }
    let game = find(class.extension).expect("the game is known");
    let text = game.describe(file, class.extension);
    let text = text.map_err(|problem| problem.to_string())?;
    let mut records = object.records.iter();
    match records.find(|record| matches!(record.value, Value::Raw(_))) {
        Some(record) => Err(format!("unknown property {}", record.name)),
        None => Ok(list_opaque_types(&text)),
    }
}

/// Lists the types that a description only shows as bytes.
fn list_opaque_types(text: &str) -> BTreeSet<String> {
    let types = text
        .lines()
        .filter_map(|line| line.split_once("Property] = "));
    let types = types.filter_map(|(start, _)| start.rsplit_once('['));
    let types = types.map(|(_, name)| format!("with undecoded {name}Property"));
    types.chain(["same payload".to_owned()]).collect()
}

/// Finds a file that a scenario needs: in its own folder, or in those of the
/// installed game.
fn find_part(game: &dyn Trainer, scenario: &Path, name: &FileName) -> Option<Vec<u8>> {
    let installed = find_corpus(game.extension())?.paths[0];
    let folders = game.part_folders().iter();
    let folders = folders.map(|folder| Path::new(installed).join(folder));
    let mut folders = scenario
        .parent()
        .map(Path::to_owned)
        .into_iter()
        .chain(folders);
    folders.find_map(|folder| fs::read(folder.join(name.to_string())).ok())
}

/// Converts one file to another game and back. The new file must have the schema
/// of a file from the game, every file that it needs must be there, and every
/// setting must be in the report, and so must be a reason for everything that a
/// player notices, which it also returns.
fn check_conversion(
    source: &Corpus,
    target: &str,
    schemas: &BTreeSet<Vec<String>>,
    path: &Path,
    file: &[u8],
) -> Result<(BTreeSet<String>, Vec<feel::Difference>), String> {
    let target = find(target).expect("the game is known");
    let game = find(source.extension).expect("the game is known");
    let settled = game.settled(file).map(|(file, _)| file);
    let file = settled.as_deref().unwrap_or(file);
    let find_file = |name: &_| find_part(game, path, name);
    let (new, report) = common::check_conversion(game, target, file, &find_file)?;
    let mut found = BTreeSet::new();
    if let Some(corpus) = find_corpus(target.extension()) {
        let schema = (corpus.describe_schema)(&new.content);
        if !schemas.is_empty() && !schemas.contains(&schema) {
            return Err("the schema differs from all files of the game".to_owned());
        }
        found = (corpus.check_parts)(&new)?;
    }
    check_report(&(source.list_settings)(file), &report, &find_file)?;
    let (kept, scenarios, reports) = common::check_round_trip(game, target, file, &find_file)?;
    let trip = drift::Trip {
        scenarios: &scenarios,
        reports: &reports,
    };
    let reasons = report.entries.iter().flat_map(|entry| {
        let outcome = entry.outcome();
        let reasons = entry.reasons.iter();
        reasons.map(move |reason| format!("{outcome}: {reason}"))
    });
    let kept = format!("There and back: {kept:2} settings kept");
    let start = starts::compare(&scenarios[0], &scenarios[1]).transpose();
    let start = start?.map(|start| format!("Start: the player {start}"));
    let found = found.into_iter().chain(start).chain(trip.differences());
    let new_files = common::find_in(&new);
    let files: [Option<FindFile>; 2] = if target.extension() == SCENARIO.extension {
        [None, Some(&new_files)]
    } else {
        [Some(&find_file), None]
    };
    let felt = feel::judge([&scenarios[0], &scenarios[1]], files, &report);
    if let Some(lost) = felt.iter().find(|it| !it.is_explained) {
        return Err(format!("the report has no reason for the {lost}"));
    }
    Ok((reasons.chain([kept]).chain(found).collect(), felt))
}

/// Tells whether a source in a report is a file that a scenario of Aimbeast needs, maybe with one of its events. The name of
/// a file may have an equals sign, like a setting.
fn is_part(source: &str, find_file: FindFile) -> bool {
    let file = source.split(": ").next().unwrap_or(source);
    CLASSES.iter().any(|class| {
        let stem = file.strip_suffix(class.extension);
        let stem = stem.and_then(|stem| stem.strip_suffix('.'));
        let name = stem.and_then(|stem| FileName::new(stem, class.extension));
        name.is_some_and(|name| find_file(&name).is_some())
    })
}

/// Checks that everything in a file is either counted as a default or in an
/// entry.
fn check_report(
    settings: &BTreeSet<String>,
    report: &Report,
    find_file: FindFile,
) -> Result<(), String> {
    let sources = report.entries.iter().flat_map(|entry| &entry.sources);
    let sources = sources.filter(|source| !is_part(source, find_file));
    let found = sources.filter_map(|source| match source.split_once(']') {
        Some((kind, _)) if kind.starts_with('[') => Some(format!("{kind}]")),
        _ => Some(source.split_once('=')?.0.to_lowercase()),
    });
    let found: BTreeSet<_> = found.collect();
    if found.is_subset(settings) && found.len() + report.defaults == settings.len() {
        Ok(())
    } else {
        Err(format!("settings are missing in the report:\n{report}"))
    }
}

/// Returns the text of a `.sce` file that is known to be valid.
fn read_sce(file: &[u8]) -> Cow<'_, str> {
    decode_text(file).expect("the file is valid").1
}

/// Parses the text of such a file.
fn parse_sce(text: &str) -> Document<'_> {
    Document::parse(text).expect("the file is valid")
}

/// Lists the keys of the top-level settings and the kinds of sections.
fn list_sce_settings(file: &[u8]) -> BTreeSet<String> {
    let text = read_sce(file);
    let document = parse_sce(&text);
    let sections = document.sections.iter();
    let kinds = sections.map(|section| format!("[{}]", section.name));
    let keys = describe_sce_schema(file).into_iter();
    let keys = keys.map(|key| key.to_lowercase());
    keys.chain(kinds).chain(["[Map Data]".to_owned()]).collect()
}

/// Lists the keys of the top-level settings in their order.
fn describe_sce_schema(file: &[u8]) -> Vec<String> {
    let text = read_sce(file);
    let lines = parse_sce(&text).top.into_iter();
    let keys = lines.filter_map(|line| match line {
        Line::Pair { key, .. } => Some(key.into_owned()),
        Line::Other(_) => None,
    });
    keys.collect()
}

/// Returns the parts of a list in a setting, without empty ones.
fn parts<'a>(lines: &'a [Line], key: &str) -> Vec<&'a str> {
    let values = lines.iter().filter_map(|line| match line {
        Line::Pair { key: found, value } if found == key => Some(value.split(';')),
        _ => None,
    });
    values.flatten().filter(|part| !part.is_empty()).collect()
}

/// Checks that every name in a new scenario is the one of a section, that all
/// sections are needed, and that the map has room for everyone. It returns what is
/// worth counting.
fn check_kovaaks_profiles(new: &NewScenario) -> Result<BTreeSet<String>, String> {
    let text = read_sce(&new.content);
    let document = parse_sce(&text);
    let top = parts(&document.top, "BotCharacters").into_iter();
    let mut needed: BTreeSet<String> = top
        .map(|file| match file.rsplit_once('.') {
            Some((name, "bot")) => format!("[Bot Profile] {name}"),
            Some((name, "rot")) => format!("[Bot Rotation Profile] {name}"),
            _ => format!("the file {file}"),
        })
        .collect();
    needed.insert("[Aim Profile] Default".to_owned());
    let listed: BTreeSet<_> = parts(&document.top, "BotCharacters").into_iter().collect();
    let mut characters = BTreeSet::new();
    let add = |needed: &mut BTreeSet<String>, kind: &str, lines: &[Line], key: &str| {
        let names = parts(lines, key).into_iter();
        needed.extend(names.map(|name| format!("[{kind}] {name}")));
    };
    for key in ["PlayerCharacters", "PlayerProfile"] {
        add(&mut needed, "Character Profile", &document.top, key);
    }
    for Section { name, lines } in &document.sections {
        match name.as_ref() {
            "Bot Profile" => {
                add(&mut needed, "Character Profile", lines, "CharacterProfile");
                add(&mut needed, "Dodge Profile", lines, "DodgeProfileNames");
                add(&mut needed, "Aim Profile", lines, "AimingProfileNames");
                characters.extend(parts(lines, "CharacterProfile"));
            }
            "Bot Rotation Profile" => add(&mut needed, "Bot Profile", lines, "ProfileNames"),
            "Character Profile" => {
                add(&mut needed, "Weapon Profile", lines, "WeaponProfileNames");
                let abilities = parts(lines, "AbilityProfileNames").into_iter();
                needed.extend(abilities.map(|file| match file.strip_suffix(".abilmov") {
                    Some(name) => format!("[Movement Ability Profile] {name}"),
                    None => format!("the ability {file}"),
                }));
            }
            _ => {}
        }
    }
    let sections = document.sections.iter();
    let found = sections.map(|section| {
        let name = parts(&section.lines, "Name").join(";");
        format!("[{}] {name}", section.name)
    });
    let found: Vec<_> = found.collect();
    let unique: BTreeSet<_> = found.iter().cloned().collect();
    if unique.len() != found.len() || unique != needed {
        return Err(format!(
            "the sections are {found:?}, but {needed:?} are needed"
        ));
    }
    if let Some(file) = parts(&document.top, "AddedBots")
        .into_iter()
        .find(|file| !listed.contains(file))
    {
        return Err(format!("{file} is not in BotCharacters"));
    }
    check_kovaaks_map(&new.content, &document, &characters)
}

/// Checks that the map has a place for the player and for every bot. Returns how
/// large it is, and what is wrong with the player's place.
fn check_kovaaks_map(
    file: &[u8],
    document: &Document,
    characters: &BTreeSet<&str>,
) -> Result<BTreeSet<String>, String> {
    let Map::Json(text) = &document.map else {
        return Err("the map is no JSON".to_owned());
    };
    for name in permitted(text) {
        if !characters.contains(name) {
            return Err(format!("{name} has a spawn point but is no bot"));
        }
    }
    let game = find("sce").expect("the game is known");
    let (scenario, _) = game
        .read(file, "File", &find_nothing)
        .map_err(|error| error.to_string())?;
    let map = scenario.geometry.ok_or("the map cannot be read")?.value;
    let [player] = map.player_spawns.as_slice() else {
        return Err(format!("the player has {} places", map.player_spawns.len()));
    };
    let mut kinds = scenario.bots.value.kinds.iter();
    let places: Vec<_> = map.spawn_groups.iter().flat_map(|it| &it.bots).collect();
    if let Some(lost) = kinds.find(|kind| !places.contains(&&kind.name)) {
        return Err(format!("{} has no spawn point", lost.name));
    }
    let hitbox = scenario.player.ok_or("the player is missing")?.value;
    let half = hitbox.character.hitbox.height / 2.0;
    let mut outcomes = BTreeSet::from([format!(
        "Map: {} brushes",
        aimbeast_map::size_class(map.solids.len())
    )]);
    let place = player.position;
    let obstacles = Obstacles::of(&map).column(place.x, place.y);
    if obstacles
        .iter()
        .any(|it| it.min < place.z + half - 1.0 && it.max > place.z - half + 1.0)
    {
        outcomes.insert("Map: the player is in a brush".to_owned());
    }
    if !obstacles.iter().any(|it| it.min < place.z - half) {
        outcomes.insert("Map: there is nothing below the player".to_owned());
    }
    Ok(outcomes)
}

/// Lists the characters that the spawn points of a map name.
fn permitted(map: &str) -> BTreeSet<&str> {
    let mut lines = map.lines();
    let mut found = BTreeSet::new();
    while let Some(line) = lines.next() {
        if line.contains("\"PermittedCharacterProfiles\"") {
            let value = lines.next().unwrap_or_default();
            let value = value
                .trim()
                .trim_start_matches("\"value\": ")
                .trim_matches('"');
            found.extend(value.split(',').filter(|name| !name.is_empty()));
        }
    }
    found
}

/// Decodes an Aimbeast file that is known to be valid.
fn parse_save(class: &Class, file: &[u8]) -> SaveObject {
    let container = Container::read(file).expect("the file is valid");
    SaveObject::decode(&container.payload, class).expect("the file is valid")
}

/// Movement profile that the game itself has.
const SHIPPED_MOVEMENT: &str = "FAST STRAFES 01";

/// Weapon that the game itself has.
const SHIPPED_WEAPON: &str = "PISTOL";

/// Layouts of the newest installed files, by extension. Those of maps depend on
/// the number of blocks, so they have their own check.
static NEWEST: LazyLock<BTreeMap<&str, BTreeSet<Vec<String>>>> = LazyLock::new(|| {
    let classes = CLASSES
        .iter()
        .filter(|class| class.extension != MAP.extension);
    classes
        .map(|class| (class.extension, newest_schemas(class)))
        .collect()
});

/// Version of the game for which AimPort writes its files. Newer ones have more records and still read these.
const WRITTEN_VERSION: f32 = 1.8;

/// Tells whether a newer version of the game than [`WRITTEN_VERSION`] has written a file.
fn is_newer(class: &Class, file: &[u8]) -> bool {
    let object = parse_save(class, file);
    let mut records = object.records.iter();
    let version = records.find(|record| record.name.to_string() == "GameVersion");
    version.is_some_and(|it| matches!(it.value, Value::Float(version) if version > WRITTEN_VERSION))
}

/// Collects the layouts with the most records of all installed files that the game has written, but no newer version of it. Conversions by AimPort are
/// no model for that.
fn newest_schemas(class: &Class) -> BTreeSet<Vec<String>> {
    let files = find_files(&AIMBEAST_PATHS, class.extension).into_iter();
    let is_own = |file: &PathBuf| {
        let name = file.file_name().unwrap_or_default();
        replay::known::is_own(&name.to_string_lossy())
    };
    let files = files.filter(|file| !is_own(file));
    let files = files.map(|file| fs::read(file).expect("the file is readable"));
    let files = files.filter(|file| !is_newer(class, file));
    let mut schemas: BTreeSet<_> = files.map(|file| usual_schema(class, &file)).collect();
    let most = schemas.iter().map(Vec::len).max();
    schemas.retain(|schema| Some(schema.len()) == most);
    schemas
}

/// Returns the layout of a file without the rare records.
fn usual_schema(class: &Class, file: &[u8]) -> Vec<String> {
    let mut schema = describe_save_schema(class, file);
    schema.retain(|record| !is_rare(record));
    schema
}

/// Records that the game reads, although no installed file has them, or only those of newer versions than the one that
/// AimPort writes
/// (docs/porting-open-questions.md, question 8, and docs/porting-followup.md, C-028). It reads those
/// for the times between two jumps when it loads a movement profile (`AB_M_BOT`, `InitLMP`), and those
/// about walls when it loads a bot (`Load Bot Config`). The longest time to reload only counts from version 2.1 on
/// (`AB_C_Trainer`, offsets 7281 to 7436). The longest time of a blink counts from version 2.0 on (C-031).
const RARE: [&str; 22] = [
    "BlinkDurationMax: Float",
    "JetpackOverrideAirControl: Bool",
    "JetpackAirControl: Float",
    "LR Swap Pause Chance: Float",
    "LR Swap Pause Time: Float",
    "LR Swap Pause Time Max: Float",
    "FB Swap Pause Chance: Float",
    "FB Swap Pause Time: Float",
    "FB Swap Pause Time Max: Float",
    "JumpTimerMax: Float",
    "InAirJumpTimer: Float",
    "InAirJumpTimerMax: Float",
    "RefillAmmoOnHitAmount: Int",
    "RefillAmmoOnKillAmount: Int",
    "ReloadTimeMax: Float",
    "Left Wall Detection Range: Float",
    "Right Wall Detection Range: Float",
    "Forward Wall Detection Range: Float",
    "Back Wall Detection Range: Float",
    "Up Wall Detection Range: Float",
    "Down Wall Detection Range: Float",
    "Wall Detection Horizontal Force Swap Threshold: Float",
];

/// Ends of the records for the own time of each movement profile, which the game also reads
/// although no installed file has them (docs/porting-followup.md, C-013).
const RARE_TIMES: [&str; 3] = [
    "OverrideSwapTime: Bool",
    "SwapTimeMin: Float",
    "SwapTimeMax: Float",
];

/// Tells whether the game reads a record that most installed files don't have.
fn is_rare(record: &str) -> bool {
    let is_time = |number| {
        let end = record.strip_prefix(&format!("MovementProfile{number:02}"));
        end.is_some_and(|end| RARE_TIMES.contains(&end))
    };
    RARE.contains(&record) || (1..=10).any(is_time)
}

/// Checks that the files of a new scenario have the newest layout, that each
/// name in them is the one of a file that is there or that the game has, and
/// that all files are needed. It returns what the check of the map found.
fn check_aimbeast_parts(new: &NewScenario) -> Result<BTreeSet<String>, String> {
    let mut needed = BTreeSet::new();
    let mut found = BTreeSet::new();
    let scenario = parse_save(&SCENARIO, &new.content);
    for name in names(&scenario, "Bots") {
        needed.insert(format!("{name}.bot"));
    }
    for name in names(&scenario, "CharacterProfile") {
        needed.insert(format!("{name}.char"));
    }
    for name in names(&scenario, "Map") {
        needed.insert(format!("{name}.map"));
    }
    for part in &new.parts {
        let mut classes = CLASSES.iter();
        let class = classes.find(|class| class.extension == part.extension);
        let class = class.expect("the kind of file is known");
        if class.extension == MAP.extension {
            let groups = aimbeast_map::numbers(&scenario, "BotsGroups")?;
            found = aimbeast_map::check(&parse_save(class, &part.content), &groups)?;
            continue;
        }
        let schema = usual_schema(class, &part.content);
        let newest = &NEWEST[part.extension];
        if !newest.is_empty() && !newest.contains(&schema) {
            return Err(format!("{} has another layout", part.file_name()));
        }
        let object = parse_save(class, &part.content);
        if part.extension == CHARACTER.extension {
            let weapons = names(&object, "Weapon");
            needed.extend(weapons.iter().map(|name| format!("{name}.weap")));
        }
        if part.extension == BOT.extension {
            let weapons = names(&object, "Weapon");
            if shoots(&object) {
                needed.extend(weapons.iter().map(|name| format!("{name}.weap")));
            } else if weapons != [SHIPPED_WEAPON] {
                return Err(format!("{} has a weapon", part.file_name()));
            }
            let profiles =
                (1..=10).flat_map(|it| names(&object, &format!("MovementProfile{it:02}")));
            let profiles = profiles.filter(|name| name != SHIPPED_MOVEMENT);
            needed.extend(profiles.map(|name| format!("{name}.lmp")));
        }
    }
    let files: BTreeSet<_> = new.parts.iter().map(|part| part.file_name()).collect();
    if files == needed {
        Ok(found)
    } else {
        Err(format!(
            "the files are {files:?}, but {needed:?} are needed"
        ))
    }
}

/// Tells whether a bot shoots, which then needs the file of its weapon.
fn shoots(bot: &SaveObject) -> bool {
    let mut records = bot.records.iter();
    records.any(|record| {
        record.name.to_string() == "CanShoot?" && matches!(record.value, Value::Bool(true))
    })
}

/// Returns the texts in a record.
fn names(object: &SaveObject, key: &str) -> Vec<String> {
    let mut records = object.records.iter();
    let record = records.find(|record| record.name.to_string() == key);
    match &record.expect("the record is there").value {
        Value::Str(name) => vec![name.to_string()],
        Value::Strs(names) => names.iter().map(ToString::to_string).collect(),
        _ => panic!("{key} is no text"),
    }
}

/// Lists the names of the records.
fn list_scen_settings(file: &[u8]) -> BTreeSet<String> {
    let records = parse_save(&SCENARIO, file).records.into_iter();
    records
        .map(|record| record.name.to_string().to_lowercase())
        .collect()
}

/// Describes the name and type of each record, in their order.
fn describe_save_schema(class: &Class, file: &[u8]) -> Vec<String> {
    let describe = |value: &Value| match value {
        Value::Bool(_) => "Bool".to_owned(),
        Value::Int(_) => "Int".to_owned(),
        Value::Float(_) => "Float".to_owned(),
        Value::Str(_) => "Str".to_owned(),
        Value::Vector(_) => "Vector".to_owned(),
        Value::Ints(_) => "Ints".to_owned(),
        Value::Floats(_) => "Floats".to_owned(),
        Value::Strs(_) => "Strs".to_owned(),
        Value::Structs(array) => describe_structs(array),
        Value::Raw(_) => "Raw".to_owned(),
    };
    let records = parse_save(class, file).records.into_iter();
    records
        .map(|record| format!("{}: {}", record.name, describe(&record.value)))
        .collect()
}

/// Describes a struct array with the fields of all its elements. How many structs without fields a list has, such as
/// the points of a recoil pattern, is no part of the layout.
fn describe_structs(array: &StructArray) -> String {
    let describe = |tag: &Tag| {
        let kind = match &tag.value {
            TagValue::Bool(_) => "Bool".to_owned(),
            TagValue::Point(_) => "Vector2D".to_owned(),
            TagValue::Vector(_) => "Vector".to_owned(),
            TagValue::Rotator(_) => "Rotator".to_owned(),
            TagValue::Quat(_) => "Quat".to_owned(),
            TagValue::Transform(_) => "Transform".to_owned(),
            TagValue::Str(_) => "Str".to_owned(),
            TagValue::Int(_) => "Int".to_owned(),
            TagValue::Float(_) => "Float".to_owned(),
            TagValue::Structs(array) => describe_structs(array),
            TagValue::Opaque { .. } => "Opaque".to_owned(),
        };
        format!("{}[{}]: {kind}", tag.name, tag.array_index)
    };
    let is_bare = |tags: &&Vec<Tag>| tags.iter().any(|tag| tag.name.to_string().is_empty());
    let elements = array.elements.iter().filter(|tags| !is_bare(tags));
    let elements: Vec<Vec<_>> = elements
        .map(|tags| tags.iter().map(describe).collect())
        .collect();
    format!(
        "{}[{}] {} {:?} {elements:?}",
        array.name, array.array_index, array.struct_name, array.guid
    )
}

/// Finds the installed scenarios of a game.
fn find_corpus(extension: &str) -> Option<&'static Corpus> {
    CORPORA.iter().find(|corpus| corpus.extension == extension)
}

/// Collects the schemas of all installed files of a game.
fn installed_schemas(extension: &str) -> BTreeSet<Vec<String>> {
    let mut schemas = BTreeSet::new();
    if let Some(corpus) = find_corpus(extension) {
        for file in find_files(corpus.paths, extension) {
            let file = fs::read(file).expect("the file is readable");
            schemas.insert((corpus.describe_schema)(&file));
        }
    }
    schemas
}

/// Every installed file can be converted to every other game and back.
#[test]
#[ignore = "reads the installed scenarios of all games"]
fn corpora_convert() {
    let mut checked = 0;
    for target in TRAINERS {
        let extension = target.extension();
        let schemas = installed_schemas(extension);
        for source in CORPORA.iter().filter(|it| it.extension != extension) {
            println!("to {}:", target.name());
            let felt = Mutex::new(Vec::new());
            checked += check_corpus(source.paths, source.extension, |path, file| {
                let (found, differences) =
                    check_conversion(source, extension, &schemas, path, file)?;
                let name = path.file_stem().unwrap_or_default().to_string_lossy();
                let mut felt = felt.lock().expect("no check panics");
                felt.push((name.into_owned(), differences));
                Ok(found)
            });
            let mut felt = felt.into_inner().expect("no check panics");
            felt.sort_by(|(one, _), (other, _)| one.cmp(other));
            println!("{}", feel::summarize(&felt));
        }
    }
    assert!(ONLY.is_none() || checked > 0, "no scenario has {:?}", *ONLY);
}

/// The targets of every installed scenario move like those of its conversion, as far as somebody who stands still sees that. This takes about 10 minutes.
#[test]
#[ignore = "plays the installed scenarios of KovaaKs"]
fn targets_look_alike() {
    let games = ["sce", "scen"].map(|extension| find(extension).expect("the game is known"));
    let memory = Memory::open("looks");
    check_corpus(&KOVAAKS_PATHS, "sce", |path, file| {
        let find = |name: &FileName| find_part(games[0], path, name);
        sight::check(&memory, games, path, file, &find)
    });
}

/// Every installed scenario whose bot glides along a line in its conversion is played for a whole run. The bot has to stay on that line and to turn around as often as in the source, or a run that is a bit shorter or longer.
#[test]
#[ignore = "plays the installed scenarios of KovaaKs"]
fn bots_stay_on_their_lines() {
    let games = ["sce", "scen"].map(|extension| find(extension).expect("the game is known"));
    check_corpus(&KOVAAKS_PATHS, "sce", |path, file| {
        let find = |name: &FileName| find_part(games[0], path, name);
        sight::lines::check(games, file, &find)
    });
}

/// Prints in how many scenarios of a game each of [`sense::NAMES`] is true, and returns those that
/// are not true often enough.
fn check_sense(corpus: &Corpus) -> Vec<String> {
    let game = find(corpus.extension).expect("the game is known");
    let read = |path: PathBuf| {
        let file = fs::read(&path).expect("the file is readable");
        let scenario = game.read(&file, "File", &|name| find_part(game, &path, name));
        sense::check(&scenario.expect("the file is valid").0)
    };
    let files = find_files(corpus.paths, corpus.extension).into_iter();
    let found: Vec<_> = files.filter_map(read).collect();
    let mut failures = Vec::new();
    for (index, (name, least)) in sense::NAMES.iter().zip(corpus.least_sense).enumerate() {
        let known: Vec<_> = found.iter().filter_map(|checks| checks[index]).collect();
        let sensible = known.iter().filter(|is_true| **is_true).count();
        let share = sensible as f64 / known.len().max(1) as f64;
        let line = format!("{sensible} of {} ({share:.3}): {name}", known.len());
        println!("  {line}");
        if !known.is_empty() && share < least {
            failures.push(format!("{}: {line}, not {least}", game.name()));
        }
    }
    failures
}

/// What each game says about its installed scenarios makes sense. A wrong reading can survive a
/// conversion there and back, but it cannot make so many scenarios playable.
#[test]
#[ignore = "reads the installed scenarios of all games"]
fn readings_make_sense() {
    let failures = CORPORA.iter().flat_map(|corpus| {
        println!("{}:", corpus.extension);
        check_sense(corpus)
    });
    let failures: Vec<_> = failures.collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Converts a scenario and compares how both play.
fn replay(
    game: &dyn Trainer,
    target: &dyn Trainer,
    path: &Path,
) -> Result<replay::Outcome, String> {
    let file = fs::read(path).expect("the file is readable");
    let find_file = |name: &_| find_part(game, path, name);
    let (new, report) = common::check_conversion(game, target, &file, &find_file)?;
    let new_files = common::find_in(&new);
    replay::compare(
        (game.extension(), &file, &find_file),
        (target.extension(), &new.content, &new_files),
        common::lift(&report),
    )
}

/// The builder can copy every installed scenario without changing anything, and items stay where they are put.
#[test]
#[ignore = "reads the installed scenarios of all games"]
fn copies_are_the_same() {
    for corpus in &CORPORA {
        let game = find(corpus.extension).expect("the game is known");
        println!("{}:", game.name());
        check_corpus(corpus.paths, corpus.extension, |path, file| {
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            drafts::check(game, file, &name, &|name| find_part(game, path, name))
        });
    }
}

/// Does something with every file, with all cores that are free, and returns the results in the same
/// order.
fn for_all<T: Send>(files: &[PathBuf], work: impl Fn(&Path) -> T + Sync) -> Vec<T> {
    in_parallel(files, |file| work(file))
}

/// Every installed scenario plays like its conversion, as far as the code of both games tells it
/// (see [`replay`]).
#[test]
#[ignore = "reads the installed scenarios of all games"]
fn conversions_play_the_same() {
    let mut failures = Vec::new();
    for source in &CORPORA {
        let game = find(source.extension).expect("the game is known");
        let mut files = find_files(source.paths, source.extension);
        files.retain(|file| is_chosen(file, &fs::read(file).expect("the file is readable")));
        for target in TRAINERS
            .iter()
            .filter(|it| it.extension() != source.extension)
        {
            let compared = for_all(&files, |path| {
                let name = path.file_stem().unwrap_or_default().to_string_lossy();
                (name.into_owned(), replay(game, *target, path))
            });
            let mut outcomes = Vec::new();
            for (name, outcome) in compared {
                match outcome {
                    Ok(outcome) => outcomes.push((name, outcome)),
                    Err(error) => failures.push(format!("{name}: {error}")),
                }
            }
            let limits = if target.extension() == SCENARIO.extension {
                &TO_AIMBEAST
            } else {
                &TO_KOVAAKS
            };
            println!("{} scenarios to {}:", outcomes.len(), target.name());
            for (line, count) in limits.count(&outcomes) {
                println!("  {count} {line}");
            }
            failures.extend(limits.judge(&outcomes));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Shows each installed scenario of Aimbeast for a moment and prints which ones are refused because of missing files. Each file that a refusal names must really be missing, or be one that
/// nobody can read (docs/app.md, "Files that are missing").
#[test]
#[ignore = "reads the installed Aimbeast scenarios"]
fn only_scenarios_without_files_are_refused() {
    let game = find(SCENARIO.extension).expect("the game is known");
    let paths = find_files(&AIMBEAST_PATHS, SCENARIO.extension);
    let refused = for_all(&paths, |path| {
        let file = fs::read(path).expect("the file is readable");
        let find_file = |name: &FileName| find_part(game, path, name);
        let mut talk = |_| -> Later<_> { Box::pin(ready(None)) };
        let show = Show::Play {
            seed: 1,
            talk: &mut talk,
        };
        let scene = finish(game.play(&file, "File", &find_file, show));
        let problem = scene.expect("it ends at once").err()?.to_string();
        let files = problem.split_once("damaged: ");
        let files = files.and_then(|(_, rest)| rest.rsplit_once(". Aimbeast"));
        let files = files.map_or("", |(files, _)| files).split(", ");
        let is_there = |name: &str| {
            let name = name.split(" (for ").next()?;
            let (name, extension) = name.rsplit_once('.')?;
            let mut known = game.part_extensions().iter();
            let extension = known.find(|known| **known == extension)?;
            let file = find_file(&FileName::new(name, extension)?)?;
            game.check(&file, extension).ok()
        };
        let is_wrong = files.into_iter().any(|name| is_there(name).is_some());
        Some((path.display().to_string(), problem, is_wrong))
    });
    let refused: Vec<_> = refused.into_iter().flatten().collect();
    println!("{} of {} are refused", refused.len(), paths.len());
    for (path, problem, _) in &refused {
        println!("{path}: {problem}");
    }
    assert!(refused.iter().all(|(_, _, is_wrong)| !is_wrong));
}

/// Runs of a scenario that are measured to compare how its bots look.
const RUNS: u64 = 4;

/// Scenarios of Aimbeast whose bots are closer to the source with recordings than with random movement.
const CLOSER: [&str; 5] = [
    "HELL TRACK 180",
    "HUMAN MID TRACKING APEX",
    "MAJESTIC TRACKING",
    "MCL",
    "SUMO AIR TS 180 V2 (EZ) - RANKED",
];

/// Plays a scenario, and returns how many degrees its bots move to the sides in a second, and how far around
/// their middle.
fn look(game: &dyn Trainer, file: &[u8], find_file: FindFile) -> [f64; 2] {
    let (mut way, mut width, mut lives) = (0.0, 0.0, 0.0);
    for seed in 0..RUNS {
        let wish = Wish {
            time: 60.0,
            life: None,
            seed,
            frames: None,
            is_plain: false,
            is_uneven: false,
        };
        let scene = finish(game.play(file, "File", find_file, Show::Watch(wish)));
        let scene = scene.expect("nobody plays").expect("the file is valid");
        for track in &scene.tracks {
            let angles = angles(&scene, track);
            let count = angles.len().max(1) as f64;
            let mean = angles.iter().sum::<f64>() / count;
            let steps = angles.windows(2).map(|pair| (pair[1] - pair[0]).abs());
            way += steps.sum::<f64>() * scene.rate / count;
            width += (angles
                .iter()
                .map(|it| (it - mean).whole_power(2))
                .sum::<f64>()
                / count)
                .sqrt();
            lives += 1.0;
        }
    }
    [way / lives, width / lives]
}

/// Returns the direction of a bot in each moment, seen by the player, in degrees that go on beyond a full turn.
/// Where another bot takes its place, they go on from the last one.
fn angles(scene: &Scene, track: &[f32]) -> Vec<f64> {
    let there = track.chunks(6).filter(|moment| moment[0] >= 0.0);
    let seen = there.map(|moment| {
        let [x, y] = [1, 2].map(|axis| f64::from(moment[axis] - scene.eyes[axis - 1]));
        y.arctangent_over(x).to_degrees()
    });
    let seen: Vec<_> = seen.collect();
    let turns = seen.windows(2).map(|pair| {
        let turn = (pair[1] - pair[0] + 540.0).rem_euclid(360.0) - 180.0;
        if turn.abs() < 20.0 { turn } else { 0.0 }
    });
    let sums = turns.scan(0.0, |sum, turn| {
        *sum += turn;
        Some(*sum)
    });
    sums.collect()
}

/// Returns by which share the look of bots differs from that of the source.
fn gap(old: [f64; 2], new: [f64; 2]) -> f64 {
    let shares = [0, 1].map(|index| (new[index] - old[index]).abs() / old[index]);
    (shares[0] + shares[1]) / 2.0
}

/// With the option for recordings, the bots that repeat recorded movement in Aimbeast get closer to it in the
/// scenarios of [`CLOSER`]. In others, random movement is closer, because recordings do not turn around at walls. The
/// test prints all of them.
#[test]
#[ignore = "reads the installed Aimbeast scenarios"]
fn recordings_come_closer() {
    let [from, to] = [SCENARIO.extension, KOVAAKS].map(|it| find(it).expect("the game is known"));
    let options = Options {
        effort: Effort::Usual,
        choices: Choices::default().with(Choice::Recordings, true),
    };
    let looks = for_all(&find_files(&AIMBEAST_PATHS, SCENARIO.extension), |path| {
        let file = fs::read(path).expect("the file is readable");
        let find_file = |name: &FileName| find_part(from, path, name);
        let (scenario, _) = from.read(&file, "File", &find_file).ok()?;
        if !to.can_record(&scenario) {
            return None;
        }
        let new = convert(from, to, &file, "File", "File", &find_file, options);
        let new = new.expect("the scenario converts").0;
        assert!(!new.parts.is_empty(), "{}: no recordings", path.display());
        let own = |name: &FileName| {
            let mut parts = new.parts.iter();
            let part = parts.find(|part| part.file_name() == name.to_string());
            part.map(|part| part.content.clone())
        };
        let random = convert(from, to, &file, "File", "File", &find_file, Effort::Usual);
        let random = random.expect("the scenario converts").0;
        let old = look(from, &file, &find_file);
        let random = gap(old, look(to, &random.content, &find_nothing));
        let recorded = gap(old, look(to, &new.content, &own));
        let name = path.file_stem()?.to_string_lossy().into_owned();
        Some((name, random, recorded))
    });
    let mut failures = Vec::new();
    for (name, random, recorded) in looks.into_iter().flatten() {
        println!("{random:.2} at random, {recorded:.2} recorded: {name}");
        if CLOSER.contains(&name.as_str()) && recorded >= random {
            failures.push(format!("{name}: {recorded:.2} instead of {random:.2}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Returns how far the heights of the targets of a scenario are apart without the highest and the lowest ones, and how fast they go up or down on average. The runs
/// begin with this seed.
fn rises(game: &dyn Trainer, file: &[u8], find_file: FindFile, first: u64) -> [f64; 2] {
    let (mut heights, mut way, mut steps) = (Vec::new(), 0.0, 0.0);
    for seed in first..first + RUNS {
        let wish = Wish {
            time: 60.0,
            life: None,
            seed,
            frames: None,
            is_plain: false,
            is_uneven: false,
        };
        let scene = finish(game.play(file, "File", find_file, Show::Watch(wish)));
        let scene = scene.expect("nobody plays").expect("the file is valid");
        for track in &scene.tracks {
            let is_target =
                |moment: &[f32]| moment[0] >= 0.0 && !scene.bots[moment[0] as usize].is_helper;
            let moments = track
                .chunks(6)
                .map(|it| is_target(it).then(|| f64::from(it[3])));
            let moments = Vec::from_iter(moments);
            heights.extend(moments.iter().flatten());
            let pairs = moments.windows(2).filter_map(|pair| pair[0].zip(pair[1]));
            let ways = Vec::from_iter(pairs.map(|(from, to)| (to - from).abs()));
            way += ways.iter().sum::<f64>() * scene.rate;
            steps += ways.len() as f64;
        }
    }
    heights.sort_by(f64::total_cmp);
    let at = |share: f64| heights[((heights.len() - 1) as f64 * share) as usize];
    [at(0.95) - at(0.05), way / f64::max(steps, 1.0)]
}

/// Returns by which share the heights and the speed up and down of a scenario with pushed bots differ from those of its own other runs, of a conversion with the
/// formula and of one with the search. There is nothing if it has no such bots.
fn pushed_gaps(path: &Path) -> Option<[f64; 3]> {
    let file = fs::read(path).expect("the file is readable");
    let [from, to] = [KOVAAKS, SCENARIO.extension].map(|it| find(it).expect("the game is known"));
    replay::has_pushed(&file)
        .is_ok_and(|has_any| has_any)
        .then_some(())?;
    let own = rises(from, &file, &find_nothing, 0);
    let other = rises(from, &file, &find_nothing, RUNS);
    let [formula, search] = [Effort::Quick, Effort::Usual].map(|effort| {
        let new = convert(from, to, &file, "File", "File", &find_nothing, effort);
        let new = new.expect("the scenario converts").0;
        let find_part = |name: &FileName| {
            let mut parts = new.parts.iter();
            let part = parts.find(|part| part.file_name() == name.to_string());
            part.map(|part| part.content.clone())
        };
        rises(to, &new.content, &find_part, 0)
    });
    Some([other, formula, search].map(|it| gap(own, it)))
}

/// Scenarios whose pushed bots do not get closer with the search yet (docs/known-gaps.md, "Built, but only close").
const STILL_OFF: [&str; 6] = [
    "AmareRawControl Easy",
    "Leisphere Easy Small & Slow",
    "VT Pasu Novice S5",
    "VT Pasu Novice S5 Tracking",
    "WhisphereRawControl Larger + Slowed",
    "cloverRawControl",
];

/// Bots that others push in KovaaKs go up and down more like there with the search than with the formula. The simulations of both games play them. The search may only be
/// farther off by as much as the source differs from itself, which is chance.
#[test]
#[ignore = "reads the installed KovaaKs scenarios"]
fn searches_bring_pushed_bots_closer() {
    let files = find_files(&KOVAAKS_PATHS, KOVAAKS);
    let played = for_all(&files, |path| {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        Some((name.into_owned(), pushed_gaps(path)?))
    });
    let played = Vec::from_iter(played.into_iter().flatten());
    let mut worse = Vec::new();
    for (name, [chance, formula, search]) in &played {
        println!("{chance:.2} by chance, {formula:.2} formula, {search:.2} search: {name}");
        if search > &(formula + chance) && !STILL_OFF.contains(&name.as_str()) {
            worse.push(format!("{name}: {search:.2} instead of {formula:.2}"));
        }
    }
    let medians = [0, 1, 2].map(|index| {
        let mut all = Vec::from_iter(played.iter().map(|(_, gaps)| gaps[index]));
        all.sort_by(f64::total_cmp);
        all[all.len() / 2]
    });
    println!("{} scenarios, median {medians:.2?}", played.len());
    assert!(worse.is_empty(), "{}", worse.join("\n"));
    assert!(medians[2] < 0.7 * medians[1], "{medians:?}");
}

/// Every installed `.sce` file survives reading and writing.
#[test]
#[ignore = "reads the installed KovaaKs scenarios"]
fn kovaaks_corpus_round_trips() {
    check_corpus(&KOVAAKS_PATHS, "sce", check_sce);
}

/// Every installed file of Aimbeast survives reading and writing.
#[test]
#[ignore = "reads the installed Aimbeast files"]
fn aimbeast_corpus_round_trips() {
    for class in CLASSES {
        let check = |_: &Path, file: &[u8]| check_save(class, file);
        check_corpus(&AIMBEAST_PATHS, class.extension, check);
    }
}

/// The recorded tables are from the installed KovaaKs. They prove nothing about a newer one.
#[test]
#[ignore = "reads the installed program of KovaaKs"]
fn recorded_tables_are_from_the_installed_game() {
    check_tables("KovaaKs", RECORDED, &[KOVAAKS_PROGRAM], 0);
}

/// The tables about the bots and blocks of Aimbeast are from the installed game. Those about the player's
/// weapons, the score and projectiles are from an older export.
#[test]
#[ignore = "reads the installed files of Aimbeast"]
fn recorded_tables_are_from_the_installed_aimbeast() {
    check_tables("Aimbeast", RECORDED_AIMBEAST, &AIMBEAST_PAKS, 13);
}

/// Checks that the tables in a folder are from files of the installed game, except a number of
/// older ones that say so.
fn check_tables(game: &str, folder: &str, files: &[&str], most_older: usize) {
    if !files.iter().all(|file| Path::new(file).is_file()) {
        println!("not checked: {game} is not installed");
        return;
    }
    let installed: Vec<_> = files.iter().map(|file| sha256(file)).collect();
    let tables = fs::read_dir(folder).expect("the tables are there");
    let tables = tables.map(|table| table.expect("the folder is readable").path());
    let mut older = 0;
    for table in tables.filter(|table| table.is_file()) {
        let text = fs::read_to_string(&table).expect("the table is readable");
        let Some(sum) = recorded_in(&text) else {
            older += 1;
            continue;
        };
        let table = table.display();
        assert!(
            installed.iter().any(|installed| installed == sum),
            "{game} was updated, record the tables again: {table}"
        );
    }
    println!("not checked: {older} tables from an older export of {game}");
    assert!(
        older <= most_older,
        "too many tables are from an older export"
    );
}

/// Returns the SHA-256 of the file that a table or a JSON file was recorded from, if it names one. The
/// newest is the first.
fn recorded_in(table: &str) -> Option<&str> {
    let (_, rest) = table.split_once("(sha256 ")?;
    Some(rest.split_once(')')?.0)
}

/// Returns the SHA-256 of a file, which a tool of Windows finds out.
fn sha256(path: &str) -> String {
    let output = Command::new("certutil")
        .args(["-hashfile", path, "SHA256"])
        .output()
        .expect("Windows has certutil");
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let is_sum = |line: &&str| line.len() == 64 && line.chars().all(|it| it.is_ascii_hexdigit());
    let sum = text.lines().map(str::trim).find(is_sum);
    sum.expect("certutil shows the sum").to_owned()
}
