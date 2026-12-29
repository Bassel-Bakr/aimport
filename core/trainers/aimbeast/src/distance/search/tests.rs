//! Tests for distances.

use super::*;
use crate::AIMBEAST;
use crate::distance::write::pauses;
use contracts::scenario::profiles::{Half, Held, Jumps, Movement, Pattern, Rests};
use physics::distances::{Falling, Rule, Way};
use physics::heights::dice::Dice;
use physics::obstacles::Obstacles;
use physics::pushing::Pushers;
use physics::walking::Own;
use physics::walls::Room;
use serde::Deserialize;
use simulation::samples::{map, runner};
use std::sync::atomic::{AtomicUsize, Ordering};
use support::recorded::{Finding, Table, cases};

/// Seconds between two looks at the distance in the recorded table.
const STEP: f64 = 0.01;

/// Seconds until a bot of the recordings turns around at an end of its distance.
const DELAY: f64 = 0.05;

/// How much later a change can be in the table, because nothing looks at the distance at once.
const LATE: f64 = 0.065;

/// Seconds of a frame in the table about late turns.
const FRAME: f64 = 1.0 / 480.0;

/// How far a turn may be from the one in that table, which has up to 15 others before it that each come in the next frame.
const SOON: f64 = 0.03;

/// The recorded rests of bots.
#[derive(Debug, Deserialize)]
struct Resting {
    /// How many steps a second has.
    steps: u32,
    /// For how many seconds each bot is played.
    seconds: u32,
    /// The bots.
    cases: Vec<Resters>,
}

/// A bot that rests in its distance.
#[derive(Debug, Deserialize)]
struct Resters {
    /// The ends of its distance.
    ends: [f64; 2],
    /// The weight of ahead and of back.
    weight: f64,
    /// How long each of its ways and rests takes.
    time: f64,
    /// Its distances at some times.
    distances: Vec<(f64, f64)>,
    /// What it does from which time on.
    expected: Vec<(f64, String)>,
}

impl Resters {
    /// Returns what it does from which time on by our rule. With a weight, it goes ahead first.
    fn ways(&self, steps: u32, seconds: u32) -> Vec<(f64, &'static str)> {
        let turns = self.weight > 0.0;
        let sweep = Sweep {
            ends: Range::new(self.ends[0], self.ends[1]),
            chance: 0.0,
            pause: always(0.0),
            rests: Some(Rests {
                again: [0.0; 2],
                turns,
            }),
            delay: DELAY,
        };
        let swing = Swing {
            there: always(self.time),
            back: always(self.time),
            ..Swing::default()
        };
        let mut bot = Crossing::new(sweep, swing, Dice(1));
        if turns {
            bot.go(0.0, Way::Ahead);
        }
        let mut found = Vec::new();
        for step in 0..=steps * seconds {
            let now = f64::from(step) / f64::from(steps);
            let name = match bot.way(0, now, distance_at(now, &self.distances)) {
                Way::Ahead => "ahead",
                Way::Level => "none",
                Way::Back => "back",
            };
            if found.last().is_none_or(|(_, last)| *last != name) {
                found.push((now, name));
            }
        }
        found
    }
}

/// Returns a time or a distance that is always the same.
fn always(value: f64) -> Range {
    Range::new(value, value)
}

/// Returns the half of a movement ahead and back for the name of a direction.
fn half(name: &str) -> Option<Half> {
    match name {
        "Forward" => Some(Half::There),
        "Back" => Some(Half::Back),
        _ => None,
    }
}

/// Returns the numbers and what belongs to them in a cell such as `0:750 6:760`.
fn pairs(cell: &str) -> Vec<(f64, &str)> {
    let pairs = cell.split(' ').filter_map(|pair| pair.split_once(':'));
    let pairs = pairs.map(|(time, rest)| (time.parse().expect("it is a time"), rest));
    pairs.collect()
}

/// Returns the distance at a time, if it changes evenly between some others.
fn distance_at(now: f64, path: &[(f64, f64)]) -> f64 {
    let part = path.windows(2).find(|pair| now <= pair[1].0);
    let [(start, from), (end, to)] = part.map_or([path[0]; 2], |pair| [pair[0], pair[1]]);
    from + (to - from) * (now - start) / (end - start).max(STEP)
}

