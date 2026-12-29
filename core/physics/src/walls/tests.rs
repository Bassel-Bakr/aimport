//! Tests for walls.

use super::*;
use crate::PHYSICS;
use crate::heights::dice::Dice;
use crate::walking::{Body, distance, way_to};
use contracts::scenario::profiles::{Half, Held};

/// Returns a time that is always the same.
fn always(time: f64) -> Range {
    Range::new(time, time)
}

/// Returns a bot in the middle between two walls on its sides that are 2000 cm apart. It moves for
/// some time to each side.
fn walker(time: f64, walls: WallTurn) -> Walker {
    Walker {
        movement: Movement {
            speed: 1000.0,
            acceleration: 100_000.0,
            friction: 8.0,
            gravity: 980.0,
            ..Movement::default()
        },
        radius: 50.0,
        sideways: Swing {
            there: always(time),
            back: always(time),
            pause: always(0.0),
            ..Swing::default()
        },
        forward: None,
        first_forward: None,
        upward: None,
        jumps: None,
        distance: Range::new(0.0, f64::INFINITY),
        walls: Some(walls),
        room: vec![Layer {
            top: PHYSICS.walls.open,
            outlines: vec![vec![([1.0, 0.0], -1000.0)], vec![([-1.0, 0.0], -1000.0)]],
        }],
        player: [0.0, -100_000.0],
        above: 0.0,
        view: None,
        starts: vec![[0.0; 2]],
        height: 0.0,
        heights: [0.0, 1000.0],
        pushers: Pushers::default(),
    }
}

/// Returns when a bot turns around that is slow or touches a wall.
fn at(speed: Option<f64>) -> WallTurn {
    WallTurn {
        delay: always(0.1),
        speed,
        gap: 0.0,
        ahead: false,
    }
}

/// Returns how long a bot really moves to each side on average.
fn real_time(walker: &Walker) -> f64 {
    let course = Course::new(walker, 0..4).expect("the bot moves");
    let times = course.times();
    times.there.mean().midpoint(times.back.mean())
}

/// Bots with long times cross the room, which takes 1.9 s, and turn around 0.1 s after the wall has
/// stopped them. Before that, a slow one has to look.
#[test]
fn bots_turn_around_at_walls() {
    for speed in [None, Some(0.5)] {
        let time = real_time(&walker(50.0, at(speed)));
        assert!((1.98..2.06).contains(&time), "{speed:?}: {time}");
    }
}

/// Returns the ways of a bot to its sides and its stops one after another, and how long each lasts. A stop has the way 0.
fn ways(bot: &Walker, time: f64) -> Vec<(f64, f64)> {
    let start = Start {
        half: Half::There,
        returns: true,
    };
    let run = Run::new(bot, &bot.movement, &bot.sideways, 0, Turning::both(bot));
    let places: Vec<_> = run
        .begin(start)
        .take((time / PHYSICS.clock.frame) as usize)
        .collect();
    let mut parts: Vec<(f64, f64)> = Vec::new();
    for step in places.windows(2).map(|it| it[1] - it[0]) {
        let way = if step.abs() < 5.0 { 0.0 } else { step.signum() };
        match parts.last_mut() {
            Some(last) if last.0 == way => last.1 += PHYSICS.clock.frame,
            _ => parts.push((way, PHYSICS.clock.frame)),
        }
    }
    parts
}

/// Returns how long the stops and the ways of a bot last that pauses for some time in the open, and how many ways
/// lead to the same side as the one before.
fn stops(pause: Range, delay: f64) -> ([Vec<f64>; 2], usize) {
    let mut bot = walker(
        0.5,
        WallTurn {
            delay: always(delay),
            ..at(Some(0.5))
        },
    );
    bot.movement.friction = 100.0;
    bot.movement.braking_friction = 2.0;
    bot.sideways.pause = pause;
    bot.room = vec![Layer {
        top: PHYSICS.walls.open,
        outlines: Vec::new(),
    }];
    let parts = ways(&bot, 600.0);
    let parts = &parts[2..parts.len() - 1];
    let of = |rests: bool| {
        let parts = parts.iter().filter(|it| (it.0 == 0.0) == rests);
        parts.map(|it| it.1).collect::<Vec<_>>()
    };
    let ways: Vec<_> = parts
        .iter()
        .map(|it| it.0)
        .filter(|it| *it != 0.0)
        .collect();
    let same = ways.windows(2).filter(|it| it[0] == it[1]).count();
    ([of(true), of(false)], same)
}

