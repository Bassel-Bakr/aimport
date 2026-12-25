//! How many points a run can give (docs/app.md, "Score").

use serde::Serialize;

/// What the points of a scenario come to.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Score {
    /// The highest possible score, if there is one.
    pub best: Option<Best>,
    /// What sets its limit, and what is worth knowing.
    pub facts: Vec<Fact>,
    /// What runs give.
    pub table: Table,
    /// How the points treat two players, if somebody clicks.
    pub duel: Option<Duel>,
    /// What it takes to get points.
    pub style: Style,
}

/// Real seconds of hits within which a bot dies whose hits are clicks and no tracking.
const CLICK: f64 = 0.5;

/// What it takes to get points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Style {
    /// Real seconds of hits until a bot dies, if bots die.
    pub kill_time: Option<f64>,
    /// The share of the points that is left with 80% accuracy.
    pub kept: f64,
}

impl Style {
    /// Tells whether somebody clicks on the bots, and does not track them.
    pub fn is_click(&self) -> bool {
        self.kill_time.is_some_and(|time| time < CLICK)
    }
}

/// Two players who are good at different things.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Duel {
    /// The one with more kills.
    pub fast: Rival,
    /// The one with fewer misses.
    pub careful: Rival,
    /// What a miss has to cost so that both get the same, if there is such a number.
    pub level: Option<f64>,
    /// The same if the accuracy multiplied nothing.
    pub balanced: Option<f64>,
}

/// One of two players.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Rival {
    /// The kills in a second.
    pub rate: f64,
    /// The accuracy in percent.
    pub accuracy: f64,
    /// The points.
    pub points: f64,
}

/// The highest possible score.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Best {
    /// The points.
    pub points: f64,
    /// Real seconds that such a run takes.
    pub time: f64,
}

/// Something about the points.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Fact {
    /// What it is.
    pub kind: FactKind,
    /// A sentence about it.
    pub text: String,
}

/// What a sentence is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FactKind {
    /// It limits the highest score.
    Limit,
    /// It could limit the highest score, but does not.
    Free,
    /// It follows from the rules.
    Rule,
    /// The numbers leave it out.
    Missing,
}

/// What runs give.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Table {
    /// What tells the rows apart.
    pub label: &'static str,
    /// The names of the columns. Without any, there is one column that needs no name.
    pub columns: Vec<String>,
    /// The rows.
    pub rows: Vec<Row>,
    /// Real seconds of such a run.
    pub time: f64,
}

/// Runs that are played alike.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    /// Its name.
    pub name: String,
    /// The points in each column, or nothing where the run is not possible or would never end.
    pub points: Vec<Option<f64>>,
}
