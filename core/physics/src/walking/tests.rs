//! Tests for bodies that hit something.

use super::*;
use crate::PHYSICS;
use crate::walls::leads_away;
use contracts::scenario::profiles::{Fuel, Held, Jetpack, JumpKey, Rules};

/// Returns a body that has moved for a frame against a wall at an angle of 45 degrees, at which it was
/// before. It uses no keys.
fn after_hit(bounces: bool, stands: bool) -> [f64; 2] {
    let mut body = Body::new([0.0; 2]);
    body.speed = [600.0, 0.0];
    let half = 0.5_f64.sqrt();
    let near = [vec![([-half, half], 0.0)]];
    let movement = Movement {
        bounces,
        ..Movement::default()
    };
    let walls = Walls {
        near: &near,
        others: &[],
        radius: 0.0,
        reach: 0.0,
    };
    let ahead = [[1.0, 0.0], [0.0, 1.0]];
    body.go(&movement, [0.0; 2], ahead, stands, walls);
    body.speed
}

/// What is solid mirrors the speed of a body in the air that bounces. It only stops the part that leads
/// there if the body stands, or does not bounce.
#[test]
fn bodies_bounce_in_the_air() {
    let close =
        |one: [f64; 2], other: [f64; 2]| dot(moved(one, other, -1.0), [1.0, 1.0]).abs() < 1e-6;
    assert!(close(after_hit(true, false), [0.0, 600.0]));
    assert!(close(after_hit(false, false), [300.0, 300.0]));
    assert!(close(after_hit(true, true), [300.0, 300.0]));
}

/// What is solid pushes a body out only if it can move by itself or something has thrown it.
#[test]
fn still_bodies_stay_in_blocks() {
    let near = [vec![
        ([1.0, 0.0], 100.0),
        ([-1.0, 0.0], 100.0),
        ([0.0, 1.0], 100.0),
        ([0.0, -1.0], 100.0),
    ]];
    for (own, gravity, thrown, expected) in [
        (0.0, 0.0, 0.0, 90.0),
        (500.0, 0.0, 0.0, 100.0),
        (0.0, 1.0, 0.0, 100.0),
        (0.0, 0.0, 60.0, 100.0),
    ] {
        let movement = Movement {
            speed: own,
            gravity,
            ..Movement::default()
        };
        let mut body = Body::new([90.0, 0.0]);
        body.speed = [0.0, thrown];
        let walls = Walls {
            near: &near,
            others: &[],
            radius: 0.0,
            reach: 0.0,
        };
        body.go(&movement, [0.0; 2], [[1.0, 0.0], [0.0, 1.0]], false, walls);
        assert_eq!(body.place[0], expected, "{own} {gravity} {thrown}");
    }
}

/// The direction changes the speed and the way of a body in the air as on the ground.
#[test]
fn directions_count_in_the_air() {
    let movement = Movement {
        speed: 500.0,
        acceleration: 5000.0,
        air_control: 1.0,
        directions: Directions {
            back: 0.4,
            ahead_part: 0.75,
            ..Directions::default()
        },
        ..Movement::default()
    };
    let axes = [[1.0, 0.0], [0.0, 1.0]];
    for stands in [true, false] {
        for (keys, expected) in [([1.0, 1.0], [300.0, 400.0]), ([-1.0, 0.0], [-200.0, 0.0])] {
            let mut body = Body::new([0.0; 2]);
            let near: [Outline; 0] = [];
            for _ in 0..120 {
                let walls = Walls {
                    near: &near,
                    others: &[],
                    radius: 0.0,
                    reach: 0.0,
                };
                body.go(&movement, keys, axes, stands, walls);
            }
            let gaps = [0, 1].map(|axis| (body.speed[axis] - expected[axis]).abs());
            assert!(gaps[0].max(gaps[1]) < 1.0, "{stands}: {:?}", body.speed);
        }
    }
}

/// A body slides along a wall of two parts, over the edge between them, and around its last corner.
#[test]
fn bodies_slide_over_edges() {
    let part = |low: f64, high: f64| -> Outline {
        vec![
            ([0.0, 1.0], 0.0),
            ([0.0, -1.0], 100.0),
            ([-1.0, 0.0], -low),
            ([1.0, 0.0], high),
        ]
    };
    let near = [part(200.0, 400.0), part(0.0, 200.0)];
    let mut body = Body::new([100.5, 20.0]);
    body.speed[0] = 600.0;
    let mut lowest = f64::INFINITY;
    for _ in 0..40 {
        body.speed[1] = -60.0;
        body.slide(Walls {
            near: &near,
            others: &[],
            radius: 20.0,
            reach: 0.0,
        });
        if body.place[0] <= 400.0 {
            lowest = lowest.min(body.place[1]);
        }
    }
    assert!((body.place[0] - 500.5).abs() < 1.0, "{:?}", body.place);
    assert!((lowest - 20.0).abs() < 0.01, "{lowest}");
    assert!(body.place[1] < 20.0, "{:?}", body.place);
}

