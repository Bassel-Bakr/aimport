//! Tests of flights by the rules of Aimbeast. Whole flights are compared with the game where its files are read.

use super::*;
use crate::samples::RATES;
use constants::Numbers;
use contracts::scenario::profiles::Range;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::Rotation;
use serde_json::{from_value, json};

/// The rules.
static FLIGHT: Numbers<Flying> = Numbers::new("aimbeast/flight");

/// Returns a bot whose ends are 50 cm from its middle, and that begins to fly with 300 cm/s in one direction after 0.15 s. It reaches that speed at once.
fn flier(direction: &str) -> Wings {
    let weight = format!("{direction}.weight");
    let own = [
        (weight.as_str(), 1.0),
        ("is_scaled", 1.0),
        ("up.mark", 50.0),
        ("down.mark", 50.0),
        ("ceiling.sight", 10.0),
        ("floor.sight", 10.0),
    ];
    let both = ["up", "down"].map(|name| {
        let parts = [
            ("time.min", 100.0),
            ("time.max", 100.0),
            ("speed.min", 300.0),
            ("acceleration", 1e6),
            ("deceleration", 1e6),
        ];
        parts.map(|(part, value)| (format!("{name}.{part}"), value))
    });
    let both = both
        .as_flattened()
        .iter()
        .map(|(name, value)| (name.as_str(), *value));
    let mut wings = FLIGHT.wings(&own.into_iter().chain(both).collect::<Vec<_>>());
    wings.begin(0.0, &mut Dice(1));
    wings
}

/// Returns how high a bot is after each of some frames.
fn fly(wings: &mut Wings, obstacles: &Obstacles, start: f64, frames: usize) -> Vec<f64> {
    let (mut height, mut dice) = (start, Dice(1));
    let mut step = |number: usize| {
        let middle = Point::new(0.0, 0.0, height);
        height = wings.step(
            obstacles,
            middle,
            number as f64 * SIMULATION.play.beat,
            &mut dice,
        );
        height
    };
    (1..=frames).map(&mut step).collect()
}

/// Returns the height after a bot has flown for some frames at 300 cm/s times a factor, whose heights have 32 bits.
fn flown(start: f64, factor: f32, frames: usize) -> f64 {
    let way = 300.0 * factor * SIMULATION.play.beat as f32;
    let height = (0..frames).fold(start as f32, |height, _| height + way);
    f64::from(height)
}

/// A bot flies where the rules lead it, after the delay before its first choice, which ends in frame 36. It goes two steps in that, one of them as its time line begins (0x143073010). An event sends it the other way until it has flown that, which is
/// after 480 frames.
#[test]
fn bots_fly_by_rules() {
    let (mut wings, sky) = (flier("down"), Obstacles::default());
    let heights = fly(&mut wings, &sky, 0.0, 276);
    assert_eq!([heights[0], heights[34]], [0.0; 2]);
    let way = 300.0 * SIMULATION.play.beat;
    assert_eq!(
        [heights[35], heights[275]],
        [2, 242].map(|frames| flown(0.0, -1.0, frames))
    );
    assert!(wings.direction() < 0.0);
    wings.send(600.0, 0.0, &mut Dice(1));
    let heights = fly(&mut wings, &sky, 0.0, 960);
    let highest = heights.iter().copied().fold(0.0, f64::max);
    assert_eq!(heights[239], flown(0.0, 1.0, 240));
    assert!((600.0..600.0 + 1.5 * way).contains(&highest), "{highest}");
    assert_eq!(heights[959], flown(heights[719], -1.0, 240));
}

/// Something that changes the speed of a bot changes that of its flight.
#[test]
fn flights_have_a_factor() {
    let mut wings = flier("down");
    fly(&mut wings, &Obstacles::default(), 0.0, 36);
    for lift in [1.0, 0.5, 2.0] {
        wings.begin_frame();
        let height = wings.fly(0.0, lift, 1.0, &mut Dice(1));
        let height = height.expect("it flies");
        assert_eq!(height, flown(0.0, -lift as f32, 1), "{lift}");
        assert_eq!(wings.fly(0.0, lift, 1.0, &mut Dice(1)), None);
    }
}

