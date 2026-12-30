//! What the parts of the program agree on.

pub mod controls;
pub mod draft;
pub mod numbers;
pub mod problem;
pub mod report;
pub mod run;
pub mod scenario;
pub mod scene;
pub mod score;
pub mod take;
pub mod trainer;

pub use numbers::SCENARIO;

/// How much time a conversion may take to become more alike.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Effort {
    /// Only formulas decide everything.
    Quick,
    /// Short searches improve what formulas cannot do well.
    #[default]
    Usual,
    /// Long searches do that a bit better.
    Thorough,
}

/// What somebody wants of a conversion.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Options {
    /// How much time it may take.
    pub effort: Effort,
    /// Whether bots may repeat recorded movement if nothing else comes as close (docs/porting-followup.md, C-089).
    pub uses_recordings: bool,
}

impl From<Effort> for Options {
    /// Only chooses the time.
    fn from(effort: Effort) -> Self {
        Self {
            effort,
            ..Self::default()
        }
    }
}

/// A new scenario, and the files that it needs next to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewScenario {
    /// Content of the scenario's file.
    pub content: Vec<u8>,
    /// The other files. No two have the same name on Windows.
    pub parts: Vec<Part>,
}

/// A file that a new scenario needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// Name that other files use, which is valid on Windows.
    pub name: String,
    /// Extension, without the dot.
    pub extension: &'static str,
    /// Content of the file.
    pub content: Vec<u8>,
}

impl Part {
    /// Returns the name with the extension.
    pub fn file_name(&self) -> String {
        format!("{}.{}", self.name, self.extension)
    }
}
