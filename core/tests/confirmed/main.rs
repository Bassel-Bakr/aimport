//! Converts the scenarios that the owner has compared in both games (docs/checks.md, "Confirmed scenarios").

use std::fs;
use std::path::{Path, PathBuf};

use contracts::Effort;
use contracts::trainer::FileName;
use convert::{convert, find};

/// Returns all files beside this one with the ending of a scenario.
fn scenarios(folder: &Path) -> Vec<PathBuf> {
    let files = fs::read_dir(folder).expect("the folder is there");
    let paths = files.map(|file| file.expect("it is readable").path());
    let has_ending = |path: &PathBuf| {
        path.extension()
            .is_some_and(|it| it == "sce" || it == "scen")
    };
    paths.filter(has_ending).collect()
}

/// Converts a scenario and compares the new file with the confirmed one.
fn check(path: &Path) {
    let name = path.display();
    let extension = path.extension().and_then(|it| it.to_str());
    let source = find(extension.expect("it has an ending")).expect("a game has such files");
    let other = if source.extension() == "sce" {
        "scen"
    } else {
        "sce"
    };
    let target = find(other).expect("a game has such files");
    let about = fs::read_to_string(path.with_extension("json"))
        .expect("the versions of the games are beside it");
    for wanted in ["KovaaKs", "Aimbeast", "issue"] {
        assert!(
            about.contains(wanted),
            "{name}: its .json says nothing about {wanted}"
        );
    }
    let beside = |part: &FileName| fs::read(path.with_file_name(part.to_string())).ok();
    let content = fs::read(path).expect("it is readable");
    let converted = convert(
        source,
        target,
        &content,
        "File",
        "File",
        &beside,
        Effort::default(),
    );
    let (new, _) = converted.unwrap_or_else(|error| panic!("{name}: {error}"));
    let expected =
        fs::read(path.with_extension("expected")).expect("the confirmed file is beside it");
    assert!(
        new.content == expected,
        "{name}: the conversion is no longer the confirmed one"
    );
}

/// Each confirmed scenario gives the confirmed file (#3).
#[test]
fn confirmed_scenarios_stay_the_same() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("confirmed");
    scenarios(&folder).iter().for_each(|path| check(path));
}
