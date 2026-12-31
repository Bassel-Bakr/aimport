//! Tests for how the health of bots grows.

use super::*;
use crate::samples::{RATES, TIMES, due};
use crate::stage::alarms::before;
use crate::stage::customs::Heals;

/// Each step of the health of a bot comes after as many frames as in the game, at all rates and for all times (AB_M_BOT 62466, 0x143079108).
#[test]
fn health_has_the_frames_of_the_game() {
    for (rate, interval) in RATES
        .into_iter()
        .flat_map(|rate| TIMES.map(|time| (rate, time)))
    {
        let heals = Heals {
            interval,
            amount: 1.0,
        };
        let custom = Custom {
            heals: Some(heals),
            ..Custom::default()
        };
        let beat = 1.0 / rate;
        let mut vitals = Vitals::new(Some(&custom), beat);
        let found = (1..).filter(|frame| {
            let now = f64::from(*frame) * beat;
            vitals.heals < before(now) && vitals.gain(&custom, (now, beat)).0 > 0.0
        });
        let found: Vec<_> = found.take(4).collect();
        let expected: Vec<_> = (1..=4)
            .map(|round| round * due(interval, rate) as i32)
            .collect();
        assert_eq!(found, expected, "{interval} s at {rate}");
    }
}
