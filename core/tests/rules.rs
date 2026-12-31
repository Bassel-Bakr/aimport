//! Checks how the rules of the conversion are written down in docs/porting-followup.md: each says where it comes from, and has a test.

use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Words in brackets that say how somebody knows something.
const SOURCES: [&str; 8] = [
    "read",
    "confirmed",
    "played",
    "simulated",
    "measured",
    "recorded",
    "tested",
    "open",
];

/// Rules from before 2026-12-31 whose only source is a guess. This list only gets shorter.
const UNSEEN: [u32; 1] = [123];

/// Words in brackets for what nobody has seen in a game.
const GUESSES: [&str; 3] = ["chosen", "decided", "inferred"];

/// How many brackets with such a word the rules had on 2026-12-30. This number only gets smaller.
const GUESSED: usize = 38;

/// Rules from before 2026-12-30 that no test names. This list only gets shorter.
const UNTESTED: [u32; 21] = [
    1, 4, 6, 15, 17, 24, 25, 26, 30, 32, 33, 35, 36, 43, 44, 59, 72, 86, 88, 92, 95,
];

/// The last rule from before 2026-12-31. A later one always needs a case of its own.
const LAST_WITHOUT_CASE: u32 = 125;

/// Rules from before 2026-12-31 that no case in `core/tests/cases` names, and how many these are. This list only gets shorter.
const WITHOUT_CASE: [u32; 89] = [
    1, 2, 3, 4, 5, 6, 8, 9, 11, 14, 15, 17, 19, 21, 22, 25, 26, 27, 28, 29, 32, 33, 35, 36, 37, 38,
    44, 45, 46, 47, 48, 50, 53, 54, 55, 56, 57, 58, 59, 60, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74,
    77, 78, 79, 80, 81, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 97, 98, 99, 100, 101, 103,
    104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 117, 119, 122, 123, 124,
];

/// A rule of the docs.
struct Rule {
    /// Its number.
    number: u32,
    /// Its text.
    text: String,
}

/// Returns a place in the project.
fn place(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

/// Lists all rules of the docs.
fn rules() -> Vec<Rule> {
    let docs = fs::read_to_string(place("docs/porting-followup.md")).expect("the docs are there");
    let docs = docs.replace("\r\n", "\n");
    let parts = docs.split("\n## C-").skip(1);
    let rules = parts.filter_map(|part| {
        let (number, text) = part.split_once(':')?;
        let text = text.split("\n## ").next()?.to_owned();
        Some(Rule {
            number: number.parse().ok()?,
            text,
        })
    });
    rules.collect()
}

/// Lists all code files below a folder.
fn code(folder: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            code(&path, files);
        } else if path.extension().is_some_and(|it| it == "rs") {
            files.push(path);
        }
    }
}

/// Returns the numbers of all rules that a test names, as in `C-121`.
fn tested() -> BTreeSet<u32> {
    let mut files = Vec::new();
    code(&place("core"), &mut files);
    let own = Path::new(file!()).file_name();
    let is_test = |path: &&PathBuf| {
        let is_there = path.components().any(|part| part.as_os_str() == "tests");
        (is_there || path.ends_with("tests.rs")) && path.file_name() != own
    };
    let texts = files
        .iter()
        .filter(is_test)
        .filter_map(|path| fs::read_to_string(path).ok());
    let mut numbers = BTreeSet::new();
    for text in texts {
        for part in text.split("C-").skip(1) {
            let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
            numbers.extend(digits.parse::<u32>());
        }
    }
    numbers
}

/// Returns the numbers of all rules that a case of our own tests (docs/tests.md).
fn with_case() -> BTreeSet<u32> {
    let folders = fs::read_dir(place("core/tests/cases")).expect("the cases are there");
    let folders = folders.flatten().map(|entry| entry.path());
    let files = folders.flat_map(|folder| fs::read_dir(folder).into_iter().flatten().flatten());
    let paths = files.map(|entry| entry.path());
    let paths = paths.filter(|path| path.extension().is_some_and(|it| it == "json"));
    let numbers = paths.flat_map(|path| {
        let text = fs::read_to_string(&path).expect("the case is readable");
        let case: Value = serde_json::from_str(&text).expect("the case is valid");
        let rules = case["conversion"]["rules"].as_array().cloned();
        let rules = rules.unwrap_or_default().into_iter();
        rules
            .filter_map(|rule| rule.as_str()?.strip_prefix("C-")?.parse().ok())
            .collect::<Vec<u32>>()
    });
    numbers.collect()
}

/// Compares the rules that lack something with those that may, which are in a list with this name.
fn check(lacking: &BTreeSet<u32>, known: &[u32], list: &str, help: &str) {
    let known: BTreeSet<_> = known.iter().copied().collect();
    let new: Vec<_> = lacking
        .difference(&known)
        .map(|number| format!("C-{number:03}"))
        .collect();
    assert!(new.is_empty(), "BLOCKED: {}\n{help}", new.join(", "));
    let done: Vec<_> = known.difference(lacking).collect();
    assert!(
        done.is_empty(),
        "{done:?} is in order now. FIX: delete it from {list} in core/tests/rules.rs"
    );
}