/// A bot whose upper end is in a ceiling is pushed down again in each frame, although it does not move to the side. The look begins inside of the ceiling and ends there,
/// so each frame brings the bot 2 cm lower, until it is 2 cm below the ceiling. The game looks after it has flown. So the frame in which the bot begins to fly already knows the
/// ceiling, and the next one still goes by the same look.
#[test]
fn ceilings_push_bots_out_in_each_frame() {
    let ceiling = Solid {
        shape: Shape::Box,
        position: Point::new(0.0, 0.0, 200.0),
        rotation: Rotation::default(),
        size: Point::new(1000.0, 1000.0, 200.0),
        surface: Surface::Wall,
    };
    let heights = fly(&mut flier("up"), &Obstacles::new(&[ceiling]), 80.0, 100);
    assert_eq!(heights[34], 80.0);
    assert_eq!(
        [heights[35], heights[36], heights[45], heights[99]],
        [78.0, 78.0, 60.0, 48.0]
    );
}

/// A floor stops a flight 2 cm above the place where the bot would touch it. The game notes a height of -1 for the bot there if it has seen no floor, so one that really has this
/// height does not count (`Resolve Next Fly Location` 130 to 253 in `AB_M_BOT`).
#[test]
fn a_floor_at_the_height_for_none_is_none() {
    let lowest = |top: f64| {
        let floor = Solid {
            shape: Shape::Box,
            position: Point::new(0.0, 0.0, top - 100.0),
            rotation: Rotation::default(),
            size: Point::new(1000.0, 1000.0, 200.0),
            surface: Surface::Wall,
        };
        let heights = fly(&mut flier("down"), &Obstacles::new(&[floor]), 5.0, 60);
        heights.into_iter().fold(f64::INFINITY, f64::min)
    };
    assert_eq!([lowest(-52.0), lowest(-50.0)], [0.0, 2.0]);
    assert!(lowest(-51.0) < 0.0, "{}", lowest(-51.0));
}

/// A bot looks anew in each frame, also if it only flies up and down (`CheckWallDistance` 76265 to 76417 in `AB_M_BOT`). So a plate that is in its body at first is its floor once all of it is above
/// that, and it stays 2 cm above it on its way back.
#[test]
fn plates_become_floors_on_the_way_up() {
    let plate = Solid {
        shape: Shape::Box,
        position: Point::new(0.0, 0.0, 1011.0),
        rotation: Rotation::default(),
        size: Point::new(1000.0, 1000.0, 2.0),
        surface: Surface::Wall,
    };
    let (mut wings, plate) = (flier("down"), Obstacles::new(&[plate]));
    wings.send(200.0, 0.0, &mut Dice(1));
    let heights = fly(&mut wings, &plate, 1000.0, 480);
    let highest = heights.iter().copied().fold(0.0, f64::max);
    assert!(highest > 1190.0, "{highest}");
    assert_eq!(heights[479], 1064.0);
}

/// Rules without something that the simulation needs are a mistake. A program with compiled rules already stops because they are not its own ones.
#[test]
fn missing_rules_are_mistakes() {
    let rules = json!({ "inputs": [], "values": {}, "state": {}, "rules": { "begin": [] } });
    let error = from_value::<Flying>(rules).expect_err("a rule is missing");
    let reason = if cfg!(feature = "compiled-rules") {
        "these rules are not those that were compiled"
    } else {
        "\"find_shares\" is missing"
    };
    assert!(error.to_string().contains(reason), "{error}");
}

/// What a flight of the game knows of its speed (`FlyCurrentSpeed` and `FlyCurrentAcceleration` in `AB_M_BOT`).
#[derive(Debug, Default)]
struct Flight {
    /// Its speed, if that is what grows.
    speed: f32,
    /// Its acceleration, or the part of its speed that it has.
    acceleration: f32,
}

/// Returns a value that goes towards another one by the length of a frame times a speed (0x14129464e to 0x141294674). The last bit of a way, which the game goes at once, is left out here and in the rules
/// (docs/app.md).
fn interpolated(now: f32, goal: f32, frame: f32, speed: f32) -> f32 {
    let way = goal - now;
    let step = frame * speed;
    let way = if way < -step { -step } else { step.min(way) };
    way + now
}

