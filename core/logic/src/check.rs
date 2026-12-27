//! Finds rules that would never end.

use crate::program::{Rule, Step};

/// Returns a rule that runs itself without waiting, if there is one.
pub(crate) fn has_circle(rules: &[Box<[Step]>]) -> Option<usize> {
    let mut seen = vec![Seen::Never; rules.len()];
    (0..rules.len()).find(|rule| circles(*rule, rules, &mut seen))
}

/// Whether the search has been at a rule.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Seen {
    /// Not yet.
    Never,
    /// It is looking at what the rule runs.
    Now,
    /// The rule is fine.
    Done,
}

/// Tells whether a rule runs one that runs it.
fn circles(rule: usize, rules: &[Box<[Step]>], seen: &mut [Seen]) -> bool {
    match seen[rule] {
        Seen::Now => return true,
        Seen::Done => return false,
        Seen::Never => {}
    }
    seen[rule] = Seen::Now;
    let found = leads_back(&rules[rule], rules, seen);
    seen[rule] = Seen::Done;
    found
}

/// Tells whether some steps run a rule that the search is looking at. Those that wake others only do so when their time has
/// come, and each waits anew for that.
fn leads_back(steps: &[Step], rules: &[Box<[Step]>], seen: &mut [Seen]) -> bool {
    steps.iter().any(|step| match step {
        Step::Go(Rule(rule)) => circles(*rule, rules, seen),
        Step::If {
            then, otherwise, ..
        } => leads_back(then, rules, seen) || leads_back(otherwise, rules, seen),
        _ => false,
    })
}