/// A bot that repeats a recording follows it until it was outside of its distance once, and moves from one end to the other
/// from then on.
#[test]
fn recorded_bots_cross_their_distance_like_in_the_game() {
    Table::read("aimbeast/taped_distances").check(&[], 0, |row| {
        let path = pairs(row.text("distances"));
        let path = path.iter().map(|(time, text)| (*time, text.parse()));
        let path: Vec<_> = path
            .map(|(time, distance)| (time, distance.expect("it is a distance")))
            .collect();
        let ends = ["DistanceFromPlayerMin", "DistanceFromPlayerMax"].map(|key| row.number(key));
        let sweep = Sweep {
            ends: Range::new(ends[0], ends[1]),
            chance: 0.0,
            pause: always(0.0),
            rests: None,
            delay: DELAY,
        };
        let mut tape = pairs(row.text("directions of the recording"))
            .into_iter()
            .peekable();
        let mut own = Own::new(None, None, &mut Dice(1));
        let mut bot = Crossing::new(sweep, Swing::default(), Dice(1));
        let mut found: Vec<(f64, Option<Half>)> = Vec::new();
        for step in 0..300 {
            let now = f64::from(step) * 2.0 * STEP;
            if let Some((_, name)) = tape.next_if(|(time, _)| *time <= now + STEP) {
                own.hold(half(name), now);
            }
            bot.lead(now, distance_at(now, &path), &mut own);
            let way = own.half(now);
            if found.last().is_none_or(|(_, last)| *last != way) {
                found.push((now, way));
            }
        }
        let wanted = pairs(row.text("changes of its way"));
        let mut both = found.iter().zip(&wanted);
        let is_close = |(one, other): (&(f64, Option<Half>), &(f64, &str))| {
            one.1 == half(other.1) && (one.0 - other.0).abs() < LATE
        };
        if found.len() == wanted.len() && both.all(is_close) {
            Finding::Same
        } else {
            Finding::Different(format!("{found:?}"))
        }
    });
}

/// A bot takes the same ways at the same times, also while its distance changes.
#[test]
fn bots_cross_their_distance_like_in_the_game() {
    Table::read("aimbeast/kept_distances").check(&[], 0, |row| {
        let path = pairs(row.text("distances"));
        let path = path
            .iter()
            .map(|(time, distance)| (*time, distance.parse().expect("it is a distance")));
        let path: Vec<_> = path.collect();
        let is_paused = row.text("time of each pause") != "-";
        let sweep = Sweep {
            ends: Range::new(
                row.number("DistanceFromPlayerMin"),
                row.number("DistanceFromPlayerMax"),
            ),
            chance: f64::from(u8::from(is_paused)),
            pause: always(if is_paused {
                row.number("time of each pause")
            } else {
                0.0
            }),
            rests: None,
            delay: DELAY,
        };
        let swing = Swing {
            there: always(0.6),
            back: always(0.8),
            pause: always(0.0),
            ..Swing::default()
        };
        let mut recorded = pairs(row.text("changes of its way"));
        let mut bot = Crossing::new(sweep, swing, Dice(1));
        (bot.way, bot.until) = (
            Way::Back,
            if recorded.get(1).is_some_and(|it| it.0 < 0.02) {
                0.0
            } else {
                0.8
            },
        );
        let mut found = vec![(0.0, "Back")];
        for step in 1..600 {
            let now = f64::from(step) * STEP;
            let name = match bot.way(0, now, distance_at(now, &path)) {
                Way::Ahead => "Forward",
                Way::Level => "None",
                Way::Back => "Back",
            };
            if found.last().is_some_and(|(_, last)| *last != name) {
                found.push((now, name));
            }
        }
        let is_same = found.len() == recorded.len();
        let pairs = found.iter().zip(recorded.drain(..));
        let mut pairs =
            pairs.map(|(one, other)| one.1 == other.1 && (one.0 - other.0).abs() < LATE);
        if is_same && pairs.all(|is_same| is_same) {
            Finding::Same
        } else {
            Finding::Different(format!("{found:?}"))
        }
    });
}