impl Flight {
    /// Returns the height after a frame without a floor and a ceiling, line by line as `Update Fly V2 Acceleration` and `Resolve Next Fly Location` 418 to 470. The settings are the speeds, the
    /// accelerations and the decelerations up and down. A bot that rests only does this until it has no acceleration any more (78168 to 78202).
    fn fly(
        &mut self,
        way: f64,
        height: f32,
        frame: f32,
        is_scaled: bool,
        own: [[f32; 2]; 3],
    ) -> f32 {
        let [[up, down], [up_gain, down_gain], [up_loss, down_loss]] = own;
        let (has_up, has_down) = (way > 0.0, way < 0.0);
        if way == 0.0 && self.acceleration == 0.0 {
            return height;
        }
        let rise = if is_scaled {
            let goal = if has_up {
                up
            } else if has_down {
                -down
            } else {
                0.0
            };
            let now = self.speed;
            self.acceleration = if has_up {
                if now >= 0.0 {
                    if now >= goal { up_loss } else { up_gain }
                } else {
                    down_loss
                }
            } else if has_down {
                if now <= 0.0 {
                    if now <= goal { down_loss } else { down_gain }
                } else {
                    up_loss
                }
            } else if now >= 0.0 {
                up_loss
            } else {
                down_loss
            };
            self.speed = interpolated(now, goal, frame, self.acceleration);
            self.speed * frame
        } else {
            let now = self.acceleration;
            let pull = if has_up {
                if now >= 0.0 { up_gain } else { down_loss }
            } else if has_down {
                if now <= 0.0 { down_gain } else { up_loss }
            } else if now <= 0.0 {
                down_loss
            } else {
                up_loss
            };
            let goal = if has_up {
                1.0
            } else if has_down {
                -1.0
            } else {
                0.0
            };
            self.acceleration = interpolated(now, goal, frame, pull / 1000.0 * 2.0);
            let most = if self.acceleration > 0.0 { up } else { down };
            most * self.acceleration * frame
        };
        let next = height + rise;
        if next == height {
            self.acceleration = 0.0;
        }
        next
    }
}

/// A flight has the same digits as in the game, also in the step that it takes as it begins: each step of its speed and of its height has 32 bits. High above the middle of the map, a short step gets lost, and then the flight begins anew.
#[test]
fn flights_have_the_digits_of_the_game() {
    let mut dice = Dice(5);
    let mut lost = 0;
    for case in 0..300 {
        let mut draw = |from: f64, to: f64| f64::from(dice.within(Range::new(from, to)) as f32);
        let is_scaled = case % 2 == 0;
        let own = [(5.0, 800.0), (100.0, 9000.0), (100.0, 9000.0)]
            .map(|(from, to)| [draw(from, to), draw(from, to)]);
        let start = [0.0, 1000.0, 200_000.0][case % 3];
        let names = ["speed.min", "acceleration", "deceleration"];
        let mut settings = vec![
            ("is_scaled".to_owned(), f64::from(u8::from(is_scaled))),
            ("alternates".to_owned(), 1.0),
        ];
        for (name, values) in names.into_iter().zip(own) {
            settings.extend(
                ["up", "down"]
                    .iter()
                    .zip(values)
                    .map(|(way, value)| (format!("{way}.{name}"), value)),
            );
        }
        for way in ["up", "down"] {
            settings.extend(
                [("weight", 1.0), ("time.min", 0.05), ("time.max", 0.4)]
                    .map(|(part, value)| (format!("{way}.{part}"), value)),
            );
        }
        let settings: Vec<_> = settings
            .iter()
            .map(|(name, value)| (name.as_str(), *value))
            .collect();
        let mut wings = FLIGHT.wings(&settings);
        let (chance, rate) = (&mut Dice(case as u64), RATES[case % RATES.len()]);
        wings.keep_time(1.0 / rate);
        let (mut flight, mut height) = (Flight::default(), start as f32);
        let singles = own.map(|pair| pair.map(|value| value as f32));
        let mut fly = |way: f64, height: f32| {
            let next = flight.fly(way, height, (1.0 / rate) as f32, is_scaled, singles);
            (next, flight.speed != 0.0)
        };
        wings.begin(0.0, chance);
        wings.wait_at(f64::from(height), 1.0);
        wings.go_on(0, 0.0, chance);
        wings.settle(0.0, chance);
        let (first, _) = fly(wings.direction(), height);
        let begun = wings.take_off();
        assert_eq!(begun.is_some(), wings.direction() != 0.0, "{case}");
        let way = f64::from(first) - f64::from(height);
        assert_eq!(begun.unwrap_or_default(), way, "{case}");
        height = first;
        for frame in 1..300 {
            let now = f64::from(frame) / rate;
            let (next, has_speed) = fly(wings.direction(), height);
            lost += usize::from(next == height && has_speed);
            wings.begin_frame();
            let found = wings.fly(f64::from(height), 1.0, now, chance);
            height = next;
            assert_eq!(found, Some(f64::from(height)), "{case}, {frame}");
            if wings.end() < before(now) {
                wings.end_timer(now, chance);
                wings.settle(now, chance);
                wings.end_time();
            }
        }
    }
    assert!(lost > 0);
}

