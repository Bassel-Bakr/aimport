//! The numbers that somebody chose or measured are in files and not in the code (docs/constants.md).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// The constants with decimal numbers that the code may have, because they are maths or say how a file of a game is built.
const ALLOWED: [&str; 6] = ["HOUR", "MATHS", "MINUTE", "NUMBERS", "PARTS", "VERSION"];

/// Folders with files that are no code of the program.
const OTHERS: [&str; 4] = ["dist", "node_modules", "target", "tests"];

/// Returns a place in the project.
fn place(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

/// Lists all files in a folder with an extension.
fn files(folder: &Path, extension: &str) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).expect("the folder is readable");
    let paths = entries.map(|entry| entry.expect("the folder is readable").path());
    let found = paths.flat_map(|path| match path.is_dir() {
        true if OTHERS.iter().any(|name| path.ends_with(name)) => Vec::new(),
        true => files(&path, extension),
        false => vec![path],
    });
    found
        .filter(|path| path.extension().is_some_and(|it| it == extension))
        .collect()
}

/// Returns the code of the program with the place of each file, without tests.
fn code() -> Vec<(PathBuf, String)> {
    let folders = ["core", "apps", "platform"].map(place);
    let paths = folders.iter().flat_map(|folder| files(folder, "rs"));
    let is_test = |path: &PathBuf| {
        let name = path.file_stem().and_then(|name| name.to_str());
        name.is_some_and(|name| ["tests", "recorded", "samples"].contains(&name))
    };
    let paths = paths.filter(|path| !is_test(path));
    let read = |path: PathBuf| {
        let code = fs::read_to_string(&path).expect("the code is readable");
        (path, code)
    };
    paths.map(read).collect()
}

/// Returns the name and the type of a constant that a line of code begins.
fn constant(line: &str) -> Option<(&str, &str)> {
    let line = line.strip_prefix("pub ").unwrap_or(line);
    let line = line.strip_prefix("pub(crate) ").unwrap_or(line);
    let line = line.strip_prefix("const ")?;
    line.split_once(" = ")?.0.split_once(": ")
}

/// No decimal number that could be another one is a constant of the code.
#[test]
fn code_has_no_chosen_numbers() {
    let code = code();
    assert!(code.len() > 100, "the code is there");
    let found = code.iter().flat_map(|(path, code)| {
        let constants = code.lines().filter_map(constant);
        let numbers = constants.filter(|(name, kind)| {
            (kind.contains("f64") || kind.contains("f32")) && !ALLOWED.contains(name)
        });
        numbers.map(|(name, _)| format!("{name} in {}", path.display()))
    });
    let found = Vec::from_iter(found);
    assert!(
        found.is_empty(),
        "these belong into `constants`:\n{}",
        found.join("\n")
    );
}

/// The code reads each file with numbers.
#[test]
fn all_files_are_used() {
    let folder = place("constants");
    let code = code();
    for path in files(&folder, "json") {
        let name = path.strip_prefix(&folder).expect("the file is inside");
        let name = name.with_extension("").to_string_lossy().replace('\\', "/");
        let name = format!("\"{name}\"");
        let is_used = code.iter().any(|(_, code)| code.contains(&name));
        assert!(is_used, "nothing reads {name}");
    }
}

/// The functions of Rust that round in another way in a browser, for which `geometry::maths` has its own ones (docs/web.md, "The same run").
const FOREIGN: [&str; 25] = [
    "sin", "cos", "sin_cos", "tan", "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh",
    "asinh", "acosh", "atanh", "hypot", "exp", "exp2", "exp_m1", "ln", "ln_1p", "log2", "log10",
    "cbrt", "powf", "powi",
];

/// All code takes the functions for angles, powers and lengths from `geometry::maths`, so that a run is the same in the program and in a browser.
#[test]
fn code_has_one_set_of_functions() {
    let is_foreign = |line: &str| {
        FOREIGN.iter().any(|name| {
            [".", "f64::", "f32::"]
                .iter()
                .any(|start| line.contains(&format!("{start}{name}(")))
        })
    };
    let code = code();
    let lines = code
        .iter()
        .flat_map(|(path, code)| code.lines().map(move |line| (path, line)));
    let code = lines.filter(|(_, line)| !line.trim_start().starts_with("//"));
    let found = Vec::from_iter(
        code.filter(|(_, line)| is_foreign(line))
            .map(|(path, line)| format!("{}: {}", path.display(), line.trim())),
    );
    assert!(
        found.is_empty(),
        "`geometry::maths` has these:\n{}",
        found.join("\n")
    );
}

/// The numbers of both trainers with the folders of these.
const NUMBERS: [(&str, &str); 2] = [
    ("AIMBEAST", "trainers/aimbeast/src"),
    ("KOVAAKS", "trainers/kovaaks/src"),
];

/// Where numbers were used for something else on 30 December 2026, with how often. This list only gets shorter.
const BORROWED: &str = include_str!("constants/borrowed.tsv");