/// A wall stops a body that is so fast that it would be on the other side of it after a frame, or throws it back.
#[test]
fn fast_bodies_do_not_pass_thin_walls() {
    let near: [Outline; 1] = [vec![([1.0, 0.0], 110.0), ([-1.0, 0.0], -100.0)]];
    for (mirrored, expected) in [(None, 0.0), (Some([50_000.0, 0.0]), -50_000.0)] {
        let mut body = Body::new([0.0; 2]);
        body.speed[0] = 50_000.0;
        let walls = Walls {
            near: &near,
            others: &[],
            radius: 20.0,
            reach: 0.0,
        };
        let taken = body.speed;
        body.step(&walls, mirrored, taken, PHYSICS.clock.frame);
        assert!(body.place[0] <= 80.0, "{:?}", body.place);
        assert_eq!(body.speed[0], expected);
        assert!(body.touches[0].is_some());
    }
}

/// A body in a corner touches both walls, whatever their order, and knows the one to which its keys lead (docs/porting-followup.md,
/// C-014).
#[test]
fn corners_have_two_walls() {
    let right: Outline = vec![([-1.0, 0.0], -100.0)];
    let ahead: Outline = vec![([0.0, -1.0], -100.0)];
    let front = [[0.0, 1.0], [1.0, 0.0]];
    let mut dice = Dice(1);
    let mut own = Own::new(Some(Swing::default()), None, &mut dice);
    (own.is_back, own.rests) = (true, 0.0);
    let still = Own::new(None, None, &mut dice);
    for near in [[right.clone(), ahead.clone()], [ahead, right]] {
        let mut body = Body::new([70.0, 70.0]);
        body.speed = [5000.0, 5000.0];
        let walls = Walls {
            near: &near,
            others: &[],
            radius: 20.0,
            reach: 0.0,
        };
        let taken = body.speed;
        body.step(&walls, None, taken, PHYSICS.clock.frame);
        assert_eq!((body.place, body.speed), ([80.0; 2], [0.0; 2]));
        assert!(body.touches.iter().all(Option::is_some));
        assert_eq!(leads_away(&body, [&own, &still], front, 1.0), Some(-1.0));
    }
}

/// A ceiling throws a bot down at once if it bounces, and only stops any other.
#[test]
fn bots_bounce_at_ceilings() {
    for (bounces, expected) in [(true, -500.0), (false, 0.0)] {
        let mut dice = Dice(1);
        let mut climb = Climb::new(None, &mut dice);
        climb.speed = 500.0;
        let movement = Movement {
            bounces,
            ..Movement::default()
        };
        climb.step(&movement, None, None, [-100.0, 1.0], 0.0, &mut dice);
        assert_eq!(climb.speed, expected);
    }
}

/// A bot with keys in turns first holds the one for jumping, and then the other one for as long. A pause
/// follows each of them.
#[test]
fn keys_in_turns_leave_time_for_the_other_one() {
    let jumps = Jumps {
        interval: Range::new(1.0, 1.0),
        held: Held::InTurns {
            pause: Range::new(0.5, 0.5),
        },
    };
    let mut dice = Dice(1);
    let mut climb = Climb::new(None, &mut dice);
    let held = (0..12).map(|half| {
        let now = f64::from(half) * 0.5;
        climb.press(&Movement::default(), Some(jumps), now, &mut dice);
        climb.key.is_down
    });
    let held: Vec<_> = held.collect();
    let round = [true, true, false, false, false, false];
    assert_eq!(held, [round, round].concat());
}

