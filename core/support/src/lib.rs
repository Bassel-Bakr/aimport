//! Helpers that several crates share: settings that nobody read, tables, threads and drafts.

pub mod draft;
pub mod parallel;
#[cfg(any(test, feature = "recorded"))]
pub mod recorded;
pub mod settings;
pub mod tables;
