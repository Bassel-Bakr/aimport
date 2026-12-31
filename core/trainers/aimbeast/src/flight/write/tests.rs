//! Tests for flights, which play how the game turns a bot around at several frame rates.

use super::*;
use crate::AIMBEAST;
use contracts::scenario::profiles::{Held, Jumps};

/// Frame rates, from slow computers to the fastest ones.
const RATES: [f64; 9] = [30.0, 45.0, 60.0, 90.0, 144.0, 240.0, 480.0, 2000.0, 4000.0];

/// A frame rate that is as good as none.
const EXACT: f64 = 200_000.0;

/// How long a turn is played in seconds.
const TIME: f64 = 1.5;

/// Returns the records of a bot with this flight, whose movement up and down has these times.
fn written(flight: Flight, swing: Swing) -> Vec<NamedValue> {
    let movement = Movement {
        flight: Some(flight),
        ..Movement::default()
    };
    let pattern = Pattern {
        upward: Some(swing),
        ..Pattern::default()
    };
    records(
        &pattern,
        &movement,
        pattern.first.upward,
        (None, false),
        &mut Vec::new(),
        &mut Vec::new(),
    )
}

/// A bot whose way down has no speed of its own falls there as fast as gravity makes it, and one without gravity stays up.
#[test]
fn ways_down_without_a_speed_are_falls() {
    let time = Range::new(1.0, 2.0);
    let swing = Swing {
        there: time,
        back: time,
        pause: Range::new(0.1, 0.2),
        ..Swing::default()
    };
    for (pull, speed) in [(900.0, 1800.0), (0.0, 0.0)] {
        let flight = Flight {
            down_speed: 0.0,
            down_acceleration: 0.0,
            pull,
            ..even(1000.0, 2000.0, 0.0)
        };
        let records = written(flight, swing);
        let down = ["FlyDownSpeed", "FlyDownAcceleration"].map(|name| found(&records, name));
        assert_eq!(down, [speed, pull]);
    }
}

/// A bot that only holds its key for up falls while it does not, although its key for down has a speed. Gravity alone also brakes its way up. A new bot holds the key as likely as at any other moment. Until 2026-12-30, such a bot stayed at its height, as in "eth Pasu Micro Medium".
#[test]
fn bots_that_only_fly_up_fall_in_between() {
    let movement = Movement {
        flight: Some(Flight {
            pull: 240.0,
            down_speed: 610.0,
            ..even(520.0, 520.0, 100_000.0)
        }),
        ..Movement::default()
    };
    let up = Jumps {
        interval: Range::new(0.25, 0.75),
        held: Held::ByChance(0.4),
    };
    let pattern = Pattern {
        upward: Some(Swing {
            there: Range::new(0.0, 1.6),
            back: Range::new(0.0, 2.4),
            ..Swing::default()
        }),
        lifts: [Some(up), None],
        ..Pattern::default()
    };
    let records = records(
        &pattern,
        &movement,
        pattern.first.upward,
        (None, false),
        &mut Vec::new(),
        &mut Vec::new(),
    );
    for (name, expected) in [
        ("FlyUpSpeed", 520.0),
        ("FlyUpAcceleration", 520.0),
        ("FlyUpDeceleration", 240.0),
        ("FlyDownAcceleration", 240.0),
        ("FlyUpWeight", 0.8),
        ("FlyDownWeight", 1.2),
    ] {
        let found = found(&records, name);
        assert!((found - expected).abs() < 1e-4, "{name}: {found}");
    }
}

/// Returns a number of some records, or 0 if they don't have it.
fn found(records: &[NamedValue], name: &str) -> f64 {
    let record = records.iter().find(|(key, _)| *key == name);
    match record.map(|(_, value)| value) {
        Some(Value::Float(number)) => f64::from(*number),
        _ => 0.0,
    }
}