/// Returns the speed of a body in the air after a frame. It is faster than its highest speed of 500 cm/s,
/// and its keys lead ahead, back or nowhere.
fn after_push(speed: f64, key: f64, braking_friction: f64) -> f64 {
    let mut body = Body::new([0.0; 2]);
    body.push([speed / PHYSICS.clock.frame, 0.0]);
    let movement = Movement {
        speed: 500.0,
        acceleration: 600.0,
        air_control: 1.0,
        air_friction: 6.0,
        braking_friction,
        ..Movement::default()
    };
    let walls = Walls {
        near: &[] as &[Outline],
        others: &[],
        radius: 0.0,
        reach: 0.0,
    };
    let ahead = [[1.0, 0.0], [0.0, 1.0]];
    body.go(&movement, [key, 0.0], ahead, false, walls);
    body.speed[0]
}

/// A body that others push keeps a speed above its highest one, unless it brakes or uses its keys against
/// it. Braking ends at its highest speed as long as its keys lead on.
#[test]
fn pushed_bodies_keep_their_speed() {
    for (speed, key, braking, expected) in [
        (1000.0, 1.0, 0.0, 1000.0),
        (1000.0, 1.0, 1.0, 900.0),
        (510.0, 1.0, 1.0, 500.0),
        (1000.0, -1.0, 0.0, 990.0),
        (1000.0, -1.0, 1.0, 890.0),
        (1000.0, 0.0, 1.0, 900.0),
        (495.0, 1.0, 0.0, 500.0),
    ] {
        let found = after_push(speed, key, braking);
        assert!(
            (found - expected).abs() < 1e-6,
            "{speed} {key} {braking}: {found}"
        );
    }
}

/// Whether the friction of the air counts for a character of KovaaKs is up to the gravity and the flight of its profile, not to a dash that takes its gravity away for
/// some time, and to its highest speed, of which the game compares the square (0x141072160).
#[test]
fn a_dash_does_not_change_the_friction_of_the_air() {
    for (drags, gravity, speed, expected) in [
        (Some(false), 0.0, 500.0, false),
        (Some(false), 980.0, 500.0, false),
        (Some(true), 0.0, 500.0, true),
        (Some(true), 980.0, 500.0, true),
        (Some(false), 0.0, 50.0, true),
        (Some(false), 0.0, -500.0, false),
        (Some(false), 0.0, -50.0, true),
        (None, 0.0, 500.0, true),
        (None, 980.0, 500.0, false),
    ] {
        let mut body = Body::new([0.0; 2]);
        body.push([100.0 / PHYSICS.clock.frame, 0.0]);
        let movement = Movement {
            speed,
            pace: 1.0,
            gravity,
            rules: Rules {
                drags,
                ..Rules::default()
            },
            ..Movement::default()
        };
        body.take_most_for(&movement, [0.0, 1.0]);
        let found = body.is_dragged(&movement);
        assert_eq!(found, expected, "{drags:?} {gravity} {speed}");
    }
}

/// Pushes and a jetpack lift a bot off the floor if they are stronger than gravity, and a fall has a
/// highest speed.
#[test]
fn bots_are_lifted() {
    let jetpack = Jetpack {
        acceleration: 1500.0,
        speed: 200.0,
        air_control: 1.0,
        delay: 0.0,
        fuel: None,
    };
    let jumps = Jumps {
        held: Held::ByChance(1.0),
        interval: Range::new(1.0, 1.0),
    };
    for (pushes, jetpack, start, expected) in [
        (None, None, 0.0, 0.0),
        (Some(500.0), None, 0.0, 0.0),
        (Some(1500.0), None, 0.0, 520.0),
        (None, Some(jetpack), 0.0, 200.0),
        (None, None, -5000.0, -300.0),
    ] {
        let mut dice = Dice(1);
        let mut climb = Climb::new(None, &mut dice);
        (climb.speed, climb.stands) = (start, start == 0.0);
        let movement = Movement {
            gravity: 980.0,
            fall_speed: Some(300.0),
            jetpack,
            ..Movement::default()
        };
        let low = if start == 0.0 { 0.0 } else { -10_000.0 };
        for frame in 0..60 {
            let now = f64::from(frame) * PHYSICS.clock.frame;
            let room = [low, 10_000.0];
            climb.step(&movement, Some(jumps), pushes, room, now, &mut dice);
        }
        let is_near = (climb.speed - expected).abs() < 10.0;
        assert!(is_near, "{pushes:?} {jetpack:?}: {}", climb.speed);
    }
}

