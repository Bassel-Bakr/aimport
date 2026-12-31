//! Runs rules of the simulation that are in JSON files (docs/logic.md).

pub mod beats;
mod check;
#[cfg(feature = "compiled-rules")]
mod compiled;
mod expression;
mod ledger;
mod maths;
mod parse;
mod program;
mod rounding;
mod run;
mod script;

pub use ledger::{Entry, Ledger, When};
pub use maths::single;
pub use program::{Memory, Program, Rule};

#[cfg(test)]
mod tests;
