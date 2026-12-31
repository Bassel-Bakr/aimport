//! Checks how long bots stay away.

use super::*;
use crate::file::kinds::{BOT, CHARACTER};

/// Reads the delay of a bot with these settings, whose character has the delays 1 and 5.
fn delay(settings: &[(&'static str, &'static str)]) -> Range {
    let delays = [("MinRespawnDelay", "1"), ("MaxRespawnDelay", "5")];
    let body = CHARACTER.settings(delays.into_iter());
    read(&BOT.settings(settings.iter().copied()), &body)
}

/// A bot comes back after the shortest time, also if its file does not say so. Only if that is off, the longest one
/// counts too.
#[test]
fn bots_come_back_after_the_shortest_time() {
    assert_eq!(delay(&[]), Range::new(1.0, 1.0));
    assert_eq!(delay(&[(SHORTEST, "true")]), Range::new(1.0, 1.0));
    assert_eq!(delay(&[(SHORTEST, "false")]), Range::new(1.0, 5.0));
}

/// With the switch, the shortest time counts itself, also if the longest one is shorter. Without it, the game draws a time between both.
#[test]
fn the_shortest_time_may_be_above_the_longest() {
    let delays = [("MinRespawnDelay", "3"), ("MaxRespawnDelay", "1")];
    let body = CHARACTER.settings(delays.into_iter());
    let read = |switch| super::read(&BOT.settings([(SHORTEST, switch)].into_iter()), &body);
    assert_eq!(read("true"), Range::new(3.0, 3.0));
    assert_eq!(read("false"), Range::new(1.0, 3.0));
}

/// Two different delays come back as they were written.
#[test]
fn delays_survive_the_way_back() {
    for (max, is_on) in [(1.0, "true"), (5.0, "false")] {
        let delay = Range::new(1.0, max);
        assert_eq!(write(delay), (SHORTEST, is_on.to_owned()));
    }
}
