//! Tests for the rules of the score.

use super::*;
use crate::Kovaaks;
use contracts::Effort;
use contracts::report::Report;
use contracts::scenario::Bots;
use contracts::trainer::{Trainer, find_nothing};

/// The file has the points for a game second, and the neutral scenario has those for a
/// real second.
#[test]
fn points_for_the_time_left_depend_on_the_time_scale() {
    let mut scenario = Scenario {
        time_limit: Sourced::unsourced(60.0),
        time_scale: Sourced::unsourced(0.8),
        character: Sourced::unsourced("Me".to_owned()),
        map: Sourced::unsourced("Box".to_owned()),
        ..Scenario::default()
    };
    scenario.points.per_second_left.value = 4.0;
    scenario.bots.value = Bots {
        count: 1,
        ..Bots::default()
    };
    scenario.bots.value.add("A", 1.0, 0);
    let file = Kovaaks.write(&scenario, Effort::Quick.into(), &mut Report::default());
    let new = file.expect("the scenario can be written");
    let text = String::from_utf8_lossy(&new.content);
    assert!(text.contains("\r\nScorePerTime=5.0\r\n"), "{text}");
    assert!(text.contains("\r\nTimelimit=48.0\r\n"), "{text}");
    assert!(
        text.contains("\r\nOvershotProtectionTimer=0.0\r\n"),
        "{text}"
    );
    let (found, _) = Kovaaks
        .read(&new.content, "File", &find_nothing)
        .expect("the file is valid");
    assert_eq!(found.points.per_second_left.value, 4.0);
    assert_eq!(found.time_limit.value, 60.0);
}
