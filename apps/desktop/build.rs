//! Builds the page of the app with Bun, lists its files for the program, and gives the window its icon (docs/app.md).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs, io};

/// What the page is built from. A change of it builds the page again.
const SOURCES: [&str; 8] = [
    "src",
    "help.ts",
    "angular.json",
    "bun.lock",
    "package.json",
    "tsconfig.app.json",
    "tsconfig.json",
    ".postcssrc.json",
];

/// The texts of its help.
const HELP: [&str; 4] = [
    "CHANGELOG.md",
    "docs/about.md",
    "docs/credits.md",
    "docs/features.md",
];

/// The variable that names the file with all licenses, which only `scripts/package.py` writes, and its name in the page.
const LICENSES: [&str; 2] = ["AIMPORT_LICENSES", "LICENSES.txt"];

/// The variable that names the file with all numbers, which only `scripts/package.py` writes, and its name for the program.
const CONSTANTS: [&str; 2] = ["AIMPORT_CONSTANTS", "constants.json"];

/// The types of the files that the page can have, by the ends of their names.
const KINDS: [(&str, &str); 5] = [
    ("html", "text/html"),
    ("js", "text/javascript"),
    ("css", "text/css"),
    ("woff2", "font/woff2"),
    ("txt", "text/plain; charset=utf-8"),
];

/// The icon of the program for players, in the form that the linker of Windows needs.
const ICON: &str = "window.rc";

/// Builds the page and the icon, or stops the build with the reason.
fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    for source in SOURCES {
        println!("cargo::rerun-if-changed=../page/{source}");
    }
    for text in HELP {
        println!("cargo::rerun-if-changed=../../{text}");
    }
    println!("cargo::rerun-if-changed={ICON}");
    let icon = embed_resource::compile_for(ICON, ["aimport-window"], embed_resource::NONE);
    if let Err(reason) = icon.manifest_optional() {
        println!("cargo::error=the icon cannot be built: {reason}");
    }
    if let Err(reason) = watch_props().map_err(describe).and_then(|()| build()) {
        println!("cargo::error=the page cannot be built: {reason}");
    }
}

/// Lets a change of the settings in its help build the page again. The first prop of a feature is only noticed
/// together with another change, because its folder is new.
fn watch_props() -> io::Result<()> {
    for game in fs::read_dir("../../core/trainers")? {
        for feature in fs::read_dir(game?.path().join("src"))? {
            let props = feature?.path().join("props");
            if props.is_dir() {
                println!("cargo::rerun-if-changed={}", props.display());
            }
        }
    }
    Ok(())
}

/// Builds the page into the folder of Cargo, and writes the list of its files next to it.
fn build() -> Result<(), String> {
    let folder = env::var_os("OUT_DIR").ok_or("Cargo names no folder for it")?;
    let folder = PathBuf::from(folder);
    let page = folder.join("page");
    bun(&["install", "--frozen-lockfile", "--silent"])?;
    bun(&["run", "build", "--output-path", &page.to_string_lossy()])?;
    let root = page.join("browser");
    add(LICENSES, &root).map_err(describe)?;
    fs::write(folder.join(CONSTANTS[1]), "").map_err(describe)?;
    add(CONSTANTS, &folder).map_err(describe)?;
    let mut lines = Vec::new();
    list(&root, &root, &mut lines)?;
    lines.sort();
    let text = format!("&[\n{}]\n", lines.concat());
    fs::write(folder.join("page.rs"), text).map_err(describe)
}

/// Copies the file that a variable names into a folder, if there is one.
fn add([variable, name]: [&str; 2], folder: &Path) -> io::Result<()> {
    println!("cargo::rerun-if-env-changed={variable}");
    if let Some(file) = env::var_os(variable).map(PathBuf::from) {
        println!("cargo::rerun-if-changed={}", file.display());
        fs::copy(file, folder.join(name))?;
    }
    Ok(())
}

/// Runs Bun in the folder of the page. If npm has installed it on Windows, it has another name.
fn bun(arguments: &[&str]) -> Result<(), String> {
    let run = |name| {
        let mut command = Command::new(name);
        command.args(arguments).current_dir("../page").output()
    };
    let output = run("bun").or_else(|error| match error.kind() {
        io::ErrorKind::NotFound if cfg!(windows) => run("bun.cmd"),
        _ => Err(error),
    });
    let output = output.map_err(|error| format!("Bun 1.5 is needed (https://bun.com): {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let said = [output.stdout, output.stderr].concat();
    let said = String::from_utf8_lossy(&said).replace('\n', "\ncargo::error=");
    Err(format!("bun {}\ncargo::error={said}", arguments.join(" ")))
}

/// Adds a line for each file in a folder: its path in the browser, its type and its content.
fn list(root: &Path, folder: &Path, lines: &mut Vec<String>) -> Result<(), String> {
    for entry in fs::read_dir(folder).map_err(describe)? {
        let path = entry.map_err(describe)?.path();
        if path.is_dir() {
            list(root, &path, lines)?;
            continue;
        }
        let ending = path.extension().unwrap_or_default().to_string_lossy();
        let mut kinds = KINDS.iter();
        let kind = kinds.find(|(end, _)| *end == ending);
        let (_, kind) = kind.ok_or_else(|| format!("{}: its type is unknown", path.display()))?;
        let name = path.strip_prefix(root).unwrap_or(&path).to_string_lossy();
        let name = format!("/{}", name.replace('\\', "/"));
        lines.push(format!("({name:?}, {kind:?}, include_bytes!({path:?})),\n"));
    }
    Ok(())
}

/// Says what went wrong with a file.
fn describe(error: io::Error) -> String {
    error.to_string()
}
