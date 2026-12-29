//! The rules that the build has made into code (docs/logic.md, "Compiled rules").

use crate::program::{Memory, Rule};

/// What returns the next random number.
type Roll<'a> = dyn FnMut() -> f64 + 'a;

/// What the build has written.
#[expect(clippy::all, unused, reason = "nobody edits what the build writes")]
mod written {
    use super::Roll;
    use crate::maths;
    use crate::program::{Memory, Rule};

    include!(concat!(env!("OUT_DIR"), "/rules.rs"));
}

/// What a program says that finds other rules than its own ones. `scripts/package.py` and `scripts/web.py` look for this text.
const OTHERS: &str =
    "these rules are not those that were compiled with the program, so it has to be built again";

/// Returns the number of the compiled file with a mark. Only the small rules in the tests of this crate can have none.
pub(crate) fn find(mark: u64) -> Result<Option<usize>, String> {
    let file = written::MARKS.iter().position(|it| *it == mark);
    if file.is_some() || cfg!(test) {
        Ok(file)
    } else {
        Err(OTHERS.to_owned())
    }
}

/// Runs a rule of a compiled file as a part of a run.
pub(crate) fn run(file: usize, Rule(rule): Rule, memory: &mut Memory, roll: &mut Roll) {
    written::run(file, rule, memory, roll);
}

#[cfg(test)]
mod tests;