/// A bot that is still too close to a floor or a ceiling after a pause waits for three times a frame, before it looks again. In numbers of 32 bits, that is over with the fourth one at most rates (AB_M_BOT
/// 4443 and 4485, 0x1408416d0).
#[test]
fn flights_wait_as_many_frames_as_in_the_game() {
    for rate in RATES {
        let settings = [
            ("floor.range", 100.0),
            ("floor.sight", 100.0),
            ("floor.height", -10.0),
            ("up.weight", 1.0),
            ("up.time.min", 1.0),
            ("up.time.max", 1.0),
        ];
        let mut wings = FLIGHT.wings(&settings);
        wings.keep_time(1.0 / rate);
        let dice = &mut Dice(1);
        for rule in wings.looks(0.0) {
            wings.run(*rule, 0.0, dice);
        }
        wings.go_on(2, 0.0, dice);
        let frame = (1.0 / rate) as f32;
        let mut left = frame * 3.0;
        let expected = (1..).find(|_: &usize| {
            left -= frame;
            left <= 0.0
        });
        let found = (1..).find(|_: &usize| wings.count_down(1.0 / rate)[2]);
        assert_eq!(found, expected, "{rate}");
        assert!(rate != 240.0 || found == Some(4));
    }
}

/// Returns a flight that goes up with a speed that it draws anew with each direction and that it reaches at once, or down in one of 1000 cases. It does not look for anything.
fn drawing(others: &[(&str, f64)]) -> Wings {
    let own = [
        ("is_blind", 1.0),
        ("is_scaled", 1.0),
        ("up.weight", 0.999),
        ("up.time.min", 0.1),
        ("up.time.max", 0.1),
        ("up.speed.min", 100.0),
        ("up.speed.max", 600.0),
        ("up.speed.varies", 1.0),
        ("up.speed.by_turn", 1.0),
        ("up.acceleration", 1e6),
        ("down.weight", 0.001),
        ("down.speed.min", 100.0),
        ("down.acceleration", 1e6),
    ];
    let all: Vec<_> = own.into_iter().chain(others.iter().copied()).collect();
    FLIGHT.wings(&all)
}

/// Returns a value that the rules remember.
fn value(wings: &Wings, name: &str) -> f64 {
    let place = FLIGHT.program.place(name).expect("it is there");
    wings.memory.get(place)
}

/// The first step of a flight comes before its direction gives it another speed, so it still has the least one (AB_M_BOT 23691 before 23753).
#[test]
fn first_steps_come_before_a_new_speed() {
    let (mut wings, dice) = (drawing(&[]), &mut Dice(1));
    wings.begin(0.0, dice);
    wings.wait_at(0.0, 1.0);
    wings.go_on(0, 0.0, dice);
    let step = f64::from(100.0 * SIMULATION.play.beat as f32);
    assert_eq!(wings.take_off(), Some(step));
    assert!(value(&wings, "up.speed") > 101.0);
}

/// A way of an event can end with the first step of a flight already. If the bot is about to turn then, it only forgets that way, and the choice that would follow changes nothing but which direction it tries
/// first (AB_M_BOT 78554, 23972, 50524).
#[test]
fn first_steps_can_end_a_way_within_a_turn() {
    let (mut wings, dice) = (drawing(&[]), &mut Dice(1));
    wings.begin(0.0, dice);
    wings.send(0.1, 0.0, dice);
    wings.settle(0.0, dice);
    assert_eq!(value(&wings, "is_sent"), 1.0);
    wings.wait_at(0.0, 1.0);
    wings.go_on(0, 0.0, dice);
    let tries = ["is_sent", "first_is_down", "second_is_down"].map(|name| value(&wings, name));
    assert_eq!(tries, [0.0; 3]);
    assert_eq!(wings.direction(), 1.0);
    assert!(wings.take_off().is_some_and(|way| way >= 0.1));
}