/// Plays how a bot turns around from its full speed up, and returns its height and its speed up after each frame. In
/// the game, the bot has no direction in at least one frame of a pause (`AB_M_BOT.txt` L2095), and its speed goes to that
/// of its direction in steps (L8328).
fn turned(records: &[NamedValue], rate: f64) -> Vec<[f64; 2]> {
    let frame = 1.0 / rate;
    let number = |name| found(records, name);
    let pause = number("FlyPauseTimeMin");
    let rests = if pause > 0.0 {
        (pause / frame).ceil().max(1.0) as usize
    } else {
        0
    };
    let [mut height, mut speed] = [0.0, number("FlyUpSpeed")];
    let play = |index| {
        let aim = if index < rests {
            0.0
        } else {
            -number("FlyDownSpeed")
        };
        let gain = if speed > 0.0 {
            number("FlyUpDeceleration")
        } else {
            number("FlyDownAcceleration")
        };
        speed += (aim - speed).clamp(-gain * frame, gain * frame);
        height += speed * frame;
        [height, speed]
    };
    (0..(TIME * rate) as usize).map(play).collect()
}

/// Returns a flight that is the same up and down, and loses this share of its speed in a second while it turns around.
fn even(speed: f64, acceleration: f64, turning: f64) -> Flight {
    Flight {
        up_speed: speed,
        down_speed: speed,
        up_acceleration: acceleration,
        down_acceleration: acceleration,
        turning,
        stopping: Some(turning),
        ..Flight::default()
    }
}

/// A bot turns around in the same way at each frame rate, whether friction stops it at once, soon or not at all. It is
/// never more than two frames off, and never faster than its acceleration makes it.
#[test]
fn turns_are_the_same_at_each_frame_rate() {
    let long = Range { min: 1.0, max: 2.0 };
    let swing = Swing {
        there: long,
        back: long,
        ..Swing::default()
    };
    for [speed, acceleration, turning] in [
        [400.0, 800.0, 100_000.0],
        [1200.0, 6000.0, 100_000.0],
        [400.0, 800.0, 20.0],
        [400.0, 800.0, 2.0],
        [400.0, 800.0, 0.0],
    ] {
        let records = written(even(speed, acceleration, turning), swing);
        let [exact, _] = turned(&records, EXACT).pop().expect("it has frames");
        for rate in RATES {
            let steps = turned(&records, rate);
            let case = format!("{speed} {acceleration} {turning} at {rate}");
            for (index, [_, now]) in steps.iter().enumerate() {
                let most = acceleration * (index + 1) as f64 / rate;
                assert!(-now <= most + 0.01, "{case}: {now} in frame {index}");
            }
            let [height, _] = steps.last().expect("it has frames");
            let most = speed * (2.0 / rate + 0.002);
            assert!((height - exact).abs() <= most, "{case}: {height} {exact}");
        }
    }
}

/// Only a bot that slows down much faster than it speeds up pauses in its turns.
#[test]
fn only_strong_brakes_need_a_pause() {
    let long = Range { min: 1.0, max: 2.0 };
    let swing = Swing {
        there: long,
        back: long,
        ..Swing::default()
    };
    for (turning, pauses) in [(0.0, false), (2.0, false), (20.0, true)] {
        let records = written(even(400.0, 800.0, turning), swing);
        let pause = found(&records, "FlyPauseTimeMin");
        let time = found(&records, "FlyUpMinTime");
        assert_eq!(pause > 0.0, pauses, "{turning}: {pause}");
        assert!((time + pause - 1.0).abs() < 1e-6, "{turning}: {time}");
    }
}

/// A bot whose friction stops it at once starts again from rest.
#[test]
fn stops_at_once_are_exact() {
    let [speed, acceleration] = [400.0, 800.0];
    let long = Range { min: 1.0, max: 2.0 };
    let swing = Swing {
        there: long,
        back: long,
        ..Swing::default()
    };
    let records = written(even(speed, acceleration, 100_000.0), swing);
    let gains = speed / acceleration;
    let wanted = -speed * (TIME - gains / 2.0);
    let [height, _] = turned(&records, EXACT).pop().expect("it has frames");
    assert!((height - wanted).abs() < 1.0, "{height} {wanted}");
    let time = found(&records, "FlyUpMinTime") + found(&records, "FlyPauseTimeMin");
    assert!((time - 1.0).abs() < 1e-6, "{time}");
}

