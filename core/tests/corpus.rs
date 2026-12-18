//! Runs both codecs over the scenarios installed on this computer. The files
//! are only read. Each check passes with a note if its folders are missing.
//!
//! Run with `cargo test --package aimport-core --test corpus -- --ignored --nocapture`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use aimport_core::convert::{Report, kovaaks_to_aimbeast};
use aimport_core::formats::aimbeast::{Container, Scenario, StructArray, Tag, TagValue, Value};
use aimport_core::formats::kovaaks::{Document, Line, decode_text};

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

/// Decodes and encodes one `.scen` file. The payload must stay the same, also
/// after compressing it again, and every property must be known.
fn check_scen(file: &[u8]) -> Result<BTreeSet<String>, String> {
    let container = Container::read(file).map_err(|problem| problem.to_string())?;
    let scenario = Scenario::decode(&container.payload).map_err(|problem| problem.to_string())?;
    let payload = scenario.encode().map_err(|problem| problem.to_string())?;
    if payload != container.payload {
        return Err("the encoded payload differs".to_owned());
    }
    let written = container.write().map_err(|error| error.to_string())?;
    if Container::read(&written) != Ok(container) {
        return Err("reading the written file gives another payload".to_owned());
    }
    let mut records = scenario.records.iter();
    match records.find(|record| matches!(record.value, Value::Raw(_))) {
        Some(record) => Err(format!("unknown property {}", record.name)),
        None => Ok(BTreeSet::from(["same payload".to_owned()])),
    }
}

/// Converts one `.sce` file. The result must survive writing and reading, have
/// the given schema, and every setting and section must be in the report.
fn check_conversion(file: &[u8], schema: &[String]) -> Result<BTreeSet<String>, String> {
    let (_, text) = decode_text(file).map_err(|problem| problem.to_string())?;
    let document = Document::parse(&text).map_err(|problem| problem.to_string())?;
    let (scenario, report) = kovaaks_to_aimbeast(&document).map_err(|error| error.to_string())?;
    let payload = scenario.encode().map_err(|problem| problem.to_string())?;
    let written = Container::from(payload).write();
    let written = written.map_err(|error| error.to_string())?;
    let container = Container::read(&written).map_err(|problem| problem.to_string())?;
    if Scenario::decode(&container.payload) != Ok(scenario.clone()) {
        return Err("reading the written file gives another scenario".to_owned());
    }
    if describe_schema(&scenario) != schema {
        return Err("the schema differs from a file of the game".to_owned());
    }
    check_report(&document, &report)?;
    let reasons = report.entries.iter().flat_map(|entry| {
        let outcome = entry.outcome();
        let reasons = entry.reasons.iter();
        reasons.map(move |reason| format!("{outcome}: {reason}"))
    });
    Ok(reasons.collect())
}

/// Checks that every setting is either counted as a default or in an entry,
/// and that every kind of section is in an entry.
fn check_report(document: &Document, report: &Report) -> Result<(), String> {
    let sources = || report.entries.iter().flat_map(|entry| &entry.sources);
    let keys = document.top.iter().filter_map(|line| match line {
        Line::Pair { key, .. } => Some(key.to_lowercase()),
        Line::Other(_) => None,
    });
    let keys: BTreeSet<_> = keys.collect();
    let settings = sources().filter(|source| !source.starts_with('['));
    let found: BTreeSet<_> = settings
        .filter_map(|source| Some(source.split_once('=')?.0.to_lowercase()))
        .collect();
    if !found.is_subset(&keys) || found.len() + report.defaults != keys.len() {
        return Err(format!("settings are missing in the report:\n{report}"));
    }
    let mut reasons = report.entries.iter().flat_map(|entry| &entry.reasons);
    if reasons.any(|reason| *reason == "its value has no effect") {
        return Err(format!("a rule did not report its setting:\n{report}"));
    }
    let kinds = document
        .sections
        .iter()
        .map(|section| section.name.as_str());
    let reported = |kind: &&str| {
        let start = format!("[{kind}]");
        sources().any(|source| source.starts_with(&start))
    };
    match kinds.chain(["Map Data"]).find(|kind| !reported(kind)) {
        Some(kind) => Err(format!("[{kind}] is missing in the report")),
        None => Ok(()),
    }
}

/// Describes the name and type of each record, in their order.
fn describe_schema(scenario: &Scenario) -> Vec<String> {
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
    let records = scenario.records.iter();
    records
        .map(|record| format!("{}: {}", record.name, describe(&record.value)))
        .collect()
}

/// Describes a struct array with the fields of all its elements.
fn describe_structs(array: &StructArray) -> String {
    let describe = |tag: &Tag| {
        let kind = match &tag.value {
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

/// Reads the schema of the installed scenario from the newest game version.
fn newest_schema() -> Option<Vec<String>> {
    let versions = find_files(&AIMBEAST_PATHS, "scen").into_iter().map(|file| {
        let bytes = fs::read(file).expect("the file is readable");
        let container = Container::read(&bytes).expect("the file is valid");
        let scenario = Scenario::decode(&container.payload).expect("the file is valid");
        let version = match scenario.records.last().map(|record| &record.value) {
            Some(Value::Float(version)) => *version,
            _ => 0.0,
        };
        (version, scenario)
    });
    let newest = versions.max_by(|(a, _), (b, _)| a.total_cmp(b));
    newest.map(|(_, scenario)| describe_schema(&scenario))
}

/// Every installed `.sce` file can be converted, to the schema of a file from
/// the game.
#[test]
#[ignore = "reads the installed scenarios of both games"]
fn kovaaks_corpus_converts() {
    match newest_schema() {
        Some(schema) => check_corpus(&KOVAAKS_PATHS, "sce", |file| {
            check_conversion(file, &schema)
        }),
        None => println!("skipped: no .scen files are installed"),
    }
}

/// Every installed `.sce` file survives reading and writing.
#[test]
#[ignore = "reads the installed KovaaKs scenarios"]
fn kovaaks_corpus_round_trips() {
    check_corpus(&KOVAAKS_PATHS, "sce", check_sce);
}

/// Every installed `.scen` file survives reading and writing.
#[test]
#[ignore = "reads the installed Aimbeast scenarios"]
fn aimbeast_corpus_round_trips() {
    check_corpus(&AIMBEAST_PATHS, "scen", check_scen);
}
