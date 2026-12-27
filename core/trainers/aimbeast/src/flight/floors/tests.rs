//! Tests for flights, which play the rule of the game from the head of this file.

use super::*;
use crate::AIMBEAST;
use crate::file::format::Value;
use physics::heights::dice::Dice;

/// Length of a run in seconds.
const TIME: f64 = 60.0;

/// Frame rates, from slow computers to the fastest ones.
const RATES: [f64; 5] = [30.0, 60.0, 144.0, 480.0, 2000.0];

/// Time in seconds between two single long frames.
const BETWEEN: f64 = 1.7;

/// Returns a flight that is the same up and down.
fn even(speed: f64, acceleration: f64, deceleration: f64) -> [Way; 2] {
    [Way {
        speed,
        acceleration,
        deceleration,
    }; 2]
}

/// Returns how far up and down a bot looks.
fn ranges(records: &[NamedValue]) -> [f64; 2] {
    HEIGHTS.map(|name| {
        let record = records.iter().find(|(key, _)| *key == name);
        match record.map(|(_, value)| value) {
            Some(Value::Float(range)) => f64::from(*range),
            _ => 50.0,
        }
    })
}

/// Returns the lowest and the highest place of a bot that starts in a room from 0 to a height, and takes new
/// directions after random times up to 1.5 s. Each frame has the usual length, and one now and then may be longer.
fn play(
    ways: [Way; 2],
    ranges: [f64; 2],
    height: f64,
    [usual, long]: [f64; 2],
    seed: u64,
) -> [f64; 2] {
    let longest = 1.5;
    let mut dice = Dice(seed);
    let (mut now, mut hitch) = (0.0, BETWEEN);
    let (mut place, mut speed, mut is_up) = (height * dice.roll(), 0.0, dice.roll() < 0.5);
    let (mut until, mut is_turned) = (longest * dice.roll(), false);
    let mut ends = [place; 2];
    while now < TIME {
        let frame = if now < hitch { usual } else { long };
        hitch += if now < hitch { 0.0 } else { BETWEEN };
        now += frame;
        let is_near = [height - place, place].map(|gap| gap >= 0.0);
        let is_near = [
            is_near[0] && height - place < ranges[0],
            is_near[1] && place < ranges[1],
        ];
        let is_close = is_near[0] || is_near[1];
        if is_close && !is_turned {
            is_up = if is_up { !is_near[0] } else { is_near[1] };
        } else if !is_close && (is_turned || now >= until) {
            is_up ^= !is_turned;
            until = now + longest * dice.roll();
        }
        is_turned = is_close;
        let way = ways[usize::from(!is_up)];
        let aim = if is_up { way.speed } else { -way.speed };
        let is_braking = speed * aim < 0.0;
        let old = ways[usize::from(speed < 0.0)];
        let step = if is_braking {
            old.deceleration
        } else {
            way.acceleration
        } * frame;
        speed += (aim - speed).clamp(-step, step);
        place += speed * frame;
        ends = [ends[0].min(place), ends[1].max(place)];
    }
    ends
}

/// Bots stay in their room, whether their speed is low, too high for the room or never reached. With the usual
/// range of 50 cm, they leave it.
#[test]
fn bots_stay_in_their_room() {
    for (ways, height) in [
        (even(600.0, 800.0, 800.0), 500.0),
        (even(1000.0, 1000.0, 1000.0), 812.0),
        (even(100_000.0, 900.0, 900.0), 1064.0),
        (even(600.0, 800.0, 200.0), 1500.0),
        (even(11500.0, 4500.0, 4500.0), 8500.0),
    ] {
        let own = fit(ways, Some(height));
        let ranges = ranges(&records(own, Some(height)));
        let mut leaves = false;
        for (seed, rate) in (0..20).flat_map(|seed| RATES.map(|rate| (seed, rate))) {
            let frame = [1.0 / rate; 2];
            let [low, high] = play(own, ranges, height, frame, seed);
            assert!(
                low > -10.0 && high < height + 10.0,
                "{ways:?} at {rate}: {low} {high}"
            );
            let [low, high] = play(ways, [50.0; 2], height, frame, seed);
            leaves |= low < -50.0 || high > height + 50.0;
        }
        assert!(leaves, "{ways:?}");
    }
}

/// Single long frames never let a bot pass a floor or a ceiling for good, also if it stops at once.
#[test]
fn bots_come_back_after_long_frames() {
    for (ways, height) in [
        (even(400.0, 800.0, 400_000.0), 500.0),
        (even(1200.0, 6000.0, 1_200_000.0), 800.0),
        (even(600.0, 800.0, 800.0), 500.0),
    ] {
        let own = fit(ways, Some(height));
        let ranges = ranges(&records(own, Some(height)));
        let most = own[0].speed * AIMBEAST.flight_floors.frame;
        for (seed, rate) in (0..20).flat_map(|seed| RATES.map(|rate| (seed, rate))) {
            let [low, high] = play(
                own,
                ranges,
                height,
                [1.0 / rate, AIMBEAST.flight_floors.frame],
                seed,
            );
            assert!(
                low > -most && high < height + most,
                "{ways:?} at {rate}: {low} {high}"
            );
        }
    }
}

/// A bot that fits in its room keeps its speed, one without a speed looks nowhere, and one that cannot slow down
/// stays as it is.
#[test]
fn other_flights_stay_the_same() {
    let ways = even(400.0, 800.0, 800.0);
    assert_eq!(fit(ways, Some(1000.0)), ways);
    assert_eq!(fit(ways, None), ways);
    let mut rises = even(2050.0, 1900.0, 2000.0);
    rises[1] = Way {
        speed: 0.0,
        acceleration: 0.0,
        deceleration: 2000.0,
    };
    let rises = fit(rises, Some(3500.0));
    assert_eq!(rises[1].speed, 0.0);
    assert_eq!(ranges(&records(rises, Some(3500.0)))[1], 0.0);
    let endless = even(2050.0, 1900.0, 0.0);
    assert_eq!(fit(endless, Some(3500.0)), endless);
    assert!(records(endless, Some(3500.0)).is_empty());
}
