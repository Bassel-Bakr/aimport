//! Tests for two keys that a flying bot holds by chance.

use super::*;

/// Returns a key that is held in this share of its intervals of 1 to 1.5 s.
fn key(chance: f64) -> Jumps {
    Jumps {
        interval: Range::new(1.0, 1.5),
        held: Held::ByChance(chance),
    }
}

/// A bot moves up while it holds only the key for that, so for `p (1 - q)` of its time, and down for `q (1 - p)`. The rest is the time with neither or both.
#[test]
fn both_keys_or_none_are_a_rest() {
    for (up, down) in [(0.25, 0.25), (0.5, 0.5), (0.8, 0.3)] {
        let swing = crossed([key(up), key(down)]).expect("it moves both ways");
        let [there, back, pause] = [swing.there, swing.back, swing.pause].map(Range::mean);
        let moves = up * (1.0 - down) + down * (1.0 - up);
        let count = |share: f64, time: f64| share / time;
        let [ups, downs] = [
            count(up * (1.0 - down), there),
            count(down * (1.0 - up), back),
        ];
        let found = (ups * there + downs * back) / (ups * (there + pause) + downs * (back + pause));
        assert!((found - moves).abs() < 0.02, "{up} {down}: {found}");
        assert!(swing.there.min >= 0.0 && swing.pause.min >= 0.0);
    }
}

/// Keys that are always held keep a bot at its height, and it moves in one direction only if just one of them is.
#[test]
fn keys_that_never_change_are_no_way() {
    assert_eq!(crossed([key(1.0), key(1.0)]), None);
    assert_eq!(crossed([key(1.0), key(0.5)]), None);
}

/// A bot that only holds the key for up rises for `p` of its time and falls for the rest. With the chance `p`, it holds the key for `1 / (1 - p)` intervals in a row on average, and not for `1 / p`.
#[test]
fn single_keys_leave_falls() {
    for chance in [0.25, 0.4, 0.8] {
        let swing = alone(key(chance)).expect("it moves both ways");
        let [there, back] = [swing.there, swing.back].map(Range::mean);
        assert!(
            (there * (1.0 - chance) / 1.25 - 1.0).abs() < 0.05,
            "{chance}: {there}"
        );
        assert!(
            (back * chance / 1.25 - 1.0).abs() < 0.05,
            "{chance}: {back}"
        );
        assert_eq!(swing.pause, Range::default());
    }
}
