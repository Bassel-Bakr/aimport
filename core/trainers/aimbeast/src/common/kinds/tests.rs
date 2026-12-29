//! Tests for what bots have in common.

use super::*;
use contracts::scenario::Sourced;

/// The value of several lighter bots counts more than that of a single heavier one, and the first one if two are equally common.
#[test]
fn equal_values_count_together() {
    for (bots, expected) in [
        (
            vec![(2.0, 5.0), (1.5, 30.0), (1.0, 30.0)],
            Some((30.0, true)),
        ),
        (
            vec![(2.0, 5.0), (1.0, 30.0), (1.0, 30.0)],
            Some((5.0, true)),
        ),
        (vec![(1.0, 5.0), (3.0, 5.0)], Some((5.0, false))),
        (vec![], None),
    ] {
        let kinds: Vec<_> = bots
            .iter()
            .map(|(weight, radius)| kind(*weight, *radius))
            .collect();
        let found = shared(&kinds.iter().collect::<Vec<_>>(), |bot| bot.free_radius);
        assert_eq!(found, expected, "{bots:?}");
    }
}

/// Returns a kind of bots with a weight and a radius that it keeps free.
fn kind(weight: f64, free_radius: f64) -> BotKind {
    BotKind {
        name: String::new(),
        weight,
        places: Vec::new(),
        profile: Some(Sourced::unsourced(Bot {
            free_radius,
            ..simulation::samples::runner()
        })),
    }
}