/// Returns the names behind a word in some code, such as `group` and `number` of `WORD.group.number`.
fn uses<'a>(code: &'a str, word: &str) -> Vec<[&'a str; 2]> {
    let found = code.match_indices(word).filter_map(|(place, _)| {
        let is_part = |it: char| it.is_alphanumeric() || it == '_';
        let rest = &code[place + word.len()..];
        if code[..place].ends_with(is_part) || rest.starts_with(is_part) {
            return None;
        }
        let mut names = rest.split('.').skip(1).map(str::trim);
        let name = |text: &'a str| text.split(|it| !is_part(it)).next().unwrap_or_default();
        rest.trim_start()
            .starts_with('.')
            .then(|| [names.next(), names.next()].map(|it| name(it.unwrap_or_default())))
    });
    found.collect()
}

/// Returns each use of a number in a part of a trainer that is not the one for which somebody has read it, with how often it is there.
fn borrowed() -> BTreeMap<String, usize> {
    let mut all = BTreeMap::new();
    for (name, folder) in NUMBERS {
        let folder = place("core").join(folder);
        for path in files(&folder, "rs") {
            let part = path.strip_prefix(&folder).expect("it is in there");
            let part = part.with_extension("").to_string_lossy().replace('\\', "/");
            let is_test = part
                .split('/')
                .any(|it| ["tests", "samples", "recorded"].contains(&it));
            if is_test || part == "numbers" {
                continue;
            }
            let own = part.trim_end_matches("/mod").replace('/', "_");
            let code = fs::read_to_string(&path).expect("the file is readable");
            let lines = code
                .lines()
                .map(|line| line.split("//").next().unwrap_or_default());
            let code: String = lines.collect::<Vec<_>>().join("\n");
            let is_own = |group: &str| {
                let is_below = own
                    .strip_prefix(group)
                    .is_some_and(|it| it.is_empty() || it.starts_with('_'));
                is_below
                    || ["common", "file"]
                        .iter()
                        .any(|shared| group.starts_with(shared))
            };
            let trainers = uses(&code, name)
                .into_iter()
                .filter(|[group, _]| !is_own(group));
            let trainers = trainers.map(|[group, number]| format!("{group}.{number}"));
            let clock = uses(&code, "PHYSICS")
                .into_iter()
                .filter(|[group, _]| *group == "clock");
            let clock = clock.map(|[group, number]| format!("PHYSICS.{group}.{number}"));
            let ours = ["SIMULATION", "CONVERT"].into_iter().flat_map(|name| {
                let uses = uses(&code, name).into_iter();
                uses.map(move |[group, number]| format!("{name}.{group}.{number}"))
            });
            for number in trainers.chain(clock).chain(ours) {
                *all.entry(format!("{name} {part}.rs\t{number}"))
                    .or_default() += 1;
            }
        }
    }
    all
}

/// Nobody uses a number for something else than what somebody has read it for. On 30 December 2026, a block rested for a picture of our own simulation, and before that for the longest frame of the game in the background. Both were numbers that the
/// program already had, so nothing asked where they come from, and the settings of the game had the right one all the time.
#[test]
fn numbers_are_only_used_for_what_they_are() {
    let lines = BORROWED
        .lines()
        .skip(1)
        .filter_map(|line| line.rsplit_once('\t'));
    let known: BTreeMap<_, usize> = lines
        .map(|(use_, count)| (use_.to_owned(), count.parse().expect("it is a number")))
        .collect();
    let found = borrowed();
    let count =
        |all: &BTreeMap<String, usize>, key: &String| all.get(key).copied().unwrap_or_default();
    let new: Vec<_> = found
        .iter()
        .filter(|(key, uses)| **uses > count(&known, key))
        .collect();
    assert!(
        new.is_empty(),
        "BLOCKED: {} uses of a number for something else than what it was read for:\n  {}\n\
        WHY: a number that is right in one place is a guess in another one. It gets through the check of `core/sources`, because it is not new.\n\
        FIX, in this order:\n  \
        1. READ what the game does at THIS place, in `decompiled/` (Aimbeast: also `Settings.txt`). Say what you have found before you write any code.\n  \
        2. Give what you find a number of its own, in the group of this part in `constants/`, and a line with its place in `core/sources/lists/read.tsv`.\n  \
        3. If the game has nothing for it, STOP and ask the user. Do not build it first.\n\
        NEVER add a line to core/tests/constants/borrowed.tsv.",
        new.len(),
        new.iter()
            .map(|(key, uses)| format!("{key} ({uses})"))
            .collect::<Vec<_>>()
            .join("\n  ")
    );
    let old: Vec<_> = known
        .iter()
        .filter(|(key, uses)| count(&found, key) < **uses)
        .collect();
    assert!(
        old.is_empty(),
        "{old:?} are in order now. FIX: take them out of core/tests/constants/borrowed.tsv"
    );
}