/// Being slow in a pause lets it begin anew once if it is short, and again and again if it is longer than the time in
/// which nothing looks. The bot still goes to both sides in turns, for its whole times.
#[test]
fn pauses_begin_anew() {
    let mean = |times: &[f64]| times.iter().sum::<f64>() / times.len() as f64;
    let is_near = |found: f64, wanted: f64| (found - wanted).abs() < 0.05;
    for (pause, delay, stop) in [
        (Range::new(0.25, 0.3), 0.0, 0.29),
        (Range::new(0.25, 0.3), 0.16, 0.45),
        (Range::new(0.25, 0.3), 0.4, 0.28),
    ] {
        let ([rests, ways], same) = stops(pause, delay);
        assert!(is_near(mean(&rests), stop), "{delay}: {}", mean(&rests));
        assert!(is_near(mean(&ways), 0.5), "{delay}: {}", mean(&ways));
        assert_eq!(same, 0);
    }
    let ([rests, ways], same) = stops(Range::new(0.35, 0.4), 0.0);
    let longest = rests.iter().copied().fold(0.0, f64::max);
    assert!((1.2..2.6).contains(&mean(&rests)), "{}", mean(&rests));
    assert!(
        longest > 4.0 && is_near(mean(&ways), 0.5) && same == 0,
        "{longest}"
    );
}

/// A bot that has just touched a wall when it turns around by its own time does not turn back to the wall for that.
#[test]
fn own_turns_answer_touches() {
    let parts = ways(&walker(1.95, at(None)), 60.0);
    let ways: Vec<_> = parts.iter().filter(|it| it.0 != 0.0).collect();
    let whole = ways[1..ways.len() - 1].iter().map(|it| it.1);
    let shortest = whole.fold(f64::INFINITY, f64::min);
    assert!(
        ways.len() > 25 && shortest > 1.8,
        "{} {shortest}",
        ways.len()
    );
}

/// A bot that is slow for long at its start turns around there. It is on the other side then, unless its
/// own time brings it back at once. One that is fast at once is not slow when the game first looks.
#[test]
fn slow_bots_begin_on_the_other_side() {
    for (acceleration, back, is_opposite) in [
        (4000.0, 50.0, true),
        (4000.0, 0.01, false),
        (100_000.0, 50.0, false),
    ] {
        for half in [Half::There, Half::Back] {
            let start = Start {
                half,
                returns: true,
            };
            let mut bot = walker(50.0, at(Some(0.5)));
            bot.movement.acceleration = acceleration;
            match half {
                Half::There => bot.sideways.back = always(back),
                Half::Back => bot.sideways.there = always(back),
            }
            assert_eq!(
                bot.begins_opposite(start),
                is_opposite,
                "{acceleration} {back}"
            );
            bot.walls = Some(at(None));
            assert!(!bot.begins_opposite(start));
        }
    }
}

/// A falling bot is slow at its start too, although it falls fast soon.
#[test]
fn falling_bots_are_slow_at_their_start() {
    let mut bot = walker(50.0, at(Some(0.2)));
    bot.height = 5000.0;
    bot.heights[0] = -5000.0;
    bot.movement.gravity = 2940.0;
    bot.movement.air_control = 1.0;
    bot.movement.acceleration = 6000.0;
    let start = Start {
        half: Half::Back,
        returns: true,
    };
    assert!(bot.begins_opposite(start));
}

