//! The borders inside of a trainer: a feature never uses another one (AGENTS.md). The compiler only checks those
//! between crates.

use std::fs;
use std::path::{Path, PathBuf};

/// Parts of a trainer that all of its features may use, from the lowest on. Each may only use those before it.
const BELOW: [&str; 2] = ["file", "common"];

/// The numbers of the trainers, which all of their parts may use (docs/constants.md).
const NUMBERS: [&str; 2] = ["AIMBEAST", "KOVAAKS"];

/// Parts of a trainer that put its features together, so no feature may use them.
const ABOVE: [&str; 6] = ["lib", "editing", "play", "read", "recorded", "write"];

/// Lists all code files in a folder, without those of tests.
fn files(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).expect("the folder is readable");
    let paths = entries.map(|entry| entry.expect("the folder is readable").path());
    let found = paths.flat_map(|path| match path.is_dir() {
        true if path.ends_with("tests") => Vec::new(),
        true => files(&path),
        false => vec![path],
    });
    found
        .filter(|path| path.extension().is_some_and(|it| it == "rs") && !path.ends_with("tests.rs"))
        .collect()
}

/// Returns the names that come first in a piece of code after `crate::`, which has several of them in braces.
fn first_names(code: &str) -> Vec<&str> {
    let Some(inner) = code.strip_prefix('{') else {
        return Vec::from_iter(
            code.split(|it: char| !it.is_alphanumeric() && it != '_')
                .next(),
        );
    };
    let mut depth = 0;
    let mut names = Vec::new();
    for part in inner.split_inclusive(['{', '}', ',']) {
        if depth == 0 {
            names.extend(first_names(part.trim_start()));
        }
        match part.chars().last() {
            Some('{') => depth += 1,
            Some('}') if depth == 0 => break,
            Some('}') => depth -= 1,
            _ => {}
        }
    }
    names.retain(|name| !name.is_empty());
    names
}

/// Returns how many modules a file is below its part of the trainer.
fn depth_of(place: &Path) -> usize {
    place.components().count() - 1 - usize::from(place.ends_with("mod.rs"))
}

/// Returns what a file uses that it may not.
fn wrong_uses(sources: &Path, path: &Path) -> Vec<String> {
    let place = path.strip_prefix(sources).expect("the file is inside");
    let first = place.components().next().expect("the file has a name");
    let part = Path::new(first.as_os_str()).with_extension("");
    let part = part.to_string_lossy();
    if ABOVE.contains(&part.as_ref()) {
        return Vec::new();
    }
    let level = BELOW.iter().position(|it| *it == part);
    let below = &BELOW[..level.unwrap_or(BELOW.len())];
    let code = fs::read_to_string(path).expect("the code is readable");
    let lines = code
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"));
    let code = lines.collect::<Vec<_>>().join("\n");
    let uses = code.split("crate::").skip(1).flat_map(first_names);
    let may_use = |name: &&str| *name == part || below.contains(name) || NUMBERS.contains(name);
    let wrong = uses.filter(|name| !may_use(name));
    let wrong = wrong.map(|name| format!("{} uses crate::{name}", place.display()));
    let leaves = code.contains(&"super::".repeat(depth_of(place) + 1));
    let leaves = leaves.then(|| format!("{} leaves its folder with super", place.display()));
    wrong.chain(leaves).collect()
}

/// Checks the borders inside of a trainer.
fn check(trainer: &str) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../trainers");
    let sources = folder.join(trainer).join("src");
    let files = files(&sources);
    let mut wrong: Vec<_> = files
        .iter()
        .flat_map(|path| wrong_uses(&sources, path))
        .collect();
    wrong.sort();
    wrong.dedup();
    assert!(
        wrong.is_empty(),
        "{} wrong uses:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// The features of KovaaKs stay apart.
#[test]
fn features_of_kovaaks_stay_apart() {
    check("kovaaks");
}

/// The features of Aimbeast stay apart.
#[test]
fn features_of_aimbeast_stay_apart() {
    check("aimbeast");
}
