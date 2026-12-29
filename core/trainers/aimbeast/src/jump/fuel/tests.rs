//! Tests for the fuel of jetpacks, against the rule of the game in short frames.

use super::{Climber, Tank, lasting, share};
use contracts::scenario::profiles::{Fuel, Jetpack, Range};
use physics::heights::dice::Dice;

/// Frames per second of the runs, which are many so that the frames in which an empty jetpack is on count for little.
const RATE: f64 = 2000.0;

/// How much fuel is missing after a jetpack ran dry, and for how long it does nothing then.
const DRY: f64 = 0.25;

/// Returns a full tank that lasts for some time, of which so much comes back in each second.
fn full(size: f64, refill: f64) -> Tank {
    Tank::new(Fuel {
        size,
        refill,
        debt: DRY,
        block: DRY,
        deepest: 1.0,
        refills_in_air: true,
    })
}

/// Returns the same share as [`share`], frame by frame like the game does it (0x14106c440 of the other game, 3.9.16): a jetpack is on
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
                    (fuel, blocked) = (-DRY, now + DRY);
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
        (full(5.0, 1.0), Range::new(0.3, 0.5), 0.65, 60.0),
        (full(6.7, 1.0), Range::new(0.45, 1.2), 0.65, 60.0),
        (full(2.0, 0.8), Range::new(0.1, 0.3), 0.5, 48.0),
        (full(0.1, 999.0), Range::new(0.3, 0.5), 0.24, 60.0),
    ];
    for (tank, interval, chance, run) in cases {
        let [ours, theirs] = [share, played].map(|play| play(tank, interval, chance, run));
        assert!(
            (ours - theirs).abs() < 0.01,
            "{tank:?}: {ours} and {theirs}"
        );
    }
}

/// Returns a bot that rises with 300 cm/s and falls with 2400 cm/s², between a floor and a ceiling with so much room, and appears in the middle.
fn climber(room: f64) -> Climber {
    Climber {
        heights: [0.0, room, room / 2.0],
        jetpack: Jetpack {
            acceleration: 6000.0,
            speed: 300.0,
            air_control: 1.0,
            delay: 0.0,
            fuel: None,
        },
        gravity: 2400.0,
        terminal: f64::INFINITY,
        jump: 0.0,
        interval: Range::new(0.3, 0.5),
    }
}

/// The new share lies between that of an empty tank and that of the key, and the bot is as high with it as with its fuel. The full tank at the start counts for more
/// in a short run. A bot that appears above no floor and below no ceiling has such a share too.
#[test]
fn bots_are_as_high_as_with_their_fuel() {
    let tank = full(5.0, 1.0);
    for room in [1000.0, 3000.0, f64::INFINITY] {
        let mut climber = climber(room);
        if room.is_infinite() {
            climber.heights = [f64::NEG_INFINITY, f64::INFINITY, 0.0];
        }
        let shares = [30.0, 60.0].map(|run| climber.chance(0.65, run, tank));
        assert!(
            shares[0] > shares[1] && shares[0] < 0.65,
            "{room}: {shares:?}"
        );
        let empty = 0.65 * share(Tank { fuel: 0.0, ..tank }, climber.interval, 0.65, 60.0);
        assert!(shares[1] > empty, "{room}: {shares:?} {empty}");
        let [wanted, found] = [(0.65, Some(tank)), (shares[1], None)]
            .map(|(chance, tank)| climber.height(chance, 60.0, tank));
        let least = climber.height(empty, 60.0, None);
        assert!(
            (wanted - found).abs() < 0.05 * (wanted - least).abs(),
            "{room}: {wanted} {found} {least}"
        );
    }
}

/// Fuel that comes back faster than the key takes it never ends.
#[test]
fn enough_fuel_changes_nothing() {
    let tank = full(100.0, 1.0);
    assert_eq!(share(tank, Range::new(0.1, 0.3), 0.3, 60.0), 1.0);
}