/// A bot that always begins ahead does that in each run, and one without such a rule only in some.
#[test]
fn bots_begin_ahead() {
    let mut bot = walker(50.0, at(None));
    bot.forward = Some(bot.sideways);
    let begin_ahead = |bot: &Walker| {
        let rules = || Turning::both(bot);
        let runs = (0..8).map(|run| Run::new(bot, &bot.movement, &bot.sideways, run, rules()));
        runs.filter(|run| !run.ahead.is_back).count()
    };
    assert!((1..8).contains(&begin_ahead(&bot)));
    bot.first_forward = Some(Start {
        half: Half::There,
        returns: true,
    });
    assert_eq!(begin_ahead(&bot), 8);
}

/// A bot that counts as slow below its whole speed often turns around in the open.
#[test]
fn bots_at_their_whole_speed_turn_around() {
    let time = real_time(&walker(50.0, at(Some(1.0))));
    assert!((0.4..0.6).contains(&time), "{time}");
}

/// A bot that is slower to its sides than ahead is only slow there below a share of that lower speed.
#[test]
fn slow_ways_have_their_own_speed() {
    let mut bot = walker(50.0, at(Some(0.8)));
    let real = real_time(&bot);
    bot.movement.directions.sideways = 0.5;
    assert!(real_time(&bot) > 1.5 * real, "{real}");
}

/// Returns what a bot that is slow below a share of its speed, or that touches walls, is about to do after a time in
/// which it is dead, if it did nothing before.
fn dead(speed: Option<f64>, looked: f64, time: f64) -> Timers {
    let [rule, _] = Turning::pair(Some(at(speed)), 1000.0);
    let mut timers = rule.timers().expect("it goes on");
    timers.look = looked;
    rule.idle(&mut timers, [0.0, time], &mut Dice(1));
    timers
}

/// A dead bot stands still, so it turns around 0.1 s after a look and then does not look for 0.35 s, again and again. One
/// that only turns around when it touches a wall does nothing.
#[test]
fn dead_bots_go_on_looking() {
    let is_near = |found: f64, wanted: f64| (found - wanted).abs() < 1e-6;
    let timers = dead(Some(0.5), 0.01, 0.05);
    assert!(is_near(timers.slowed, 0.11), "{timers:?}");
    let timers = dead(Some(0.5), 0.01, 0.2);
    assert!(is_near(timers.ready, 0.46) && is_near(timers.look, 0.47));
    let timers = dead(Some(0.5), 0.01, 0.5);
    assert!(is_near(timers.slowed, 0.57), "{timers:?}");
    let timers = dead(None, 0.01, 0.5);
    assert!(is_near(timers.look, 0.01) && timers.slowed == f64::INFINITY);
}

/// A bot that appears looks at the next beat, although the time in which it does not look goes on. When that is over, it
/// forgets that it was slow.
#[test]
fn time_without_looks_goes_on_after_a_death() {
    let [mut rule, _] = Turning::pair(Some(at(Some(0.5))), 1000.0);
    rule.recall(dead(Some(0.5), 0.01, 0.2).since(0.2));
    let body = Body::new([0.0; 2]);
    let mut dice = Dice(1);
    let mut turns = (0..60).filter_map(|frame| {
        let now = f64::from(frame) * PHYSICS.clock.frame;
        let view = View::<Outline> {
            now,
            rests: 0.0,
            side: Side::Left,
            speed: if now < 0.2 { 1000.0 } else { 0.0 },
            pace: 1.0,
            body: &body,
            right: [1.0, 0.0],
            radius: 50.0,
            near: &[],
        };
        rule.turn(&view, &mut dice).map(|_| now)
    });
    let first = turns.next().expect("it turns around");
    assert!((0.37..0.42).contains(&first), "{first}");
}