/// Without such a turn, it chooses its next direction at once. That is so for a new life, in which a timer or a pause of the last one goes on: a new direction to the side delays the timer (`Add Movement Dodge
/// Cooldowns` 866 in `AB_M_BOT`), and the pause ends (23691).
#[test]
fn first_steps_can_end_a_way_with_a_new_direction() {
    let pausing = [
        ("pauses", 1.0),
        ("pause.min", 0.1),
        ("pause.max", 0.1),
        ("ignores_surfaces", 1.0),
    ];
    let dice = &mut Dice(1);
    for is_pause in [false, true] {
        let settings = if is_pause { &pausing[..] } else { &[] };
        let mut last = drawing(settings);
        last.begin(0.0, dice);
        last.go_on(0, 0.0, dice);
        last.settle(0.0, dice);
        if is_pause {
            let direction = FLIGHT.program.place("direction").expect("it is there");
            last.memory.set(direction, -1.0);
            last.end_timer(0.1, dice);
        }
        let mut wings = drawing(settings);
        wings.begin(0.0, dice);
        wings.keep(&last, true);
        wings.send(0.1, 0.0, dice);
        wings.settle(0.0, dice);
        wings.wait_at(0.0, 1.0);
        let tries = value(&wings, "first_is_down");
        if is_pause {
            wings.go_on(1, 0.0, dice);
        } else {
            wings.cool(1.0, 0.0, dice);
        }
        assert!(wings.take_off().is_some(), "{is_pause}");
        assert_eq!(value(&wings, "is_sent"), 0.0, "{is_pause}");
        assert_eq!(value(&wings, "first_is_down"), 1.0 - tries, "{is_pause}");
        assert_eq!(wings.direction(), 1.0, "{is_pause}");
    }
}

/// A flight takes the part of the speed that it has after all that a frame has led to. If the way ends in it on which an event has sent the bot, that is the speed of the direction that it draws then (AB_M_BOT
/// 23972 before 78569).
#[test]
fn flights_take_the_speed_of_their_next_direction() {
    let both = ["up", "down"].map(|name| {
        let parts = [
            ("weight", 1.0),
            ("time.min", 100.0),
            ("time.max", 100.0),
            ("speed.min", 100.0),
            ("speed.max", 600.0),
            ("speed.varies", 1.0),
            ("speed.by_turn", 1.0),
            ("acceleration", 1e6),
            ("deceleration", 1e6),
        ];
        parts.map(|(part, value)| (format!("{name}.{part}"), value))
    });
    let both = both.as_flattened().iter();
    let names = ["is_blind", "normalizes", "alternates", "is_forced"];
    let settings: Vec<_> = both
        .map(|(name, value)| (name.as_str(), *value))
        .chain(names.map(|name| (name, 1.0)))
        .collect();
    let place = |name| FLIGHT.program.place(name).expect("it is there");
    let [drain, up, down, share, sent] =
        ["drain", "up.speed", "down.speed", "acceleration", "is_sent"].map(place);
    let mut changes = 0;
    for seed in 1..=20 {
        let (mut wings, dice) = (FLIGHT.wings(&settings), &mut Dice(seed));
        wings.begin(0.0, dice);
        wings.go_on(0, 0.0, dice);
        wings.settle(0.0, dice);
        let way = -50.0 * wings.direction();
        let speed = if way > 0.0 { up } else { down };
        wings.send(way, 0.0, dice);
        wings.settle(0.0, dice);
        let mut height = 0.0;
        for frame in 1..=240 {
            let (now, last) = (
                f64::from(frame) * SIMULATION.play.beat,
                wings.memory.get(speed),
            );
            let was_sent = wings.memory.get(sent) != 0.0;
            wings.begin_frame();
            height = wings.fly(height, 1.0, now, dice).expect("it flies");
            wings.settle(now, dice);
            wings.end_move(now, dice);
            let next = wings.memory.get(speed);
            assert_eq!(
                wings.memory.get(drain),
                next * wings.memory.get(share).abs(),
                "{frame}"
            );
            if was_sent && wings.memory.get(sent) == 0.0 {
                changes += usize::from(next != last);
                break;
            }
        }
    }
    assert!(changes > 10, "{changes} of them have another speed");
}
