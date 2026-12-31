//! Tests for how bots shoot.

use super::*;
use crate::samples::{RATES, TIMES, due};
use crate::stage::alarms::before;

/// A bot pulls the trigger after as many frames as in the game, at all rates and for all times (AB_M_BOT 95857, 0x143079108).
#[test]
fn shots_have_the_frames_of_the_game() {
    for (rate, interval) in RATES
        .into_iter()
        .flat_map(|rate| TIMES.map(|time| (rate, time)))
    {
        let rifle = Rifle {
            muzzle: [0.0; 2],
            interval,
            pull: Pull::Volley(1),
            burst: (1, 0.0),
            ammo: 1000.0,
            reload: None,
            refill: 0.0,
            accuracy: 1.0,
            crit: 0.0,
            damage: [1.0; 2],
            knockback: [0.0; 2],
            slowdown: None,
            punch: [0.0; 2],
            shakes: 0.0,
            toss: None,
        };
        let beat = 1.0 / rate;
        let mut trigger = Trigger::of_nobody();
        trigger.pull(&rifle, (0.0, beat), || true);
        let found = (1..).filter(|frame| {
            let now = f64::from(*frame) * beat;
            let is_over = trigger.next < before(now);
            if is_over {
                trigger.pull(&rifle, (now, beat), || true);
            }
            is_over
        });
        let found: Vec<_> = found.take(4).collect();
        let expected: Vec<_> = (1..=4)
            .map(|round| round * due(interval, rate) as i32)
            .collect();
        assert_eq!(found, expected, "{interval} s at {rate}");
    }
}
