//! Tests for distances.

use super::*;
use crate::KOVAAKS;
use physics::distances::{Body, Falling};

/// Seconds until the bot of the source turns around at an end of its distance.
const DELAY: f64 = 0.05;

/// Returns a time or a distance that is always the same.
fn always(value: f64) -> Range {
    Range::new(value, value)
}

/// Returns a bot with this acceleration that goes from end to end, and rests there for some time at each third turn.
fn target(acceleration: f64, pause: f64) -> Target {
    let ends = Range::new(1000.0, 1300.0);
    let way = always(0.5);
    let swing = Swing {
        there: way,
        back: way,
        ..Swing::default()
    };
    let body = Body {
        acceleration,
        friction: 4.0,
        braking: 8.0,
        deceleration: 2048.0,
        speeds: [600.0; 3],
        parts: [1.0; 2],
        falling: Falling {
            acceleration,
            slow: acceleration,
            braking: 0.0,
        },
    };
    let strafes = Swing {
        there: Range::new(0.3, 0.9),
        back: Range::new(0.3, 0.9),
        ..Swing::default()
    };
    Target {
        keeper: Keeper {
            body,
            distance: ends,
            swing,
            sideways: Some(strafes),
        },
        written: body,
        judge: None,
        sweep: Sweep {
            ends,
            chance: 0.33,
            pause: always(pause),
            rests: None,
            delay: DELAY,
        },
        own: strafes,
        formula: Times { ends, swing },
        plan: Plan::new(Effort::Usual).expect("the effort allows a search"),
    }
}

/// Bots that gain speed slowly or rest at the ends move more like in the source with the settings that are found, in runs
/// that the search has not seen. The result is always the same.
#[test]
fn searches_find_better_times() {
    for (acceleration, pause) in [(1500.0, 0.0), (8000.0, 1.0)] {
        let target = target(acceleration, pause);
        let found = target.tune().expect("the formula is not the best");
        assert_eq!(target.tune(), Some(found));
        let course = target.course(
            KOVAAKS.distance_search.last + KOVAAKS.distance_search.last_runs
                ..KOVAAKS.distance_search.last + 2 * KOVAAKS.distance_search.last_runs,
            &[],
        );
        let course = course.expect("the bot turns around");
        let [found, formula] = [found, target.formula].map(|times| target.gap(&course, &times));
        assert!(
            found < 0.7 * formula,
            "{acceleration}: {found} instead of {formula}"
        );
    }
}

/// Without time for it, nothing is searched.
#[test]
fn quick_conversions_do_not_search() {
    assert!(Plan::new(Effort::Quick).is_none());
}