/// Returns whether a jetpack is on in each frame, like in 0x14106c440 of the game. Its fuel never gets below -1 by a refill below 0.
fn burning(fuel: Fuel, frames: &[[bool; 2]]) -> Vec<bool> {
    let frame = PHYSICS.clock.frame;
    let (mut left, mut blocked) = (fuel.size, 0.0);
    let pass = |(index, [is_held, stands]): (usize, &[bool; 2])| {
        let now = index as f64 * frame;
        let is_on = *is_held && now >= blocked && left >= 0.0;
        if is_on {
            left -= frame;
            if left <= 0.0 {
                (left, blocked) = (-0.25, now + 0.25);
            }
        } else if *stands || fuel.refills_in_air {
            left = (left + frame * fuel.refill).clamp(-1.0, fuel.size);
        }
        is_on
    };
    frames.iter().enumerate().map(pass).collect()
}

/// Fuel lasts for its time, and comes back on the ground, like in the game. In the air it only does so if the jetpack says that.
#[test]
fn fuel_comes_back_on_the_ground() {
    let phases = [
        ([true, false], 90),
        ([false, false], 60),
        ([true, false], 30),
        ([false, true], 45),
        ([true, false], 90),
        ([true, true], 200),
    ];
    let frames: Vec<_> = phases.map(|(keys, count)| vec![keys; count]).concat();
    let refills = [-0.7, 0.0, 0.47, 1.93]
        .into_iter()
        .flat_map(|refill| [(refill, false), (refill, true)]);
    for (refill, refills_in_air) in refills {
        let fuel = Fuel {
            size: 0.99,
            refill,
            debt: 0.25,
            block: 0.25,
            deepest: 1.0,
            refills_in_air,
        };
        let mut tank = Tank::default();
        let found = frames.iter().enumerate().map(|(index, keys)| {
            let now = index as f64 * PHYSICS.clock.frame;
            tank.pass(
                Some(fuel),
                [keys[0] && now >= tank.ready, keys[1]],
                now,
                PHYSICS.clock.frame,
            )
        });
        let found: Vec<_> = found.collect();
        assert_eq!(found, burning(fuel, &frames), "{refill} {refills_in_air}");
        assert!(found[0] && !found[70], "{refill} {refills_in_air}");
    }
}

/// A jump switches a jetpack off for its delay, which may have no end. Before the first jump, it works in any case.
#[test]
fn jumps_switch_jetpacks_off() {
    for (delay, jumps, later, is_on) in [
        (0.0, true, 0.0, true),
        (0.5, true, 0.0, false),
        (0.5, true, 0.5, true),
        (f64::INFINITY, true, 10.0, false),
        (f64::INFINITY, false, 0.0, true),
    ] {
        let movement = Movement {
            can_jump: true,
            jetpack: Some(Jetpack {
                acceleration: 1500.0,
                speed: 200.0,
                air_control: 1.0,
                delay,
                fuel: None,
            }),
            ..Movement::default()
        };
        let mut dice = Dice(1);
        let mut climb = Climb::new(None, &mut dice);
        (climb.key.is_down, climb.stands) = (true, true);
        assert_eq!(jumps && climb.jump(&movement, true, 0.0, &mut dice), jumps);
        let gained = climb.burn(&movement, false, later);
        assert_eq!(gained > 0.0, is_on, "{delay} {jumps} {later}");
    }
}

/// Returns when a body jumps in three seconds that holds its jump key at some times, in its first or a later life. Each of
/// its jumps takes about a second.
fn jumps(remembers: bool, life: usize, is_held: impl Fn(f64) -> bool) -> Vec<f64> {
    let gravity = 980.0;
    let speed = gravity / 2.0;
    let movement = Movement {
        gravity,
        can_jump: true,
        jump_speed: Range::new(speed, speed),
        jump_key: Some(JumpKey {
            remembers,
            blocked: [0.1, 0.6],
            counts: 0.2,
        }),
        ..Movement::default()
    };
    let mut dice = Dice(1);
    let mut climb = Climb::new(None, &mut dice);
    if life > 0 {
        climb.come_back();
    }
    let mut found = Vec::new();
    for frame in 0..180 {
        let now = f64::from(frame) * PHYSICS.clock.frame;
        climb.hold(is_held(now));
        climb.step(&movement, None, None, [0.0, 10_000.0], now, &mut dice);
        if climb.jumped == now {
            found.push(now);
        }
    }
    found
}

/// Tells whether two lists of times are the same, but for two frames.
fn are_close(found: &[f64], expected: &[f64]) -> bool {
    let is_near = |(one, other): (&f64, &f64)| (one - other).abs() < 2.0 * PHYSICS.clock.frame;
    found.len() == expected.len() && found.iter().zip(expected).all(is_near)
}

