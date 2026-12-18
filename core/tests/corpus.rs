//! Runs the codecs and every conversion over the scenarios installed on this
//! computer. The files are only read. Each check passes with a note if its
//! folders are missing.
//!
//! Run with `cargo test --package aimport-core --test corpus -- --ignored --nocapture`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use aimport_core::games::aimbeast::format::{
    Container, SaveObject, StructArray, Tag, TagValue, Value,
};
use aimport_core::games::aimbeast::schema::{BOT, CHARACTER, CLASSES, Class, MAP, SCENARIO};
use aimport_core::games::kovaaks::format::{Document, Line, decode_text};
use aimport_core::games::{GAMES, NewScenario, find};
use aimport_core::report::Report;

mod aimbeast_map;
mod common;

/// KovaaKs scenario locations, the same as in `scripts/check_kovaaks.py`.
const KOVAAKS_PATHS: [&str; 4] = [
    r"C:\Program Files (x86)\Steam\steamapps\common\FPSAimTrainer\FPSAimTrainer\Saved\SaveGames\Scenarios",
    r"C:\Program Files (x86)\Steam\steamapps\common\FPSAimTrainer\FPSAimTrainer\Content\Application\Data\ModelTest.sce",
    r"C:\Program Files (x86)\Steam\steamapps\common\FPSAimTrainer\FPSAimTrainer\Saved\tmp",
    r"C:\Program Files (x86)\Steam\steamapps\workshop\content\824270",
];

/// Aimbeast scenario locations, the same as in `docs/aimbeast-scen-format.md`.
const AIMBEAST_PATHS: [&str; 2] = [
    r"C:\Program Files (x86)\Steam\steamapps\common\Aimbeast\Aimbeast\Trainer",
    r"C:\Program Files (x86)\Steam\steamapps\workshop\content\1100990",
];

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
}

