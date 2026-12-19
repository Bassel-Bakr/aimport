//! Tables that were recorded from KovaaKs' own functions, run outside the game
//! (docs/porting-followup.md, C-027). They are in `core/tests/recorded`, and a new recording can
//! replace them. Tests next to aimport's functions compare each row with what aimport makes of it.

use std::fs;

use super::format::{Line, Section};
use super::kinds::Kind;
use crate::model::profiles::{Held, Range};
use crate::model::space::Point;
use crate::settings::{Settings, parse_signed};

/// Number of rows that a failed check shows.
const SHOWN: usize = 12;

/// Largest difference that only comes from rounded numbers.
pub(super) const ROUNDING: f64 = 2e-5;

/// Highest random number of the game.
const HIGHEST_DICE: f64 = 32767.0;

/// A cell for a setting that is missing.
const MISSING: &str = "-";

/// A recorded table.
pub(super) struct Table {
    /// Name of the file without its extension.
    name: &'static str,
    /// Names of the columns.
    columns: Vec<String>,
    /// The cells of each row.
    rows: Vec<Vec<String>>,
}

/// A row of a table.
pub(super) struct Row<'a> {
    /// Number of the row, from 1.
    pub index: usize,
    /// Names of the columns.
    columns: &'a [String],
    /// The cells.
    cells: &'a [String],
}

/// What a comparison with a row found.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Finding {
    /// aimport has the same result.
    Same,
    /// aimport has this other result.
    Different(String),
    /// aimport has no rule for such a row.
    NoRule,
}

/// Rows that aimport has wrong until it is fixed, or because no other game can do the same.
pub(super) struct Known {
    /// Why they differ.
    pub reason: &'static str,
    /// Tells whether a row belongs to them.
    pub has: fn(&Row) -> bool,
}

impl Table {
    /// Reads a table.
    pub fn read(name: &'static str) -> Self {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/recorded");
        let text = fs::read_to_string(format!("{folder}/{name}.tsv"));
        let text = text.expect("the table is there");
        let cells = |line: &str| line.split('\t').map(str::to_owned).collect();
        let mut columns = Vec::new();
        let mut rows = Vec::new();
        for line in text.lines() {
            match line.strip_prefix("# ") {
                Some(header) => columns = cells(header),
                None => rows.push(cells(line)),
            }
        }
        assert!(!rows.is_empty(), "{name} has no rows");
        Self {
            name,
            columns,
            rows,
        }
    }

    /// Compares each row with what aimport has. Only the known ones may differ, and each of them
    /// must. `no_rule` is the number of rows that aimport has no rule for, which may only fall.
    pub fn check(&self, known: &[Known], no_rule: usize, compare: impl Fn(&Row) -> Finding) {
        let mut wrong = Vec::new();
        let mut skipped = 0;
        let mut used = vec![false; known.len()];
        for (index, cells) in self.rows.iter().enumerate() {
            let row = Row {
                index: index + 1,
                columns: &self.columns,
                cells,
            };
            let listed = known.iter().position(|known| (known.has)(&row));
            let finding = compare(&row);
            skipped += usize::from(finding == Finding::NoRule);
            if let Some(index) = listed {
                used[index] = true;
            }
            if let Some(problem) = problem(&finding, listed.map(|index| &known[index])) {
                wrong.push(format!(
                    "{}: {}\n    {problem}",
                    row.index,
                    cells.join(" ; ")
                ));
            }
        }
        let unused = known.iter().zip(used).filter(|(_, is_used)| !is_used);
        wrong.extend(unused.map(|(known, _)| format!("no row fits \"{}\"", known.reason)));
        let (name, all, bad) = (self.name, self.rows.len(), wrong.len());
        wrong.truncate(SHOWN);
        assert!(
            wrong.is_empty(),
            "{name}: {bad} of {all} rows\n{}",
            wrong.join("\n")
        );
        assert_eq!(skipped, no_rule, "{name}: rows without a rule, of {all}");
    }
}

/// Says what is wrong about a row, if anything is.
fn problem(finding: &Finding, known: Option<&Known>) -> Option<String> {
    match (finding, known) {
        (Finding::Different(detail), None) => Some(format!("aimport: {detail}")),
        (Finding::Same | Finding::NoRule, Some(known)) => {
            Some(format!("take it off the list: {}", known.reason))
        }
        _ => None,
    }
}

