//! Runs rules of the simulation that are in JSON files (docs/logic.md).

mod check;
mod expression;
mod parse;
mod program;
mod run;
mod script;

pub use program::{Memory, Program, Rule};

#[cfg(test)]
mod tests;