/// The installed scenarios of each game.
static CORPORA: [Corpus; 2] = [
    Corpus {
        extension: "sce",
        paths: &KOVAAKS_PATHS,
        list_settings: list_sce_settings,
        describe_schema: describe_sce_schema,
        check_parts: |_| Ok(BTreeSet::new()),
    },
    Corpus {
        extension: "scen",
        paths: &AIMBEAST_PATHS,
        list_settings: list_scen_settings,
        describe_schema: |file| describe_save_schema(&SCENARIO, file),
        check_parts: check_aimbeast_parts,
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

/// Checks every file with an extension, prints how many had each outcome, and
/// fails if any check failed. A file may have several outcomes.
fn check_corpus(
    paths: &[&str],
    extension: &str,
    check: impl Fn(&[u8]) -> Result<BTreeSet<String>, String>,
) {
    let files = find_files(paths, extension);
    if files.is_empty() {
        println!("skipped: no .{extension} files are installed");
        return;
    }
    let mut outcomes = BTreeMap::<String, usize>::new();
    let mut failures = Vec::new();
    for file in &files {
        let bytes = fs::read(file).expect("the file is readable");
        match check(&bytes) {
            Ok(found) => {
                for outcome in found {
                    *outcomes.entry(outcome).or_default() += 1;
                }
            }
            Err(reason) => failures.push(format!("{}: {reason}", file.display())),
        }
    }
    println!(
        "{} .{extension} files, {} failed",
        files.len(),
        failures.len()
    );
    for (outcome, count) in outcomes {
        println!("  {count} {outcome}");
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Parses and writes one `.sce` file. The written text must equal the decoded
/// text, and reading it again must give the same document.
fn check_sce(file: &[u8]) -> Result<BTreeSet<String>, String> {
    let (encoding, text) = decode_text(file).map_err(|problem| problem.to_string())?;
    let document = Document::parse(&text).map_err(|problem| problem.to_string())?;
    let written = document.to_string();
    if written != text {
        return Err("the written text differs".to_owned());
    }
    let (_, reread) = decode_text(written.as_bytes()).map_err(|problem| problem.to_string())?;
    if Document::parse(&reread) != Ok(document) {
        return Err("reading the written file gives another document".to_owned());
    }
    let bytes = if written.as_bytes() == file {
        "same bytes"
    } else {
        "same text, other bytes"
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

/// Converts one file to another game and back. The new file must have the schema
/// of a file from the game, every file that it needs must be there, and every
/// setting must be in the report.
fn check_conversion(
    source: &Corpus,
    target: &str,
    schemas: &BTreeSet<Vec<String>>,
    file: &[u8],
) -> Result<BTreeSet<String>, String> {
    let target = find(target).expect("the game is known");
    let game = find(source.extension).expect("the game is known");
    let (new, report) = common::check_conversion(game, target, file)?;
    let mut found = BTreeSet::new();
    if let Some(corpus) = find_corpus(target.extension()) {
        let schema = (corpus.describe_schema)(&new.content);
        if !schemas.is_empty() && !schemas.contains(&schema) {
            return Err("the schema differs from all files of the game".to_owned());
        }
        found = (corpus.check_parts)(&new)?;
    }
    check_report(&(source.list_settings)(file), &report)?;
    let kept = common::check_round_trip(game, target, file)?;
    let reasons = report.entries.iter().flat_map(|entry| {
        let outcome = entry.outcome();
        let reasons = entry.reasons.iter();
        reasons.map(move |reason| format!("{outcome}: {reason}"))
    });
    let kept = format!("There and back: {kept:2} settings kept");
    Ok(reasons.chain([kept]).chain(found).collect())
}

/// Checks that everything in a file is either counted as a default or in an
/// entry.
fn check_report(settings: &BTreeSet<String>, report: &Report) -> Result<(), String> {
    let sources = report.entries.iter().flat_map(|entry| &entry.sources);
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

/// Parses a `.sce` file that is known to be valid.
fn parse_sce(file: &[u8]) -> Document {
    let (_, text) = decode_text(file).expect("the file is valid");
    Document::parse(&text).expect("the file is valid")
}

/// Lists the keys of the top-level settings and the kinds of sections.
fn list_sce_settings(file: &[u8]) -> BTreeSet<String> {
    let document = parse_sce(file);
    let sections = document.sections.iter();
    let kinds = sections.map(|section| format!("[{}]", section.name));
    let keys = describe_sce_schema(file).into_iter();
    let keys = keys.map(|key| key.to_lowercase());
    keys.chain(kinds).chain(["[Map Data]".to_owned()]).collect()
}

/// Lists the keys of the top-level settings in their order.
fn describe_sce_schema(file: &[u8]) -> Vec<String> {
    let lines = parse_sce(file).top.into_iter();
    let keys = lines.filter_map(|line| match line {
        Line::Pair { key, .. } => Some(key),
        Line::Other(_) => None,
    });
    keys.collect()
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

/// Collects the layouts with the most records of all installed files.
fn newest_schemas(class: &Class) -> BTreeSet<Vec<String>> {
    let files = find_files(&AIMBEAST_PATHS, class.extension).into_iter();
    let files = files.map(|file| fs::read(file).expect("the file is readable"));
    let mut schemas: BTreeSet<_> = files
        .map(|file| describe_save_schema(class, &file))
        .collect();
    let most = schemas.iter().map(Vec::len).max();
    schemas.retain(|schema| Some(schema.len()) == most);
    schemas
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
        let schema = describe_save_schema(class, &part.content);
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
            if names(&object, "Weapon") != [SHIPPED_WEAPON] {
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

/// Describes a struct array with the fields of all its elements.
fn describe_structs(array: &StructArray) -> String {
    let describe = |tag: &Tag| {
        let kind = match &tag.value {
            TagValue::Bool(_) => "Bool".to_owned(),
            TagValue::Vector(_) => "Vector".to_owned(),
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
    let elements = array.elements.iter();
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
    for target in GAMES {
        let extension = target.extension();
        let schemas = installed_schemas(extension);
        for source in CORPORA.iter().filter(|it| it.extension != extension) {
            println!("to {}:", target.name());
            check_corpus(source.paths, source.extension, |file| {
                check_conversion(source, extension, &schemas, file)
            });
        }
    }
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
        let check = |file: &[u8]| check_save(class, file);
        check_corpus(&AIMBEAST_PATHS, class.extension, check);
    }
}
