//! Tests for the timer after which a bot tries to jump.

use super::*;
use crate::SIMULATION;

/// Returns a range with one value.
fn always(value: f64) -> Range {
    Range::new(value, value)
}

/// Returns how a bot jumps that tries it after half a second, and after a fifth of a second in the air.
fn hops() -> Hops {
    Hops {
        pause: always(0.5),
        air_pause: always(0.2),
        chance: 1.0,
        speed: 500.0,
        most: 1,
        room: f64::NEG_INFINITY,
        restarts: true,
    }
}

/// Returns when a bot jumps in two seconds with some room above it. After a jump it is in the air for some time.
fn jumps(hops: &Hops, above: f64, flight: f64) -> Vec<f64> {
    let (mut hopper, mut dice) = (Hopper::default(), Dice(7));
    let (mut found, mut lands, mut spring) = (Vec::new(), 0.0, Spring::default());
    hopper.begin(Some(hops), 0, (0.0, SIMULATION.play.beat), &mut dice);
    for now in (1..=480).map(|count| f64::from(count) * SIMULATION.play.beat) {
        if spring.jumps(hops.most, lands == 0.0).is_some() && lands == 0.0 {
            lands = now + flight;
        }
        if lands > 0.0 && now >= lands {
            lands = 0.0;
            spring.land();
            hopper.land(Some(hops));
        }
        if hopper.count_down(SIMULATION.play.beat).contains(&true) {
            hopper.begin(
                Some(hops),
                spring.count,
                (now, SIMULATION.play.beat),
                &mut dice,
            );
        }
        if hopper.wants(
            hops,
            (spring.count, lands == 0.0),
            above,
            (now, SIMULATION.play.beat),
            &mut dice,
        ) {
            hopper.jump();
            found.push(now);
            spring.press(hops.speed);
        }
    }
    found
}

/// Compares some times with those that are wanted, which may each come a few frames later.
fn assert_times(found: &[f64], wanted: &[f64]) {
    assert_eq!(found.len(), wanted.len(), "{found:?}");
    for (time, wanted) in found.iter().zip(wanted) {
        assert!(
            (-1e-9..8.0 * SIMULATION.play.beat).contains(&(time - wanted)),
            "{found:?}"
        );
    }
}

/// Landing begins the time until the next jump anew if the bot has two timers. With one, that goes on in the air.
#[test]
fn landing_begins_the_timer_anew() {
    assert_times(&jumps(&hops(), 100.0, 0.3), &[0.5, 1.3]);
    let one = Hops {
        restarts: false,
        air_pause: always(0.5),
        ..hops()
    };
    assert_times(&jumps(&one, 100.0, 0.3), &[0.5, 1.0, 1.5, 2.0][..3]);
}

/// A bot jumps in the air as often as it can, after its shorter time.
#[test]
fn bots_jump_again_in_the_air() {
    let twice = Hops { most: 2, ..hops() };
    assert_times(&jumps(&twice, 100.0, 0.7), &[0.5, 0.7, 1.7, 1.9]);
}

/// Without luck, room or a floor, a bot does not jump.
#[test]
fn some_tries_fail() {
    let unlucky = Hops {
        chance: 0.0,
        ..hops()
    };
    let tall = Hops {
        room: 200.0,
        ..hops()
    };
    assert!(jumps(&unlucky, 100.0, 0.3).is_empty());
    assert!(jumps(&tall, 100.0, 0.3).is_empty());
    assert_eq!(jumps(&tall, 300.0, 0.3).len(), 2);
    let mut hopper = Hopper::default();
    hopper.begin(Some(&hops()), 0, (0.0, SIMULATION.play.beat), &mut Dice(7));
    assert!(!hopper.wants(
        &hops(),
        (0, false),
        100.0,
        (1.0, SIMULATION.play.beat),
        &mut Dice(7)
    ));
}

/// Two wishes for a jump before a movement are one jump, one jump in the air is lost without one from the ground, and walking brings all of them back. A jump right
/// after another one does not count.
#[test]
fn movements_use_up_jumps() {
    let mut spring = Spring::default();
    spring.press(500.0);
    spring.press(600.0);
    assert_eq!((spring.jumps(2, true), spring.count), (Some(600.0), 1));
    spring.press(500.0);
    assert_eq!((spring.jumps(2, false), spring.count), (Some(500.0), 1));
    assert_eq!(spring.jumps(2, false), None);
    spring.press(500.0);
    assert_eq!((spring.jumps(2, false), spring.count), (Some(500.0), 2));
    assert_eq!(spring.jumps(2, false), None);
    spring.press(500.0);
    assert_eq!(spring.jumps(2, false), None);
    spring.land();
    spring.press(500.0);
    assert_eq!((spring.jumps(1, false), spring.count), (None, 1));
}