/// A key that a body presses in the air and still holds when it lands makes it jump at once, but only if its game remembers
/// that it was up.
#[test]
fn keys_from_the_air_count_at_the_landing() {
    let is_held = |now: f64| !(0.8..1.0).contains(&now) && now >= 0.5;
    let found = jumps(true, 0, is_held);
    assert!(are_close(&found, &[0.5, 1.5]), "{found:?}");
    let found = jumps(false, 0, is_held);
    assert!(are_close(&found, &[0.5]), "{found:?}");
}

/// A key that is held from the start on counts later, and a body that has come back waits even longer. The time after which
/// the key counts also frees one that a jump has just used, so a very early jump has another one at its landing.
#[test]
fn bodies_wait_for_their_first_jump() {
    let found = jumps(true, 0, |_| true);
    assert!(are_close(&found, &[0.2]), "{found:?}");
    let found = jumps(true, 1, |_| true);
    assert!(are_close(&found, &[0.6]), "{found:?}");
    let found = jumps(true, 0, |now| now >= 0.12);
    assert!(are_close(&found, &[0.12, 1.15]), "{found:?}");
}

/// A bot draws each next direction and each rest with their chances, and never the same direction twice in a row if it may not.
#[test]
fn bots_draw_their_next_direction() {
    let second = Range::new(1.0, 1.0);
    let swing = Swing {
        there: second,
        back: second,
        ..Swing::default()
    };
    for (turns, sure, wanted) in [
        ([0.0; 2], 0.0, [0.5, 0.3]),
        ([0.6, 0.4], 1.0, [0.3505, 0.2577]),
    ] {
        let draws = Draws {
            chances: [0.5, 0.3],
            turns,
            sure: [sure; 2],
            times: [second; 2],
            rest: second,
        };
        let mut dice = Dice(1);
        let mut own = Own::new(Some(swing), None, &mut dice);
        own.begin(Some(draws), &mut dice);
        let (mut counts, mut repeats, mut last) = ([0.0_f64; 2], 0, None);
        for step in 0..100_000 {
            let now = f64::from(step);
            own.pass(now, &mut dice);
            let half = own.half(now);
            if let Some(half) = half {
                counts[usize::from(half == Half::Back)] += 1e-5;
            }
            repeats += usize::from(half.is_some() && half == last);
            last = half;
        }
        let mut pairs = counts.iter().zip(wanted);
        assert!(
            pairs.all(|(found, wanted)| (found - wanted).abs() < 0.01),
            "{counts:?}"
        );
        assert_eq!(repeats == 0, sure > 0.0);
    }
}

/// A movement without a pause that begins in one turns around as soon as the time for its way is over, and once more when the
/// old pause is.
#[test]
fn old_pauses_end_with_a_turn() {
    let always = |time| Range::new(time, time);
    let swing = |time, pause| Swing {
        there: always(time),
        back: always(time),
        pause: always(pause),
        ..Swing::default()
    };
    let first = Start {
        half: Half::There,
        returns: true,
    };
    let mut dice = Dice(1);
    let mut own = Own::new(Some(swing(1.0, 0.6)), Some(first), &mut dice);
    own.next(1.0, &mut dice);
    own.change(Some(swing(0.4, 0.0)), None);
    own.renew(1.1, &mut dice);
    let ways = [1.45, 1.55, 1.65, 1.95, 2.05].map(|now| {
        own.pass(now, &mut dice);
        own.way(now)
    });
    assert_eq!(ways, [0.0, -1.0, 1.0, 1.0, -1.0]);
}

/// The fuel of a jetpack loses the length of each frame with numbers of 32 bits, and is empty as soon as nothing is left (0x14106c440). The frames were worked out with these
/// steps.
#[test]
fn fuel_lasts_as_long_as_in_the_game() {
    for (size, expected) in [(0.2, 49), (0.5, 121), (1.0, 241)] {
        let fuel = Fuel {
            size,
            refill: 1.0,
            refills_in_air: false,
            block: 0.25,
            debt: 0.25,
            deepest: 1.0,
        };
        let mut tank = Tank::default();
        let beat = single(1.0 / 240.0);
        let is_empty = |tank: &Tank| tank.ready > f64::NEG_INFINITY;
        let frames = (1..).find(|frame| {
            tank.pass(Some(fuel), [true, false], f64::from(*frame) * beat, beat);
            is_empty(&tank)
        });
        assert_eq!(frames, Some(expected), "{size}");
    }
}