/// A bot whose highest speed is far beyond what it reaches gets the one that it has at the end of a long way after a short
/// one, a part of which it needs to brake.
#[test]
fn speeds_out_of_reach_do_not_count() {
    let time = Range { min: 0.8, max: 0.9 };
    let swing = Swing {
        there: time,
        back: time,
        ..Swing::default()
    };
    let records = written(even(100_000.0, 900.0, 5.0), swing);
    let slow = found(&records, "FlyUpDeceleration");
    let way = |before: f64, index: usize| {
        let time = [time.min, time.max][index % 2];
        900.0 * (time - before / slow)
    };
    let reached = (0..100).fold(0.0, way);
    let speed = found(&records, "FlyUpSpeed");
    assert!((speed / reached - 1.0).abs() < 0.03, "{speed} {reached}");
    assert_eq!(found(&records, "FlyPauseTimeMin"), 0.0);
}

/// A bot that friction stops from the speed that it reaches in a short way rests in its pauses, even if it could be much faster. One that keeps most of its speed goes on.
#[test]
fn pauses_go_by_the_speed_that_a_bot_reaches() {
    let swing = |way: f64, pause: f64| Swing {
        there: Range { min: way, max: way },
        back: Range { min: way, max: way },
        pause: Range {
            min: pause,
            max: pause,
        },
        ..Swing::default()
    };
    let movement = Movement {
        air_friction: 0.24,
        flight: Some(Flight {
            stopping: None,
            ..even(3000.0, 1350.0, 0.0)
        }),
        ..Movement::default()
    };
    let rest = |way: f64, pause: f64| {
        let pattern = Pattern {
            upward: Some(swing(way, pause)),
            ..Pattern::default()
        };
        let records = records(
            &pattern,
            &movement,
            pattern.first.upward,
            (None, false),
            &mut Vec::new(),
            &mut Vec::new(),
        );
        found(&records, "FlyPauseTimeMin")
    };
    assert_eq!(rest(0.4, 2.5), 2.5);
    assert_eq!(rest(2.0, 0.1), 0.0);
}

/// The pause in which a bot stops never takes all the time of its way, because a timer without a time never ends.
#[test]
fn short_ways_keep_some_time() {
    let short = Range {
        min: 0.02,
        max: 1.0,
    };
    let swing = Swing {
        there: short,
        back: short,
        ..Swing::default()
    };
    let records = written(even(400.0, 800.0, 20.0), swing);
    assert!((found(&records, "FlyUpMinTime") - AIMBEAST.flight_write.shortest).abs() < 1e-6);
    let still = Swing {
        there: Range::default(),
        ..swing
    };
    let records = written(even(400.0, 800.0, 20.0), still);
    assert_eq!(found(&records, "FlyUpMinTime"), 0.0);
}

/// A first way that is shorter than later ones is one of an event, which leads as far as the bot gets from rest in its time, up or down. If all are alike, there is no event.
#[test]
fn short_first_ways_are_events() {
    let way = Way {
        speed: 200.0,
        acceleration: 400.0,
        deceleration: 400.0,
    };
    let time = |time: f64| Range::new(time, time);
    let swing = |first: Option<f64>| Swing {
        there: time(2.0),
        back: time(2.0),
        first: first.map(time),
        ..Swing::default()
    };
    for (first, half, length) in [
        (Some(1.0), Half::There, Some(150.0)),
        (Some(1.0), Half::Back, Some(-150.0)),
        (Some(0.25), Half::There, Some(12.5)),
        (Some(2.0), Half::There, None),
        (None, Half::There, None),
    ] {
        let event = shorter(swing(first), half, [way; 2]);
        let found = event.and_then(|event| event.power).map(Range::mean);
        assert_eq!(found, length, "{first:?}, {half:?}");
    }
}