/// `FUN_1410390f0` compares with the highest speed now, to which `FUN_141072160` adds the part for crouching. So a bot of Close
/// Fast Colosseum Robots, which has 1400 cm/s and crouches with 300, is not slow while it crouches, but is when it stands.
#[test]
fn crouching_bots_are_not_slow() {
    let turns = |pace| {
        let [mut rule, _] = Turning::pair(Some(at(Some(0.5))), 1400.0);
        let body = Body::new([0.0; 2]);
        let mut dice = Dice(1);
        (0..60).any(|frame| {
            let view = View::<Outline> {
                now: f64::from(frame) * PHYSICS.clock.frame,
                rests: 0.0,
                side: Side::Left,
                speed: 300.0,
                pace,
                body: &body,
                right: [1.0, 0.0],
                radius: 50.0,
                near: &[],
            };
            rule.turn(&view, &mut dice).is_some()
        })
    };
    assert!(!turns(300.0 / 1400.0));
    assert!(turns(1.0));
}

/// A bot that falls into a niche has the walls of the niche only at the end.
#[test]
fn falling_bots_meet_the_walls_at_their_height() {
    let mut bot = walker(50.0, at(None));
    let wide = bot.room[0].outlines.clone();
    let side = |x: f64| vec![([x, 0.0], -100.0)];
    let niche = [wide.clone(), vec![side(1.0), side(-1.0)]].concat();
    bot.room = layers([-5000.0, 0.0], |height| {
        if height < -4000.0 {
            niche.clone()
        } else {
            wide.clone()
        }
    });
    assert_eq!(bot.room.len(), 2);
    assert_eq!(
        [-5000.0, -4001.0, -3999.0, 0.0, 9.0].map(|height| bot.layer(height)),
        [0, 0, 1, 1, 1]
    );
    bot.heights = [-5000.0, 0.0];
    bot.movement.air_control = 1.0;
    let falls_into_niche = real_time(&bot);
    bot.movement.gravity = 0.0;
    assert!(falls_into_niche < 1.0);
    assert!(real_time(&bot) > 1.9);
}

/// Bots only reach what is above them if they jump or fly, or if others push them.
#[test]
fn bots_reach_some_heights() {
    let mut movement = Movement {
        gravity: 980.0,
        jump_speed: Range::new(980.0, 980.0),
        ..Movement::default()
    };
    let jumps = Some(Jumps {
        held: Held::ByChance(1.0),
        interval: always(1.0),
    });
    let ends = [-100.0, 1000.0];
    assert_eq!(reached(&movement, None, false, ends), [-100.0, 0.0]);
    assert_eq!(reached(&movement, jumps, false, ends), [-100.0, 390.0]);
    assert_eq!(reached(&movement, None, true, ends), ends);
    movement.gravity = 0.0;
    assert_eq!(reached(&movement, None, false, ends), [0.0; 2]);
}

/// A bot that jumps is not slow while it moves up or down fast, so it stays longer at a wall.
#[test]
fn jumping_bots_stay_at_walls() {
    let mut bot = walker(50.0, at(Some(0.5)));
    let usual = real_time(&bot);
    bot.movement.jump_speed = Range::new(1200.0, 1200.0);
    bot.movement.air_control = 1.0;
    bot.movement.keeps_jumping = true;
    bot.movement.can_jump = true;
    bot.heights[1] = PHYSICS.walls.open;
    bot.jumps = Some(Jumps {
        held: Held::ByChance(1.0),
        interval: always(1.0),
    });
    let time = real_time(&bot);
    assert!(time > usual + 0.2, "{time} instead of {usual}");
}

/// A direction turns around where it changes its sign, also behind the player. Tiny steps do not count.
#[test]
fn turns_are_seen() {
    assert_eq!(turns_of(&[0.0, 0.1, 0.2, 0.1, 0.0, 0.1]), 2);
    assert_eq!(turns_of(&[3.0, 3.1, -3.1, -3.0]), 0);
    let tiny = PHYSICS.walls.slowest * PHYSICS.clock.frame * PHYSICS.clock.sample as f64;
    assert_eq!(turns_of(&[0.0, 0.1, 0.1 - tiny / 2.0, 0.2]), 0);
}