/// A bot turns around as late as in the game after it left its distance. It is compared from the first way on that begins after
/// another one.
#[test]
fn bots_turn_around_as_late_as_in_the_game() {
    Table::read("aimbeast/late_turns").check(&[], 0, |row| {
        let path = pairs(row.text("distances")).into_iter();
        let path = path.map(|(time, distance)| (time, distance.parse().expect("it is a distance")));
        let path: Vec<_> = path.collect();
        let pause = row.number("time of each pause");
        let sweep = Sweep {
            ends: Range::new(
                row.number("DistanceFromPlayerMin"),
                row.number("DistanceFromPlayerMax"),
            ),
            chance: f64::from(u8::from(pause > 0.0)),
            pause: always(pause),
            rests: None,
            delay: DELAY,
        };
        let swing = Swing {
            there: always(0.6),
            back: always(0.8),
            ..Swing::default()
        };
        let mut wanted = pairs(row.text("changes of its way"));
        let first = wanted.iter().skip(2).position(|(_, name)| *name != "None");
        wanted.drain(..first.expect("it moves") + 2);
        let (start, name) = wanted[0];
        let mut bot = Crossing::new(sweep, swing, Dice(1));
        let way = if name == "Back" {
            Way::Back
        } else {
            Way::Ahead
        };
        bot.go(start, way);
        let mut found = vec![(start, way)];
        for frame in 1..=((9.0 - start) / FRAME) as u32 {
            let now = start + f64::from(frame) * FRAME;
            let way = bot.way(0, now, distance_at(now, &path));
            if found.last().is_some_and(|(_, last)| *last != way) {
                found.push((now, way));
            }
        }
        let is_same = |((time, way), (other, name)): (&(f64, Way), &(f64, &str))| {
            let name_of = match way {
                Way::Ahead => "Forward",
                Way::Level => "None",
                Way::Back => "Back",
            };
            name_of == *name && (time - other).abs() < SOON
        };
        if found.len() == wanted.len() && found.iter().zip(&wanted).all(is_same) {
            Finding::Same
        } else {
            Finding::Different(format!("{found:?} instead of {wanted:?}"))
        }
    });
}

/// A bot that does not have to move rests and goes on at the same times as in the game.
#[test]
fn bots_rest_in_their_distance_like_in_the_game() {
    let Resting {
        steps,
        seconds,
        cases,
    } = cases("aimbeast/rests");
    let late = 1.1 / f64::from(steps);
    for (index, bot) in cases.iter().enumerate() {
        let found = bot.ways(steps, seconds);
        let mut pairs = found.iter().zip(&bot.expected);
        let wrong = pairs.find(|(one, other)| one.1 != other.1 || (one.0 - other.0).abs() > late);
        assert_eq!(wrong, None, "bot {index}");
        assert_eq!(found.len(), bot.expected.len(), "bot {index}");
    }
}

/// Returns a bot that moves ahead and back for some time, from farther away than its distance.
fn target(time: f64, effort: Effort) -> Target {
    let time = Range::new(0.5 * time, 1.5 * time);
    let swing = Swing {
        there: time,
        back: time,
        pause: always(0.0),
        ..Swing::default()
    };
    let body = Body {
        acceleration: 8000.0,
        friction: 8.0,
        braking: 16.0,
        deceleration: 2048.0,
        speeds: [900.0; 3],
        parts: [1.0; 2],
        falling: Falling {
            acceleration: 8000.0,
            slow: 8000.0,
            braking: 0.0,
        },
    };
    Target {
        keeper: Keeper {
            body,
            distance: Range::new(1000.0, 1900.0),
            swing,
            sideways: Some(swing),
        },
        judge: None,
        trial: None,
        start: Some(always(2100.0)),
        speed: 900.0,
        formula: Sweep {
            ends: Range::new(1000.0, 1900.0),
            chance: 0.0,
            pause: always(0.0),
            rests: None,
            delay: DELAY,
        },
        plan: Plan::new(effort).expect("the effort allows a search"),
    }
}

/// Returns how far a bot is from that in the source with the settings that a search finds, and with
/// those of the formula, in runs that the search has not seen.
fn gaps(target: &Target) -> [f64; 2] {
    let found = target.tune().expect("the formula is not the best");
    let runs = AIMBEAST.distance_search.last + AIMBEAST.distance_search.last_runs
        ..AIMBEAST.distance_search.last + 2 * AIMBEAST.distance_search.last_runs;
    let course = Course::new(&target.keeper, target.start, runs);
    let course = course.expect("the bot turns around");
    [found, target.formula].map(|settings| target.gap(&course, &settings))
}

/// Bots that often turn around before they reach an end of their distance, or rest there, move much
/// more like in the source with the settings that are found.
#[test]
fn searches_find_better_distances() {
    for time in [0.4, 3.0] {
        let [found, formula] = gaps(&target(time, Effort::Usual));
        assert!(found < 0.6 * formula, "{time}: {found} {formula}");
    }
}

