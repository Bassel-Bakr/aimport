//! The numbers that somebody chose or measured are in files and not in the code (docs/constants.md).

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