/// Nothing counts as done before a test has seen it.
#[test]
fn rules_have_tests() {
    let tested = tested();
    let lacking = rules().into_iter().map(|rule| rule.number);
    let lacking = lacking.filter(|number| !tested.contains(number)).collect();
    let help = "has no test.\n\
        WHY: a conversion is only fixed once something has played it and compared it with the source. Without a test it was called fixed several times while it was not.\n\
        FIX: write a small made-up scenario in core/tests/conversions that is played in both games with exactly the input of the player, as core/tests/conversions/ends.rs does, \
        and name the rule in its first line: //! ... (docs/porting-followup.md, C-NNN).";
    check(&lacking, &UNTESTED, "UNTESTED", help);
}

/// Each rule has a small scenario of its own that shows it alone, and a new one cannot do without.
#[test]
fn rules_have_cases() {
    let cases = with_case();
    let all: BTreeSet<_> = rules().into_iter().map(|rule| rule.number).collect();
    let unknown: Vec<_> = cases.difference(&all).collect();
    assert!(
        unknown.is_empty(),
        "no rule has the numbers {unknown:?} of some cases"
    );
    let lacking = all.difference(&cases).copied().collect();
    let help = "has no case of its own.\n\
        WHY: a rule that no small scenario shows alone can break without anybody noticing.\n\
        FIX: write a case with a `conversion` in core/tests/cases that names it in `rules` (docs/tests.md). WITHOUT_CASE only has rules from before 2026-12-31 and never gets longer.";
    check(&lacking, &WITHOUT_CASE, "WITHOUT_CASE", help);
    assert!(
        WITHOUT_CASE
            .iter()
            .all(|number| *number <= LAST_WITHOUT_CASE),
        "BLOCKED: a new rule is in WITHOUT_CASE.\nFIX: write a case for it."
    );
}

/// Nobody guesses what a game does.
#[test]
fn rules_say_where_they_come_from() {
    let has_source = |rule: &Rule| {
        let brackets = rule.text.split('[').skip(1);
        let mut brackets = brackets.filter_map(|part| part.split(']').next());
        brackets.any(|words| {
            SOURCES
                .iter()
                .any(|source| words.to_lowercase().contains(source))
        })
    };
    let lacking = rules().into_iter().filter(|rule| !has_source(rule));
    let lacking = lacking.map(|rule| rule.number).collect();
    let help = "does not say where it comes from.\n\
        WHY: what a game does is never guessed. It is read in its decompiled code (the folder `decompiled/`), or played.\n\
        FIX: look up the function, and write behind the bold start of the paragraph where it is, such as\n    \
        **Aimbeast [read]** (`AB_C_Trainer` 52355).   **Conversion [played, 2026-12-30]** (`core/convert/src/trips.rs`).\n\
        If nobody could find out, write [open] and ask the user. A choice of your own is no source.";
    check(&lacking, &UNSEEN, "UNSEEN", help);
}

/// Nobody adds a choice of their own to the rules.
#[test]
fn rules_do_not_get_new_guesses() {
    let rules = rules();
    let brackets = rules.iter().flat_map(|rule| {
        let parts = rule.text.split('[').skip(1);
        let parts = parts.filter_map(|part| part.split(']').next());
        parts.map(move |words| format!("C-{:03} [{words}]", rule.number))
    });
    let is_guess = |words: &String| {
        GUESSES
            .iter()
            .any(|guess| words.to_lowercase().contains(guess))
    };
    let found: Vec<_> = brackets.filter(is_guess).collect();
    assert!(
        found.len() <= GUESSED,
        "BLOCKED: the rules have {} guesses, and may only have {GUESSED}:\n  {}\n\
        WHY: \"chosen\" beside a rule only says that somebody made it up.\n\
        FIX: read the code of the game, and write where it is. If the game has nothing for it, write [open], STOP and ask the user.",
        found.len(),
        found.join("\n  ")
    );
    assert!(
        found.len() == GUESSED,
        "there are only {} guesses left. FIX: set GUESSED in core/tests/rules.rs to that",
        found.len()
    );
}

/// Tools for one question do not stay in the project.
#[test]
fn no_temporary_tools_are_left() {
    let mut files = Vec::new();
    code(&place("core/tests/examples"), &mut files);
    let left: Vec<_> = files
        .iter()
        .filter_map(|path| path.file_name()?.to_str())
        .filter(|name| name.starts_with("zz_"))
        .collect();
    assert!(
        left.is_empty(),
        "BLOCKED: {left:?} in core/tests/examples.\nWHY: these were only made to look something up, and would be committed.\nFIX: move them out of the project."
    );
}
