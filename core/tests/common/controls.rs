//! Checks that a conversion is played with the same keys as its source, or says why not (docs/porting-followup.md, C-122).

use contracts::controls::{Change, Controls};
use contracts::report::Report;
use contracts::scenario::Scenario;

/// The workarounds that need other keys, each with a part of the reason that the report has to show for it, or with the key of its note.
const DECLARED: [(Change, &str); 3] = [
    (
        Change::Stands,
        "so a launch pad below the feet throws them up",
    ),
    (Change::Jumps, "rocket-jumps"),
    (Change::Stays, "an Aimbeast player cannot fly"),
];

/// Says what to do about a change that nobody has declared.
fn help(change: Change) -> String {
    format!(
        "BLOCKED: the player {change}.\n\
         WHY: a conversion has to be played with the same keys as its source, or whoever plays it notices at once.\n\
         FIX: leave `player.value.possession`, `movement.speed` and `movement.jump_speed` as the reader gave them. If a recording moves the player, \
         change only its steps, such as `ahead()` in core/convert/src/dives.rs does:\n    \
         recording.value.recording = ahead();\n\
         ONLY IF the new game has nothing that does the same: ask the user first, add the reason to the report \
         (`player.caveats.push(REASON)` or `report.add_value(...)`), and add this line to DECLARED in core/tests/common/controls.rs:\n    \
         (Change::{change:?}, \"a part of that reason\"),"
    )
}

/// Compares the keys of a source with those of its conversion.
pub fn check(source: &Scenario, new: &Scenario, report: &Report) -> Result<(), String> {
    let [Some(old), Some(new)] = [source, new].map(Controls::of) else {
        return Ok(());
    };
    let says = |part: &str| {
        let mut reasons = report.entries.iter().flat_map(|entry| &entry.reasons);
        reasons.any(|reason| reason.contains(part))
            || report.notes.iter().any(|note| note.key == part)
    };
    let is_declared = |change: &Change| {
        let mut declared = DECLARED.iter();
        declared.any(|(other, reason)| other == change && says(reason))
    };
    let mut changes = old.changes(new).into_iter();
    match changes.find(|change| !is_declared(change)) {
        Some(change) => Err(help(change)),
        None => Ok(()),
    }
}
