//! Tests for the fuel of jetpacks, against the rule of the game in short frames.

use super::{Tank, lasting, share};
use contracts::scenario::profiles::Range;
use physics::heights::dice::Dice;

/// Frames per second of the runs, which are many so that the frames in which an empty jetpack is on count for little.
const RATE: f64 = 2000.0;

/// Returns the same share as [`share`], frame by frame like the game does it (0x14106c440 in KovaaKs 3.9.16): a jetpack is on
/// while its key is held, nothing blocks it and its fuel is not below 0. At 0, the fuel becomes -0.25 and a timer blocks it
/// for 0.25 s. While it is off, some fuel comes back.
fn played(tank: Tank, interval: Range, chance: f64, run: f64) -> f64 {
    let mut dice = Dice(5);
    let [mut held, mut on] = [0_u32; 2];
    for _ in 0..1000 {
        let (mut fuel, mut blocked, mut until, mut is_held) = (tank.size, 0.0, 0.0, false);
        for frame in 0..(run * RATE) as usize {
            let now = frame as f64 / RATE;
            if now >= until {
                until += lasting(dice.within(interval));
                is_held = dice.roll() < chance;
            }
            held += u32::from(is_held);
            if is_held && now >= blocked && fuel >= 0.0 {
                on += 1;
                fuel -= 1.0 / RATE;
                if fuel <= 0.0 {
                    (fuel, blocked) = (-0.25, now + 0.25);
                }
            } else {
                fuel = (fuel + tank.refill / RATE).min(tank.size);
            }
        }
    }
    f64::from(on) / f64::from(held)
}

/// A jetpack is on for as long as in the game, whether its fuel comes back slowly or at once.
#[test]
fn jetpacks_are_on_for_as_long_as_in_the_game() {
    let cases = [
        (Tank::new(5.0, 1.0), Range::new(0.3, 0.5), 0.65, 60.0),
        (Tank::new(6.7, 1.0), Range::new(0.45, 1.2), 0.65, 60.0),
        (Tank::new(2.0, 0.8), Range::new(0.1, 0.3), 0.5, 48.0),
        (Tank::new(0.1, 999.0), Range::new(0.3, 0.5), 0.24, 60.0),
    ];
    for (tank, interval, chance, run) in cases {
        let [ours, theirs] = [share, played].map(|play| play(tank, interval, chance, run));
        assert!(
            (ours - theirs).abs() < 0.01,
            "{tank:?}: {ours} and {theirs}"
        );
    }
}

/// Fuel that comes back faster than the key takes it never ends.
#[test]
fn enough_fuel_changes_nothing() {
    let tank = Tank::new(100.0, 1.0);
    assert_eq!(share(tank, Range::new(0.1, 0.3), 0.3, 60.0), 1.0);
}