impl<'a> Row<'a> {
    /// Returns the cell of a column, which is known by its name or by the start of it.
    pub fn text(&self, column: &str) -> &'a str {
        let exact = self.columns.iter().position(|name| name == column);
        let start = || {
            let mut columns = self.columns.iter();
            columns.position(|name| name.starts_with(column))
        };
        let index = exact.or_else(start).expect("the column is there");
        &self.cells[index]
    }

    /// Returns the text of a cell that has quotes around it.
    pub fn quoted(&self, column: &str) -> String {
        serde_json::from_str(self.text(column)).expect("the cell has quotes")
    }

    /// Returns a number. A missing one is 0.
    pub fn number(&self, column: &str) -> f64 {
        parse_signed(self.text(column)).unwrap_or_default()
    }

    /// Returns the numbers of a cell with commas between them.
    pub fn numbers(&self, column: &str) -> Vec<f64> {
        let numbers = self.text(column).split(',').map(parse_signed);
        numbers.collect::<Option<_>>().unwrap_or_default()
    }

    /// Returns the coordinates in a cell.
    pub fn point(&self, column: &str) -> Point {
        Point::from(<[f64; 3]>::try_from(self.numbers(column)).expect("there are three"))
    }

    /// Returns the random numbers of a row, from 0 to 1.
    pub fn dice(&self) -> Vec<f64> {
        self.dice_of("dice")
    }

    /// Returns the random numbers in one of the columns for them, from 0 to 1.
    pub fn dice_of(&self, column: &str) -> Vec<f64> {
        let dice = self.numbers(column).into_iter();
        dice.map(|number| number / HIGHEST_DICE).collect()
    }

    /// Returns the random number that draws the same time from a range if the lower one of its two
    /// settings always comes first, which a row may have the other way round.
    pub fn dice_between(&self, dice: f64, [first, second]: [&str; 2]) -> f64 {
        if self.number(first) > self.number(second) {
            1.0 - dice
        } else {
            dice
        }
    }

    /// Builds a section with some settings, and one for each column with its name.
    pub fn section(&self, kind: &Kind, others: &[(&str, &str)]) -> Section {
        let columns = self.columns.iter().map(String::as_str);
        let cells = columns.zip(self.cells.iter().map(String::as_str));
        let cells = cells.filter(|(_, cell)| *cell != MISSING);
        let lines = cells.chain(others.iter().copied());
        let lines = lines.map(|(key, value)| Line::Pair {
            key: key.to_owned(),
            value: value.to_owned(),
        });
        Section {
            name: kind.name.to_owned(),
            lines: lines.collect(),
        }
    }

    /// Reads such a section.
    pub fn settings(&self, kind: &Kind, others: &[(&str, &str)]) -> Settings {
        kind.read(Some(&self.section(kind, others)))
    }
}

/// Compares numbers of aimport with those of the game.
pub(super) fn compare(found: &[f64], expected: &[f64]) -> Finding {
    compare_within(ROUNDING, found, expected)
}

/// Compares numbers that may differ by this much, besides the rounded digits of large ones.
pub(super) fn compare_within(limit: f64, found: &[f64], expected: &[f64]) -> Finding {
    let mut pairs = found.iter().zip(expected);
    let is_close = |(one, other): (&f64, &f64)| (one - other).abs() <= limit + one.abs() * 1e-6;
    if found.len() == expected.len() && pairs.all(is_close) {
        Finding::Same
    } else {
        Finding::Different(format!("{found:?} instead of {expected:?}"))
    }
}

/// Compares any other results of aimport and the game.
pub(super) fn compare_equal<T: PartialEq + std::fmt::Debug>(found: T, expected: T) -> Finding {
    if found == expected {
        Finding::Same
    } else {
        Finding::Different(format!("{found:?} instead of {expected:?}"))
    }
}

/// Returns the value of a range that the game draws with a random number from 0 to 1.
pub(super) fn drawn(range: Range, dice: f64) -> f64 {
    range.min + (range.max - range.min) * dice
}

/// Shows a number as the tables do.
pub(super) fn shown(number: f64) -> String {
    let digits = format!("{number:.5}");
    digits
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

/// Compares when a bot holds a key with a cell such as `held 0.6`. The game draws the time with
/// the opposite of the random number for the chance, between two settings. Without any chance the
/// time does not matter.
pub(super) fn compare_key(
    row: &Row,
    column: &str,
    times: [&str; 2],
    key: Option<(Range, Held)>,
) -> Finding {
    let dice = row.dice()[0];
    let state = match key {
        Some((interval, Held::ByChance(chance))) => {
            let state = if dice < chance { "held" } else { "up" };
            let time = drawn(interval, row.dice_between(1.0 - dice, times));
            format!("{state} {}", shown(time))
        }
        _ => "up".to_owned(),
    };
    let expected = row.text(column);
    if key.is_none() && expected.starts_with("up") {
        return Finding::Same;
    }
    compare_equal(state.as_str(), expected)
}
