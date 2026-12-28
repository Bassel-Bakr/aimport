//! Tests for judges.

use super::*;
use crate::SIMULATION;
use crate::samples::{map, runner};
use contracts::scenario::map::{Area, SpawnGroup};
use contracts::scenario::profiles::{Push, Range};
use geometry::space::Point;
use physics::PHYSICS;

/// Returns a bot that moves to each side for some time.
fn bot(time: f64) -> Bot {
    let time = Range::new(time, time);
    let mut bot = runner();
    let pattern = &mut bot.patterns[0].value;
    pattern.forward = None;
    pattern.sideways = Some(Swing {
        there: time,
        back: time,
        ..Swing::default()
    });
    bot
}

/// Returns the judge for a bot.
fn judge(bot: &Bot) -> Judge {
    let map = map(&[]);
    let room = Room {
        map: &map,
        obstacles: &Obstacles::of(&map),
        pushers: Pushers::default(),
    };
    let mut judges = Judge::all("Bot", bot, &[&bot.patterns[0].value], &room);
    judges.remove(0)
}

/// Angles become turns, a width and a speed. Something that leaps or trembles does not turn around.
#[test]
fn angles_become_a_habit() {
    let there = (0..=30).map(f64::from);
    let back = (0..30).rev().map(f64::from);
    let angles: Vec<_> = there.chain(back).collect();
    let Habit([turns, width, speed]) = Habit::new(&[angles]).expect("it moves");
    let time = 60.0 * pause();
    assert!((turns - 1.0 / time).abs() < 1e-9, "{turns}");
    assert!((8.0..9.5).contains(&width), "{width}");
    assert!((speed - 1.0 / pause()).abs() < 1e-9, "{speed}");
    assert_eq!(steps(&[179.0, -179.0, 90.0]), [2.0]);
    assert_eq!(
        super::turns(&[1.0, -SIMULATION.judge.still * pause() / 2.0, 1.0]),
        0
    );
    assert_eq!(Habit::new(&[vec![1.0]]), None);
}

/// A bot without changes looks like itself. With longer times, it does not.
#[test]
fn changes_are_seen() {
    let (own, slow) = (bot(1.0), bot(2.0));
    let judge = judge(&own);
    let habit = judge.own().expect("it moves");
    let rules = || Turning::pair(None, 1000.0);
    let same = judge.changed(|_| (), rules, None).expect("it moves");
    let other = judge
        .changed(|bot| *bot = slow, rules, None)
        .expect("it moves");
    assert_eq!(same.gap(&habit), 0.0);
    assert!(other.gap(&habit) > 0.5, "{habit:?} {other:?}");
    assert_eq!(other.gap(&habit), habit.gap(&other));
}

/// A bot that keeps another distance looks faster if it is closer.
#[test]
fn distances_are_judged() {
    let mut own = bot(1.0);
    let pattern = &mut own.patterns[0].value;
    pattern.forward = pattern.sideways;
    pattern.distance = Some(Range::new(2500.0, 3000.0));
    let judge = judge(&own);
    let rules = || Turning::pair(None, 1000.0);
    let speed = |ends: Range| {
        let sweep = Sweep {
            ends,
            chance: 0.0,
            pause: Range::default(),
            rests: None,
            delay: 0.0,
        };
        let habit = judge.changed(|_| (), rules, Some(sweep));
        habit.expect("it moves").0[2]
    };
    let [far, near] = [2500.0, 1000.0].map(|min| speed(Range::new(min, min + 100.0)));
    assert!(near > 1.5 * far, "{near} {far}");
}

/// The distances of long runs are those of the bot, and other ends change them. Runs that end early are not seen.
#[test]
fn distances_of_long_runs_are_seen() {
    let mut own = bot(1.0);
    let pattern = &mut own.patterns[0].value;
    pattern.forward = pattern.sideways;
    pattern.distance = Some(Range::new(2500.0, 3500.0));
    let judge = judge(&own);
    let found = judge.distances().expect("it lives");
    assert_eq!(
        found.len(),
        SIMULATION.judge.long_runs.clone().count() * PHYSICS.clock.frames / PHYSICS.clock.sample
    );
    assert!((2990.0..3010.0).contains(&found[0]), "{}", found[0]);
    let sweep = Sweep {
        ends: Range::new(1000.0, 1100.0),
        chance: 0.0,
        pause: Range::default(),
        rests: None,
        delay: 0.0,
    };
    let near = judge.changed_distances(|_| (), Some(sweep));
    let near = near.expect("it lives");
    let last = [&found, &near].map(|places| places[places.len() - 1]);
    assert!(last[0] > 2300.0 && last[1] < 1500.0, "{last:?}");
}

/// Others that push a bot back make it faster than it gets by itself, and are part of what a result depends on.
#[test]
fn helpers_push_the_judged_bot() {
    let own = bot(1.0);
    let mut map = map(&[]);
    let place = map.spawn_groups[0].areas[0].position;
    let kinds = [-1.0, 1.0].map(|side| {
        let name = format!("Helper {side}");
        map.spawn_groups.push(SpawnGroup {
            path: None,
            bots: vec![name.clone()],
            areas: vec![Area {
                position: place + Point::new(0.0, side * 1200.0, 0.0),
                ..Area::default()
            }],
        });
        let mut helper = runner();
        helper.character.movement.speed = 0.0;
        helper.pushes = vec![Push {
            up: 0.0,
            aside: Range::new(200_000.0, 200_000.0),
            reach: 700.0,
            ball: 340.0,
        }];
        BotKind {
            name,
            weight: 1.0,
            places: Vec::new(),
            profile: Some(Sourced::unsourced(helper)),
        }
    });
    let obstacles = Obstacles::of(&map);
    let look = |pushers: Pushers| {
        let room = Room {
            map: &map,
            obstacles: &obstacles,
            pushers,
        };
        let judge = Judge::all("Bot", &own, &[&own.patterns[0].value], &room).remove(0);
        (judge.own().expect("it moves"), format!("{judge:?}"))
    };
    let (free, name) = look(Pushers::default());
    let (pushed, other) = look(Pushers::of("Bot", &kinds, &map, &obstacles));
    assert!(pushed.0[2] > 1.2 * free.0[2], "{free:?} {pushed:?}");
    assert_ne!(name, other);
}

/// Results for other maps are not mixed up.
#[test]
fn judges_differ_between_maps() {
    let bot = bot(1.0);
    let one = judge(&bot);
    let mut other = map(&[]);
    other.solids[0].size.x += 1.0;
    let room = Room {
        map: &other,
        obstacles: &Obstacles::of(&other),
        pushers: Pushers::default(),
    };
    let others = Judge::all("Bot", &bot, &[&bot.patterns[0].value], &room);
    assert_ne!(format!("{one:?}"), format!("{:?}", others[0]));
    assert_eq!(format!("{one:?}"), format!("{:?}", judge(&bot)));
}