/// A search plays all of its generations, also after one that is no better than those before it.
#[test]
fn searches_play_all_generations() {
    for effort in [Effort::Usual, Effort::Thorough] {
        let Plan { size, .. } = Plan::new(effort).expect("the effort allows a search");
        let tries = AtomicUsize::new(0);
        let limits = &AIMBEAST.distance_search.limits;
        search(TYPICAL.as_slice(), limits, size, |_: &Genes<GENES>, _| {
            tries.fetch_add(1, Ordering::Relaxed);
            [1.0; 2]
        });
        assert_eq!(tries.into_inner(), size.people * (1 + size.generations));
    }
}

/// The result of a search is always the same, and a longer one is at least about as good.
#[test]
#[ignore = "takes long without optimizations"]
fn longer_searches_are_as_good() {
    for time in [0.4, 1.0, 3.0] {
        let targets = [Effort::Usual, Effort::Thorough].map(|effort| target(time, effort));
        for target in &targets {
            assert_eq!(target.tune(), target.tune());
        }
        let [[usual, _], [thorough, _]] = targets.each_ref().map(gaps);
        assert!(thorough < 1.1 * usual, "{time}: {thorough} {usual}");
    }
}

/// A bot that always jumps and can hardly steer in the air gets other settings if the full simulation of its room is
/// known, with which it is clearly more like in the source there.
#[test]
fn jumping_bots_are_judged_in_their_room() {
    let mut bot = runner();
    bot.character.movement = Movement {
        speed: 900.0,
        acceleration: 12_000.0,
        friction: 0.0,
        air_control: 0.05,
        gravity: 1960.0,
        jump_speed: Range::new(2000.0, 2000.0),
        can_jump: true,
        keeps_jumping: true,
        ..bot.character.movement
    };
    let swing = |min, max| {
        let time = Range::new(min, max);
        Some(Swing {
            there: time,
            back: time,
            pause: always(0.0),
            ..Swing::default()
        })
    };
    let pattern = Pattern {
        sideways: swing(1.5, 8.0),
        forward: swing(1.0, 2.0),
        distance: Some(Range::new(2000.0, 2200.0)),
        jumps: Some(Jumps {
            interval: always(0.05),
            held: Held::ByChance(1.0),
        }),
        ..Pattern::default()
    };
    let map = map(&[]);
    let room = Room {
        map: &map,
        obstacles: &Obstacles::of(&map),
        pushers: Pushers::default(),
    };
    let mut target = Target {
        keeper: Keeper::new(&pattern, &bot.character.movement).expect("it keeps a distance"),
        judge: None,
        trial: None,
        start: Some(always(3000.0)),
        formula: Sweep {
            ends: Range::new(2000.0, 2200.0),
            chance: 0.0,
            pause: always(0.0),
            rests: None,
            delay: DELAY,
        },
        ..target(1.0, Effort::Usual)
    };
    let alone = target.tune().unwrap_or(target.formula);
    let judge = Judge::all("Bot", &bot, &[&pattern], &room).pop();
    let judge = judge.expect("there is a pattern");
    let own = judge.distances().expect("the bot lives").concat();
    target.judge = Some(judge);
    let judged = target.tune().unwrap_or(target.formula);
    let yardstick = Yardstick::new(target.keeper.distance, &own).expect("it moves");
    let [alone, judged] = [alone, judged].map(|sweep| {
        let found = target.play(sweep, SIMULATION.judge.long_runs.clone());
        yardstick.gap(&found.expect("the bot lives").concat())
    });
    assert!(
        judged < AIMBEAST.distance_search.clearly * alone,
        "{judged} {alone}"
    );
}

/// A bot without pauses gets no records for them.
#[test]
fn pauses_are_only_written_if_there_are_some() {
    let mut settings = target(1.0, Effort::Usual).formula;
    assert!(pauses(&settings).is_empty());
    settings.pause = Range::new(0.0, 0.5);
    assert!(pauses(&settings).is_empty());
    settings.chance = 0.25;
    let names = pauses(&settings).into_iter().map(|(name, _)| name);
    let expected = [
        "FB Swap Pause Chance",
        "FB Swap Pause Time",
        "FB Swap Pause Time Max",
    ];
    assert_eq!(names.collect::<Vec<_>>(), expected);
}
