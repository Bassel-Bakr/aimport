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
        let sense = Sense {
            ways: [0.0; 2],
            close: [false; 4],
        };
        let dice = &mut Dice(1);
        assert!(bursts.blink(1.0, 500.0, 0.0, dice).is_some());
        let (mut gone, frame, whole) = (0.0_f32, (1.0 / rate) as f32, time as f32);
        for number in 1.. {
            let burst = bursts.step(Moment::Frame, sense, f64::from(number) / rate, dice);
            gone += frame;
            let is_over = gone >= whole;
            let part = if is_over { 1.0 } else { gone / whole };
            assert_eq!(burst.arrives, is_over, "{time} s at {rate}: {number}");
            assert_eq!(burst.part, Some(f64::from(part)), "{time} s at {rate}");
            if is_over {
                assert!(rate != 60.0 || time != 1.0 || number == 61, "{number}");
                break;
            }
        }
    }
}