/// A bot that turns around in the open again and again is not like one that only turns around by its own
/// long times.
#[test]
fn turns_count_for_the_gap() {
    let bot = walker(5.0, at(Some(1.0)));
    let course = Course::new(&bot, 0..4).expect("the bot moves");
    let gap = |sideways| course.gap(&bot.movement, sideways, || Turning::pair(None, 1000.0));
    let [real, own] = [gap(&course.times()), gap(bot.sideways())];
    assert!(real < PHYSICS.walls.turns / 2.0, "{real}");
    assert!(own > PHYSICS.walls.turns / 2.0, "{own}");
}

/// The same bot with the same rule has no gap, and one that does not care about walls has one.
#[test]
fn gaps_are_there_only_for_other_bots() {
    let bot = walker(50.0, at(None));
    let course = Course::new(&bot, 0..4).expect("the bot moves");
    assert_eq!(
        course.gap(&bot.movement, bot.sideways(), || Turning::both(&bot)),
        0.0
    );
    let other = walker(50.0, at(Some(0.0)));
    assert!(course.gap(&bot.movement, bot.sideways(), || Turning::both(&other)) > 0.2);
}

/// A bot that has little control in the air and turns around again and again only wobbles. It is
/// compared as well, with the times that it really has.
#[test]
fn wobbling_bots_are_compared() {
    let mut bot = walker(50.0, at(Some(1.0)));
    bot.movement.gravity = 0.0;
    bot.heights[0] = -1000.0;
    bot.movement.air_control = 0.02;
    let time = real_time(&bot);
    assert!((0.3..0.8).contains(&time), "{time}");
}

/// A wall throws back a bot in the air that bounces. So it leaves the wall at once, and is farther away
/// soon afterwards than one that has to gain its speed again.
#[test]
fn bouncing_bots_leave_walls_at_once() {
    let mut bot = walker(50.0, at(None));
    bot.movement.gravity = 0.0;
    bot.heights[0] = -1000.0;
    bot.movement.air_control = 0.01;
    bot.movement.bounces = true;
    let course = Course::new(&bot, 0..4).expect("the bot moves");
    let plain = Movement {
        bounces: false,
        ..bot.movement.clone()
    };
    let gap = |movement| course.gap(movement, bot.sideways(), || Turning::both(&bot));
    assert_eq!(gap(&bot.movement), 0.0);
    assert!(gap(&plain) > 0.05, "{}", gap(&plain));
}

/// A bot that does nothing at walls is also played if they throw it back.
#[test]
fn bots_without_turns_bounce() {
    let mut bot = walker(5.0, at(None));
    bot.walls = None;
    bot.movement.gravity = 0.0;
    bot.heights[0] = -1000.0;
    bot.movement.air_control = 1.0;
    let course = Course::new(&bot, 0..4).expect("the bot moves");
    let thrown = Movement {
        bounces: true,
        ..bot.movement.clone()
    };
    let gap = course.gap(&thrown, bot.sideways(), || Turning::both(&bot));
    assert!(gap > 0.0, "{gap}");
}

/// Outlines are found in a direction and around a point.
#[test]
fn outlines_have_distances() {
    let square = vec![
        ([1.0, 0.0], 10.0),
        ([-1.0, 0.0], 10.0),
        ([0.0, 1.0], 10.0),
        ([0.0, -1.0], 10.0),
    ];
    assert_eq!(distance(&square, [30.0, 5.0]), (20.0, [1.0, 0.0]));
    assert_eq!(distance(&square, [0.0, -4.0]), (-6.0, [0.0, -1.0]));
    assert_eq!(way_to(&square, [30.0, 5.0], [-1.0, 0.0]), 20.0);
    assert_eq!(way_to(&square, [30.0, 5.0], [1.0, 0.0]), f64::INFINITY);
    assert_eq!(way_to(&square, [30.0, 15.0], [-1.0, 0.0]), f64::INFINITY);
}
