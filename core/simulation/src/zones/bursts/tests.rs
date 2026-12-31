//! Tests of the ways of blinks. Their rules are tested by the game that has them, and the moves by the tests of bots.

use super::*;
use crate::samples::RATES;
use constants::Numbers;

/// A blink is turned around the first axis of the map, so one along that axis stays level, and one along the second axis
/// leads up. What it ends higher comes on top.
#[test]
fn blinks_are_turned_around_an_axis_of_the_map() {
    let aim = Aim {
        level: [0.0, 1.0],
        tilt: 90.0,
        way: 500.0,
        lift: 20.0,
    };
    let is_at = |found: Point, expected: [f64; 3]| {
        assert!((found - Point::from(expected)).length() < 1e-9, "{found:?}");
    };
    is_at(aim.turned(Point::new(1.0, 0.0, 0.0)), [500.0, 0.0, 20.0]);
    is_at(aim.turned(Point::new(0.0, 1.0, 0.0)), [0.0, 0.0, 520.0]);
    is_at(aim.turned(Point::new(0.0, -1.0, 0.0)), [0.0, 0.0, -480.0]);
}

/// The rules.
static BURSTS: Numbers<Bursting> = Numbers::new("aimbeast/bursts");

/// A blink adds up the frames in which it moves in numbers of 32 bits, and ends with the one in which that is its time or more (`MoveComponentTo`, 0x142a1cbd2 to 0x142a1cbf3 in Aimbeast). So one of a
/// second needs 61 frames at 60 per second. On its way, it is where these numbers say.
#[test]
fn blinks_have_the_frames_of_the_game() {
    for (rate, time) in RATES
        .into_iter()
        .flat_map(|rate| [0.1, 0.2, 0.5, 1.0].map(|time| (rate, time)))
    {
        let settings = [("blink.time.min", time), ("blink.time.max", time)];
        let mut bursts = BURSTS.bursts(&settings, 0.0);
        bursts.keep_time(1.0 / rate);
        let dice = &mut Dice(1);
        bursts.blink(1.0, 500.0, 0.0, dice);
        let (mut gone, frame, whole) = (0.0_f32, (1.0 / rate) as f32, time as f32);
        for number in 1.. {
            let ([.., arrives], shown) = bursts.count_down(1.0 / rate);
            gone += frame;
            let is_over = gone >= whole;
            let part = if is_over { 1.0 } else { gone / whole };
            assert_eq!(arrives, is_over, "{time} s at {rate}: {number}");
            assert_eq!(shown, Some(f64::from(part)), "{time} s at {rate}");
            if is_over {
                assert!(rate != 60.0 || time != 1.0 || number == 61, "{number}");
                break;
            }
        }
    }
}

/// Lets a bot blink with these settings because of a hit while it goes in some directions, and tells whether it wants to blink.
fn hit(bursts: &mut Bursts, ways: [f64; 2]) -> bool {
    let sense = Sense {
        ways,
        close: [false; 4],
    };
    let burst = bursts.step(Moment::Hit, sense, 0.0, &mut Dice(1));
    burst.aim.is_some()
}

/// A blink with a speed of 0 is over in the next frame, because the game divides by 0 to 0 (AB_M_BOT 85156, 0x143192711 to 0x14319279c). Any other one takes its time.
#[test]
fn blinks_without_a_speed_are_over_at_once() {
    let mut gone = 0.0_f32;
    let whole = (1..).find(|_: &usize| {
        gone += (1.0 / 240.0) as f32;
        gone >= 1.0
    });
    for (speed, frames) in [(0.0, Some(1)), (500.0, whole)] {
        let settings = [
            ("blink.has_speed", 1.0),
            ("blink.speed.min", speed),
            ("blink.speed.max", speed),
        ];
        let mut bursts = BURSTS.bursts(&settings, 0.0);
        bursts.keep_time(1.0 / 240.0);
        bursts.blink(1.0, 502.0, 0.0, &mut Dice(1));
        let found = (1..=1000).find(|_| bursts.count_down(1.0 / 240.0).0[3]);
        assert_eq!(found, frames, "{speed}");
    }
}

/// With `OverrideActiveBlink?`, a bot that stands still draws no way for another blink, but goes on in that direction after the first one, which is none (AB_M_BOT 83631 before 83708, and 13563).
#[test]
fn blinks_note_a_direction_that_is_none() {
    let names = [
        "is_on",
        "is_by_hit",
        "chance",
        "follows",
        "is_open",
        "steers",
    ];
    let settings = names.map(|name| (format!("blink.{name}"), 1.0));
    let settings = settings
        .each_ref()
        .map(|(name, value)| (name.as_str(), *value));
    for stands in [false, true] {
        let mut bursts = BURSTS.bursts(&settings, 0.0);
        assert!(hit(&mut bursts, [1.0, 0.0]));
        bursts.blink(1.0, 500.0, 0.0, &mut Dice(1));
        assert!(!stands || !hit(&mut bursts, [0.0; 2]));
        assert!(bursts.count_down(SIMULATION.play.beat).0[3]);
        let sense = Sense {
            ways: [0.0; 2],
            close: [false; 4],
        };
        let burst = bursts.step(Moment::Delay(3), sense, 0.0, &mut Dice(1));
        let way = if stands { 0.0 } else { 1.0 };
        assert!(
            burst.arrives && burst.steer == Some([way, 0.0]),
            "{burst:?}"
        );
    }
}
