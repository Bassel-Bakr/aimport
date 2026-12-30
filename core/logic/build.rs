//! Makes the rules in `constants` into code, if a release wants that (docs/logic.md, "Compiled rules").

#![cfg_attr(
    feature = "compiled-rules",
    expect(dead_code, reason = "a build reads rules, but runs none of them")
)]

#[cfg(feature = "compiled-rules")]
#[path = "src/beats.rs"]
pub mod beats;
#[cfg(feature = "compiled-rules")]
#[path = "src/check.rs"]
mod check;
#[cfg(feature = "compiled-rules")]
#[path = "src/expression.rs"]
mod expression;
#[cfg(feature = "compiled-rules")]
#[path = "src/ledger.rs"]
mod ledger;
#[cfg(feature = "compiled-rules")]
#[path = "src/maths.rs"]
mod maths;
#[cfg(feature = "compiled-rules")]
#[path = "src/parse.rs"]
mod parse;
#[cfg(feature = "compiled-rules")]
#[path = "src/program.rs"]
mod program;
#[cfg(feature = "compiled-rules")]
#[path = "src/rounding.rs"]
mod rounding;
#[cfg(feature = "compiled-rules")]
#[path = "src/script.rs"]
mod script;
#[cfg(feature = "compiled-rules")]
#[path = "build/writer.rs"]
mod writer;

/// What there is while the rules are not compiled yet.
#[cfg(feature = "compiled-rules")]
mod compiled {
    /// Finds nothing.
    pub(crate) fn find(_: u64) -> Result<Option<usize>, String> {
        Ok(None)
    }
}

/// Writes the code, or stops the build with the reason.
fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    #[cfg(feature = "compiled-rules")]
    if let Err(reason) = work::write() {
        println!("cargo::error=the rules cannot be compiled: {reason}");
    }
}

/// Finds the files with rules, and writes their code.
#[cfg(feature = "compiled-rules")]
mod work {
    use crate::program::Program;
    use crate::writer::code;
    use serde::Deserialize;
    use serde_json::Value;
    use std::error::Error;
    use std::path::{Path, PathBuf};
    use std::{env, fs};

    /// The folder with all numbers and rules.
    const FOLDER: &str = "../../constants";

    /// The part that only files with rules have.
    const RULES: &str = "rules";

    /// Writes the code of all files with rules into the folder of Cargo.
    pub(super) fn write() -> Result<(), Box<dyn Error>> {
        println!("cargo::rerun-if-changed=build");
        println!("cargo::rerun-if-changed=src");
        println!("cargo::rerun-if-changed={FOLDER}");
        let mut files = Vec::new();
        find(Path::new(FOLDER), &mut files)?;
        files.sort_by(|(one, _), (other, _)| one.cmp(other));
        let folder = env::var_os("OUT_DIR").ok_or("Cargo names no folder for them")?;
        fs::write(PathBuf::from(folder).join("rules.rs"), code(&files))?;
        Ok(())
    }

    /// Adds the files with rules in a folder, and in those within it.
    fn find(folder: &Path, files: &mut Vec<(String, Program)>) -> Result<(), Box<dyn Error>> {
        for entry in fs::read_dir(folder)? {
            let path = entry?.path();
            if path.is_dir() {
                find(&path, files)?;
                continue;
            }
            let content: Value = serde_json::from_str(&fs::read_to_string(&path)?)?;
            if content.get(RULES).is_some() {
                let name = path.display().to_string().replace('\\', "/");
                let program = Program::deserialize(content);
                files.push((
                    name.clone(),
                    program.map_err(|error| format!("{name}: {error}"))?,
                ));
            }
        }
        Ok(())
    }
}
