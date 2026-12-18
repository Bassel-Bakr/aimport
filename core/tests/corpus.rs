//! Runs both codecs over the scenarios installed on this computer. The files
//! are only read. Each check passes with a note if its folders are missing.
//!
//! Run with `cargo test --package aimport-core --test corpus -- --ignored --nocapture`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use aimport_core::formats::aimbeast::{Container, Scenario, Value};
use aimport_core::formats::kovaaks::{Document, decode_text};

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

/// Checks every file with an extension, prints how many had each outcome, and
/// fails if any check failed.
fn check_corpus(paths: &[&str], extension: &str, check: fn(&[u8]) -> Result<String, String>) {
    let mut files = Vec::new();
    for path in paths {
        collect(Path::new(path), extension, &mut files);
    }
    if files.is_empty() {
        println!("skipped: no .{extension} files are installed");
        return;
    }
    let mut outcomes = BTreeMap::<String, usize>::new();
    let mut failures = Vec::new();
    for file in &files {
        let bytes = fs::read(file).expect("the file is readable");
        match check(&bytes) {
            Ok(outcome) => *outcomes.entry(outcome).or_default() += 1,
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
fn check_sce(file: &[u8]) -> Result<String, String> {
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
    Ok(format!("{encoding}: {bytes}"))
}

/// Decodes and encodes one `.scen` file. The payload must stay the same, also
/// after compressing it again, and every property must be known.
fn check_scen(file: &[u8]) -> Result<String, String> {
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
        None => Ok("same payload".to_owned()),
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
