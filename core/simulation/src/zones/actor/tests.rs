//! Tests for bots in their rooms.

use super::*;
use crate::samples::{map, runner};
use crate::zones::acts::{Axis, Deed};
use crate::zones::bursts::Bursting;
use crate::zones::growth::End;
use crate::zones::hops::Hops;
use crate::zones::legs::{PROFILE, Walking};
use crate::zones::wings::Flying;
use contracts::scenario::BotKind;
use contracts::scenario::Sourced;
use contracts::scenario::map::Map;
use contracts::scenario::profiles::{
    Boost, Crouching, Dash, Draws, Flight, Freeze, Half, Held, Jumps, Leg, Lowering, Renewal,
    Start, Swing, WallTurn,
};
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::Rotation;
use physics::PHYSICS;
use physics::obstacles::Obstacles;
use physics::walls::Turning;
use serde_json::{from_value, json};
use std::sync::LazyLock;

/// Lets a bot live for some seconds in a map, and returns where it is after each frame, until it dies.
fn live(bot: Bot, map: &Map, height: Height, time: f64) -> Vec<Point> {
    watch(bot, map, (height, None), time, |actor| actor.middle())
}

/// Lets a bot live for some seconds in a map with its height and growth, and returns what is to see of it after
/// each frame, until it dies.
fn watch<T>(
    bot: Bot,
    map: &Map,
    (height, growth): (Height, Option<Growth>),
    time: f64,
    look: impl Fn(&Actor<Turning>) -> T,
) -> Vec<T> {
    let change = |manner: &mut Manner<Turning>| (manner.height, manner.growth) = (height, growth);
    observe(bot, map, change, time, look)
}

/// Lets a bot live for some seconds in a map with a change of how it behaves, and returns what is to see of it after each
/// frame, until it dies.
fn observe<T>(
    bot: Bot,
    map: &Map,
    change: impl Fn(&mut Manner<Turning>),
    time: f64,
    look: impl Fn(&Actor<Turning>) -> T,
) -> Vec<T> {
    let kind = BotKind {
        name: "Bot".to_owned(),
        weight: 1.0,
        places: Vec::new(),
        profile: Some(Sourced::unsourced(bot)),
    };
    let obstacles = Obstacles::of(map);
    let kinds = std::slice::from_ref(&kind);
    let role = Role::new(&kind, kinds, map, &obstacles).expect("there is a place for it");
    let manners = |bot: &Bot, pattern: Option<&Pattern>| {
        let mut manner = Manner {
            turns: Turning::pair(
                pattern.and_then(|it| it.walls),
                bot.character.movement.speed,
            ),
            height: Height::Stopped,
            wings: None,
            legs: None,
            bursts: None,
            sweep: None,
            growth: None,
            acts: Arc::default(),
            glider: None,
            hops: None,
            is_raised: false,
        };
        change(&mut manner);
        manner
    };
    let mut actor = Actor::new(&role, 1, &manners, true, None);
    let mut places = Vec::new();
    for frame in 0..(time / PHYSICS.clock.frame).round() as usize {
        if actor.step(frame as f64 * PHYSICS.clock.frame) {
            break;
        }
        places.push(look(&actor));
    }
    places
}

/// Lets a bot live for some seconds in an empty map, and returns the ways to the sides that it takes, each with the time
/// at which it begins. The way is 0 while it rests.
fn ways(bot: Bot, time: f64) -> Vec<(f64, f64)> {
    let height = Height::Stopped;
    let ways = watch(bot, &map(&[]), (height, None), time, |actor| {
        let now = actor.frame as f64 * PHYSICS.clock.frame;
        actor.run.sides.way(now)
    });
    let mut changes: Vec<(f64, f64)> = Vec::new();
    for (frame, way) in ways.into_iter().enumerate() {
        if changes.last().is_none_or(|last| last.1 != way) {
            changes.push((frame as f64 * PHYSICS.clock.frame, way));
        }
    }
    changes
}

/// A bot that draws each next direction does that for its whole life, and also takes the same one again.
#[test]
fn bots_go_on_drawing_directions() {
    let second = Range::new(1.0, 1.0);
    let mut bot = runner();
    let pattern = &mut bot.patterns[0].value;
    pattern.sideways = Some(Swing {
        there: second,
        back: second,
        ..Swing::default()
    });
    pattern.draws[0] = Some(Draws {
        chances: [0.5; 2],
        turns: [0.0; 2],
        sure: [0.0; 2],
        times: [second; 2],
        rest: second,
    });
    let turns = ways(bot, 400.0).len();
    assert!((160..240).contains(&turns), "{turns}");
}

/// A turn that is due right before the time of a pattern ends counts, even if both are in the same frame.
#[test]
fn turns_come_before_the_end_of_a_pattern() {
    let always = |time| Range::new(time, time);
    let mut bot = runner();
    let pattern = &mut bot.patterns[0].value;
    pattern.sideways = Some(Swing {
        there: always(1.001),
        back: always(1.001),
        ..Swing::default()
    });
    pattern.time = Some(always(1.005));
    pattern.renewal = Some(Renewal {
        returns: [false; 2],
        at_spawn: true,
    });
    let ways = ways(bot, 10.0);
    assert_eq!(ways.len(), 10, "{ways:?}");
}

/// A turn that is due right before a death counts for the next life, even if no frame is between them.
#[test]
fn turns_come_before_a_death() {
    let always = |time| Range::new(time, time);
    let mut bot = runner();
    let pattern = &mut bot.patterns[0].value;
    pattern.sideways = Some(Swing {
        there: always(1.001),
        back: always(1.001),
        ..Swing::default()
    });
    pattern.first.sideways = Some(Start {
        half: Half::There,
        returns: false,
    });
    pattern.time = Some(always(100.0));
    pattern.renewal = Some(Renewal {
        returns: [false; 2],
        at_spawn: true,
    });
    let kind = BotKind {
        name: "Bot".to_owned(),
        weight: 1.0,
        places: Vec::new(),
        profile: Some(Sourced::unsourced(bot)),
    };
    let map = map(&[]);
    let obstacles = Obstacles::of(&map);
    let kinds = std::slice::from_ref(&kind);
    let role = Role::new(&kind, kinds, &map, &obstacles).expect("there is a place for it");
    let manners = |bot: &Bot, _: Option<&Pattern>| Manner {
        turns: Turning::pair(None, bot.character.movement.speed),
        height: Height::Stopped,
        wings: None,
        legs: None,
        bursts: None,
        sweep: None,
        growth: None,
        acts: Arc::default(),
        glider: None,
        hops: None,
        is_raised: false,
    };
    let mut actor = Actor::new(&role, 1, &manners, false, None);
    let mut life = |time: f64| {
        for frame in 0..=60 {
            actor.step(f64::from(frame) * PHYSICS.clock.frame);
        }
        let past = actor.past(time, 0.5).expect("its times begin anew");
        past.is_back[0]
    };
    assert_eq!([1.0005, 1.0015].map(&mut life), [false, true]);
}

/// Returns a bot that flies down for 100 s, then up.
fn flier() -> Bot {
    let mut bot = runner();
    let time = Range::new(100.0, 100.0);
    let pattern = &mut bot.patterns[0].value;
    pattern.upward = pattern.forward.take().map(|_| Swing {
        there: time,
        back: time,
        ..Swing::default()
    });
    pattern.first.upward = pattern.first.forward.take();
    bot.character.movement.flight = Some(Flight {
        up_speed: 500.0,
        down_speed: 500.0,
        up_acceleration: 5000.0,
        down_acceleration: 5000.0,
        ..Flight::default()
    });
    bot
}

/// Returns the longest time in seconds that a bot stays at one of the side walls of its room. It turns around when it
/// is slower than 95% of its speed of 1000 cm/s, and jumps with a speed under a gravity. The player is so far away
/// that it meets the walls head-on.
fn longest_ride(jump_speed: f64, gravity: f64) -> f64 {
    let mut bot = runner();
    bot.character.hitbox.radius = 50.0;
    let movement = &mut bot.character.movement;
    movement.speed = 1000.0;
    movement.acceleration = 15000.0;
    movement.jump_speed = Range::new(jump_speed, jump_speed);
    movement.gravity = gravity;
    movement.air_control = 1.0;
    movement.keeps_jumping = true;
    let pattern = &mut bot.patterns[0].value;
    let always = Range::new(1000.0, 1000.0);
    pattern.sideways = pattern.forward.take().map(|_| Swing {
        there: always,
        back: always,
        ..Swing::default()
    });
    pattern.first.sideways = pattern.first.forward.take();
    pattern.walls = Some(WallTurn {
        delay: Range::new(0.01, 0.02),
        speed: Some(0.95),
        gap: 0.0,
        ahead: false,
    });
    pattern.jumps = Some(Jumps {
        held: Held::ByChance(1.0),
        interval: Range::new(0.3, 0.7),
    });
    let mut room = map(&[]);
    room.player_spawns[0].position.x = -100_000.0;
    room.solids.extend([-1000.0, 1000.0].map(|side| Solid {
        shape: Shape::Box,
        position: Point::new(0.0, side, 0.0),
        rotation: Rotation::default(),
        size: Point::new(20000.0, 100.0, 20000.0),
        surface: Surface::Wall,
    }));
    let places = live(bot, &room, Height::default(), 60.0);
    let ends = places.iter().map(|place| place.y.abs());
    let end = ends.clone().fold(0.0, f64::max);
    let mut rides = vec![0_usize];
    for place in ends {
        if end - place < 3.0 {
            *rides.last_mut().expect("there is one") += 1;
        } else {
            rides.push(0);
        }
    }
    rides.into_iter().max().unwrap_or_default() as f64 * PHYSICS.clock.frame
}

/// The speed up or down counts for whether a bot is blocked. So a bot like the one of Pasu Track Extrasmooth TE rides
/// along a wall while its jump is faster than that share of its speed, and one with a slower jump never does.
#[test]
fn fast_jumps_ride_walls() {
    let ride = longest_ride(1200.0, 343.0);
    assert!((0.3..0.85).contains(&ride), "{ride}");
    let ride = longest_ride(900.0, 193.06);
    assert!(ride < 0.12, "{ride}");
}

/// A bot moves with its speed to the player, and comes back after its time.
#[test]
fn bots_move_by_their_times() {
    let mut bot = runner();
    bot.character.movement.speed = 200.0;
    let places = live(bot, &map(&[]), Height::Stopped, 20.0);
    let after = |time: f64| places[(time / PHYSICS.clock.frame).round() as usize - 1].x;
    assert!((after(5.0) - 1000.0).abs() < 20.0, "{}", after(5.0));
    assert!((after(10.0) - 2000.0).abs() < 20.0, "{}", after(10.0));
    assert!((after(15.0) - 1000.0).abs() < 40.0, "{}", after(15.0));
}

/// A bot with a detour goes to the other side for that time, and then in its first direction for its own time.
#[test]
fn detours_come_before_the_first_direction() {
    let end = |detour, time| {
        let mut bot = runner();
        let pattern = &mut bot.patterns[0].value;
        let always = Range::new(1000.0, 1000.0);
        pattern.sideways = pattern.forward.take().map(|_| Swing {
            there: always,
            back: always,
            ..Swing::default()
        });
        pattern.first.sideways = pattern.first.forward.take();
        pattern.detour = detour;
        let places = live(bot, &map(&[]), Height::default(), time);
        places.last().expect("it lives").y
    };
    let detour = Some(Range::new(0.5, 0.5));
    assert!(end(None, 0.4) * end(detour, 0.4) < 0.0);
    assert!(end(None, 5.0) * end(detour, 5.0) > 0.0);
    assert!(end(None, 5.0).abs() > end(detour, 5.0).abs());
}

/// A bot that crouches in turns has its own speed first and then the other one, after each time.
#[test]
fn crouching_bots_change_their_speed() {
    let mut bot = runner();
    bot.character.movement.speed = 200.0;
    bot.character.movement.braking_friction = 1.0;
    bot.character.movement.gravity = 980.0;
    bot.patterns[0].value.crouching = Some(Crouching {
        interval: Range::new(1.0, 1.0),
        held: Held::InTurns {
            pause: Range::default(),
        },
        speed: 2.0,
        acceleration: 1.0,
        height: 1.0,
        lowering: Lowering::default(),
    });
    let places = live(bot, &map(&[]), Height::Stopped, 4.0);
    let at = |time: f64| places[((time / PHYSICS.clock.frame).round() as usize).max(1) - 1].x;
    let ways = [0.0, 1.0, 2.0, 3.0].map(|time| at(time + 1.0) - at(time));
    for (way, expected) in ways.into_iter().zip([200.0, 400.0, 200.0, 400.0]) {
        assert!((way - expected).abs() < 15.0, "{ways:?}");
    }
}

/// An event and crouching both set the speed of an Aimbeast bot from its own one, so only the last of them counts
/// (docs/porting-followup.md, C-066). This one crouches from 1 s to 2 s with twice its speed, and gets three times its speed at 1.5 s.
#[test]
fn the_last_change_of_the_speed_counts() {
    let mut bot = runner();
    bot.character.movement.speed = 200.0;
    bot.character.movement.braking_friction = 1.0;
    bot.character.movement.gravity = 980.0;
    bot.patterns[0].value.crouching = Some(Crouching {
        interval: always(1.0),
        held: Held::InTurns {
            pause: Range::default(),
        },
        speed: 2.0,
        acceleration: 1.0,
        height: 1.0,
        lowering: Lowering::default(),
    });
    let act = Act {
        cue: Cue::Timer(always(1.5)),
        chance: 1.0,
        deed: Deed::Pace(always(3.0)),
    };
    let change = |manner: &mut Manner<Turning>| manner.acts = Arc::new([act]);
    let places = observe(bot, &map(&[]), change, 2.9, |actor| actor.middle().x);
    let at = |time: f64| places[(time / PHYSICS.clock.frame).round() as usize];
    let speeds = [0.5, 1.25, 1.75, 2.75].map(|time| (at(time + 0.1) - at(time)) / 0.1);
    for (speed, expected) in speeds.into_iter().zip([200.0, 400.0, 600.0, 200.0]) {
        assert!((speed - expected).abs() < 10.0, "{speeds:?}");
    }
}

/// A bot that crouches all the time with four times its acceleration gets four times as far while it speeds up.
#[test]
fn crouching_bots_change_their_acceleration() {
    let way = |acceleration| {
        let mut bot = runner();
        bot.character.movement.speed = 10_000.0;
        bot.character.movement.acceleration = 200.0;
        bot.character.movement.friction = 0.0;
        bot.character.movement.gravity = 980.0;
        bot.patterns[0].value.crouching = Some(Crouching {
            interval: Range::new(9.0, 9.0),
            held: Held::ByChance(1.0),
            speed: 1.0,
            acceleration,
            height: 1.0,
            lowering: Lowering::default(),
        });
        let places = live(bot, &map(&[]), Height::Stopped, 1.0);
        places[places.len() - 1].x - places[0].x
    };
    let share = way(4.0) / way(1.0);
    assert!((share - 4.0).abs() < 0.05, "{share}");
}

/// A bot that crouches on the ground gets lower with its feet in place, and one that grows does so around its
/// middle.
#[test]
fn bots_change_their_size() {
    let mut bot = runner();
    bot.character.movement.gravity = 980.0;
    let grown = Growth {
        sizes: [2.0, 3.0, 3.0],
        times: [1.0, 100.0, 1.0],
        end: End::Stays,
    };
    let manner = (Height::Stopped, Some(grown));
    let look = |bot: &Bot| watch(bot.clone(), &map(&[]), manner, 2.0, |actor| actor.seen());
    let sizes = look(&bot);
    let (middle, size) = sizes[(0.5 / PHYSICS.clock.frame) as usize];
    assert!(
        (size[0] - 2.5).abs() < 0.03 && size[0] == size[1],
        "{size:?}"
    );
    assert!((middle.z - 50.0).abs() < 1.0, "{middle:?}");
    bot.patterns[0].value.crouching = Some(Crouching {
        interval: Range::new(9.0, 9.0),
        held: Held::ByChance(1.0),
        speed: 1.0,
        acceleration: 1.0,
        height: 0.5,
        lowering: Lowering::default(),
    });
    let sizes = watch(bot, &map(&[]), (Height::Stopped, None), 2.0, |actor| {
        actor.seen()
    });
    let (middle, size) = sizes[60];
    assert_eq!(size, [1.0, 0.5]);
    assert!((middle.z - 25.0).abs() < 1.0, "{middle:?}");
}

/// A floor stops a flying bot.
#[test]
fn floors_stop_flying_bots() {
    let mut room = map(&[]);
    room.spawn_groups[0].areas[0].position.z = 1000.0;
    let mut bot = flier();
    let first = &mut bot.patterns[0].value.first.upward;
    first.as_mut().expect("it has one").half = Half::Back;
    let stopped = live(bot, &room, Height::Stopped, 6.0);
    let end = stopped.last().expect("it lives").z;
    assert!((end - 50.0).abs() < 5.0, "{end}");
}

/// Returns when a bot holds a key by a chance in each second.
fn by_chance(chance: f64) -> Option<Jumps> {
    Some(Jumps {
        interval: Range::new(1.0, 1.0),
        held: Held::ByChance(chance),
    })
}

/// A flying bot can hold each of its keys for up and down by chance. Both at once cancel each other out.
#[test]
fn fliers_hold_their_keys_by_chance() {
    let mut room = map(&[]);
    room.spawn_groups[0].areas[0].position.z = 2000.0;
    let way = |lifts| {
        let mut bot = flier();
        bot.patterns[0].value.lifts = lifts;
        let places = live(bot, &room, Height::Stopped, 1.0);
        places[places.len() - 1].z - places[0].z
    };
    assert!(way([by_chance(1.0), None]) > 400.0);
    assert!(way([None, by_chance(1.0)]) < -400.0);
    assert_eq!(way([by_chance(1.0); 2]), 0.0);
    assert_eq!(way([by_chance(0.0); 2]), 0.0);
}

/// The key for down is that for crouching, so a bot that flies with its keys in turns has its other speed while it flies
/// down. It stops at once without a key.
#[test]
fn fliers_crouch_while_they_fly_down() {
    let mut room = map(&[]);
    room.spawn_groups[0].areas[0].position.z = 2000.0;
    let mut bot = flier();
    let held = Held::InTurns {
        pause: Range::new(0.25, 0.25),
    };
    let interval = Range::new(0.5, 0.5);
    let flight = bot.character.movement.flight.as_mut().expect("it flies");
    (flight.turning, flight.stopping) = (1000.0, Some(1000.0));
    let pattern = &mut bot.patterns[0].value;
    pattern.upward = Some(Swing {
        there: interval,
        back: interval,
        pause: Range::new(0.25, 0.25),
        ..Swing::default()
    });
    pattern.lifts = [Some(Jumps { interval, held }); 2];
    pattern.crouching = Some(Crouching {
        interval,
        held,
        speed: 0.5,
        acceleration: 1.0,
        height: 1.0,
        lowering: Lowering::default(),
    });
    let usual = bot.character.movement.speed;
    let seen = watch(bot, &room, (Height::Stopped, None), 5.0, |actor| {
        let is_slow = actor.movement.speed < usual;
        [is_slow, actor.run.climb.speed < 0.0]
    });
    assert!(seen.iter().all(|[is_slow, sinks]| is_slow == sinks));
    assert!(seen.contains(&[true, true]) && seen.contains(&[false, false]));
}

/// A flying bot of a game in which it lands walks on the floor until it flies up again.
#[test]
fn fliers_can_land() {
    for lands in [false, true] {
        let mut bot = flier();
        let movement = &mut bot.character.movement;
        let flight = movement.flight.as_mut().expect("it flies");
        flight.lands = lands;
        let time = Range::new(1.0, 1.0);
        let pattern = &mut bot.patterns[0].value;
        pattern.first.upward.as_mut().expect("it has one").half = Half::Back;
        let swing = pattern.upward.as_mut().expect("it flies");
        (swing.there, swing.back) = (time, time);
        let look = |actor: &Actor<Turning>| actor.run.climb.stands;
        let seen = watch(bot, &map(&[]), (Height::Stopped, None), 1.5, look);
        assert_eq!([seen[30], seen[80]], [lands, false]);
    }
}

/// Returns the room with a slope of some degrees that begins 1000 cm before the bot, and a bot that runs there.
fn hill(angle: f64) -> (Bot, Map) {
    let mut room = map(&[]);
    let mut slope = room.solids[0].clone();
    slope.rotation = Rotation::from_degrees(0.0, angle, 0.0);
    let (sin, cos) = angle.to_radians().sin_cos();
    slope.position = Point::new(1000.0 + 50.0 * sin, 0.0, -50.0 * cos);
    room.solids.push(slope);
    room.player_spawns[0].position = Point::new(4000.0, 0.0, 50.0);
    let mut bot = runner();
    let movement = &mut bot.character.movement;
    movement.speed = 500.0;
    movement.gravity = 980.0;
    movement.step_height = 45.0;
    movement.steepest_slope = 44.765;
    (bot, room)
}

/// Bots walk up slopes until an angle, and none that are steeper.
#[test]
fn bots_walk_up_some_slopes() {
    for (angle, climbs) in [(40.0, true), (50.0, false)] {
        let (bot, room) = hill(angle);
        let places = live(bot, &room, Height::Stopped, 4.0);
        let highest = places.iter().map(|it| it.z).fold(0.0, f64::max);
        assert_eq!(highest > 400.0, climbs, "{angle}: {highest}");
        assert!(climbs || highest < 120.0, "{highest}");
    }
}

/// A bot that lands on a steep slope slides down faster and faster.
#[test]
fn bots_slide_down_steep_slopes() {
    let (mut bot, mut room) = hill(60.0);
    room.spawn_groups[0].areas[0].position = Point::new(1500.0, 0.0, 950.0);
    bot.patterns.clear();
    let places = live(bot, &room, Height::Stopped, 3.0);
    let end = places.last().expect("it lives");
    assert!((end.z - 50.0).abs() < 5.0 && end.x < 1000.0, "{end:?}");
    let after = |time: f64| places[(time / PHYSICS.clock.frame) as usize].x;
    let ways = [0.3, 0.6].map(|time| after(time) - after(time + 0.3));
    assert!(ways[1] > 1.2 * ways[0] && ways[0] > 5.0, "{ways:?}");
}

/// A bot that flies down along a slope turns around as a whole at the floor, and also without a level part.
#[test]
fn floors_turn_bots_on_a_slope() {
    let mut room = map(&[]);
    room.spawn_groups[0].areas[0].position.z = 1000.0;
    for is_level in [false, true] {
        let mut bot = flier();
        let pattern = &mut bot.patterns[0].value;
        let first = pattern.first.upward.as_mut().expect("it has one");
        first.half = Half::Back;
        pattern.slope = Some(Half::Back);
        pattern.walls = Some(WallTurn {
            delay: Range::default(),
            speed: None,
            gap: 0.0,
            ahead: false,
        });
        if is_level {
            pattern.sideways = pattern.upward;
            pattern.first.sideways = Some(Start {
                half: Half::There,
                returns: true,
            });
        }
        let places = live(bot, &room, Height::Stopped, 3.0);
        let side = |place: &Point| place.y.abs();
        let far = places.iter().map(side).fold(0.0, f64::max);
        let end = places.last().expect("it lives");
        assert!(end.z > 400.0, "{is_level}: {end:?}");
        assert_eq!(far > 500.0, is_level, "{far}");
        assert!(!is_level || side(end) < far - 300.0, "{far} {end:?}");
    }
}

/// A flying bot without times brakes in one game and keeps its speed in the other one.
#[test]
fn thrown_bots_brake_or_go_on() {
    let up = Point::new(0.0, 0.0, 1.0);
    let launch = contracts::scenario::map::Effect::Launch(contracts::scenario::map::Launch {
        way: up,
        speed: Range::new(500.0, 500.0),
    });
    let room = map(&[(Point::new(0.0, 0.0, 50.0), launch)]);
    let mut bot = flier();
    bot.patterns.clear();
    let end = |height| {
        live(bot.clone(), &room, height, 2.0)
            .last()
            .expect("it lives")
            .z
    };
    assert!(
        (end(Height::Kept) - 1050.0).abs() < 20.0,
        "{}",
        end(Height::Kept)
    );
    assert!(end(Height::Stopped) < 100.0, "{}", end(Height::Stopped));
}

/// A jetpack that starts close to the floor holds a bot above it, which falls without one. That is so before the first
/// hit too, because the events that let a bot of Aimbeast wait only change its speed (`AB_M_BOT.txt` L1144-1152).
#[test]
fn jetpacks_hold_bots_above_the_floor() {
    let mut room = map(&[]);
    room.spawn_groups[0].areas[0].position.z = 1000.0;
    let mut bot = runner();
    bot.character.movement.gravity = 980.0;
    let never = Range::new(100.0, 100.0);
    let jet = Jet {
        interval: never,
        duration: Range::new(0.5, 0.5),
        starts: 1.0,
        stops: 1.0,
        force: Range::new(6000.0, 6000.0),
        ramp: 0.0,
        speed: 1000.0,
        braking: 0.0,
        clearances: [600.0, 0.0],
        grounded: false,
        jump: None,
    };
    for waits in [false, true] {
        bot.waits = waits;
        let lowest = |height| {
            let places = live(bot.clone(), &room, height, 6.0);
            places.iter().map(|it| it.z).fold(f64::INFINITY, f64::min)
        };
        assert!((lowest(Height::Stopped) - 50.0).abs() < 1.0);
        assert!(lowest(Height::Lifted(jet)) > 400.0);
    }
}

/// A bot that appears partly in the floor or in a ceiling gets out of it and stays in the room.
#[test]
fn bots_get_out_of_floors_and_ceilings() {
    for height in [40.0, 60.0] {
        let mut room = map(&[]);
        let mut roof = room.solids[0].clone();
        roof.position.z = 155.0;
        room.solids.push(roof);
        room.spawn_groups[0].areas[0].position.z = height;
        let mut bot = runner();
        bot.patterns.clear();
        let end = *live(bot, &room, Height::Stopped, 0.5)
            .last()
            .expect("it lives");
        assert!(end.x.hypot(end.y) < 1.0, "{end:?}");
        assert!((50.0..=55.0).contains(&end.z), "{end:?}");
    }
}

/// A bot on a path comes back to its start after a round.
#[test]
fn paths_are_closed() {
    let mut room = map(&[]);
    let corners = [[0.0, 0.0], [300.0, 0.0], [300.0, 400.0]];
    room.spawn_groups[0].path = Some(Sourced::unsourced(Path {
        points: corners.map(|[x, y]| Point::new(x, y, 100.0)).to_vec(),
        speed: 600.0,
    }));
    let places = live(runner(), &room, Height::Stopped, 3.0);
    let after = |time: f64| places[(time / PHYSICS.clock.frame).round() as usize];
    assert!((after(0.5) - Point::new(300.0, 0.0, 100.0)).length() < 1.0);
    assert!((after(2.0) - Point::new(0.0, 0.0, 100.0)).length() < 1.0);
}

/// A bot that flies at the player dies at the end of its last leg.
#[test]
fn approaches_end() {
    let mut bot = runner();
    bot.approach = Some(Approach {
        start: 0.0,
        legs: vec![
            Leg {
                time: 1.0,
                speed: 300.0,
            },
            Leg {
                time: 0.5,
                speed: 600.0,
            },
        ],
    });
    let places = live(bot, &map(&[]), Height::Stopped, 5.0);
    assert!((places.len() as f64 * PHYSICS.clock.frame - 1.5).abs() < 0.05);
    let end = places.last().expect("it lives").x;
    assert!((end - 600.0).abs() < 20.0, "{end}");
}

/// A dash leads a bot as far as it says, a stop holds it, and a push lifts it.
#[test]
fn bots_dash_stop_and_rise() {
    let often = Range::new(100.0, 100.0);
    let mut calm = runner();
    calm.patterns.clear();
    let mut dashes = calm.clone();
    dashes.dash = Some(Sourced::unsourced(Dash {
        heading: Heading::Ahead,
        way: 500.0,
        time: 0.25,
        pause: often,
        waits: false,
        hits: None,
        up: None,
        kept: None,
    }));
    let end = |bot| {
        *live(bot, &map(&[]), Height::Stopped, 1.0)
            .last()
            .expect("it lives")
    };
    assert!((end(dashes).x - 500.0).abs() < 20.0);
    let mut stops = runner();
    stops.freeze = Some(Sourced::unsourced(Freeze {
        time: Range::new(0.5, 0.5),
        pause: often,
        waits: false,
    }));
    assert!((end(runner()).x - end(stops).x - 500.0).abs() < 20.0);
    let mut boosts = calm;
    boosts.character.movement.gravity = 980.0;
    boosts.boost = Some(Sourced::unsourced(Boost {
        speed: 600.0,
        adds: false,
        along: None,
        in_air: true,
        health: 0.0,
        pause: often,
        delay: Range::default(),
        waits: false,
        beat: None,
    }));
    let places = live(boosts, &map(&[]), Height::Stopped, 1.0);
    let top = places.iter().map(|it| it.z).fold(0.0, f64::max);
    assert!(top > 150.0, "{top}");
}

/// Lets a bot that nothing slows down live for 0.75 s, in which it dashes for the first 0.25 s with 2000 cm/s, and returns where it
/// is then and how high it was. It jumps with 400 cm/s as the dash begins, and falls with 800 cm/s².
fn dashed(up: Option<f64>, kept: Option<f64>) -> [f64; 2] {
    let often = Range::new(100.0, 100.0);
    let mut bot = runner();
    bot.patterns.clear();
    let movement = &mut bot.character.movement;
    (movement.gravity, movement.speed) = (800.0, 0.0);
    (movement.acceleration, movement.friction) = (0.0, 0.0);
    bot.dash = Some(Sourced::unsourced(Dash {
        heading: Heading::Ahead,
        way: 500.0,
        time: 0.25,
        pause: often,
        waits: false,
        hits: None,
        up,
        kept,
    }));
    bot.boost = Some(Sourced::unsourced(Boost {
        speed: 400.0,
        adds: false,
        along: None,
        in_air: true,
        health: 0.0,
        pause: often,
        delay: Range::default(),
        waits: false,
        beat: None,
    }));
    let places = live(bot, &map(&[]), Height::Stopped, 0.75);
    let top = places.iter().map(|it| it.z).fold(f64::MIN, f64::max);
    [places[places.len() - 1].x, top - places[0].z]
}

/// A dash leaves the part of all its speed that it says, and the bot only falls meanwhile if the ability does not take its
/// gravity away (KovaaKs, 0x14103e180 and 0x14103e310).
#[test]
fn dashes_leave_a_part_of_their_speed() {
    for kept in [0.0, 0.1, 0.5, 1.0] {
        let [level, _] = dashed(Some(0.0), Some(kept));
        let expected = 500.0 + 2000.0 * kept * 0.5;
        assert!((level - expected).abs() < 40.0, "{kept}: {level}");
    }
}

/// A bot rises evenly during a dash without gravity.
#[test]
fn dashes_can_take_gravity_away() {
    for (up, expected) in [(Some(0.0), 0.0), (Some(400.0), 100.0), (None, 75.0)] {
        let [_, top] = dashed(up, Some(0.0));
        assert!((top - expected).abs() < 8.0, "{up:?}: {top}");
    }
}

/// A blink of Aimbeast only sets the place of a bot, so gravity goes on changing its speed up (docs/porting-followup.md,
/// C-031). It jumps with 400 cm/s a frame before the blink, and only rises again with what is left of that after 0.25 s.
#[test]
fn bots_go_on_falling_inside_of_blinks() {
    let [_, top] = dashed(Some(0.0), None);
    let left = 400.0 - 800.0 * (0.25 + PHYSICS.clock.frame);
    assert!((top - left * left / 1600.0).abs() < 0.01, "{top}");
}

/// Returns how far from the player a bot is after a second, and after another one in which it was hurt.
fn kept(finds_late: bool, distance: Range) -> [f64; 2] {
    let mut bot = runner();
    bot.finds_late = finds_late;
    let pattern = &mut bot.patterns[0].value;
    (pattern.sideways, pattern.forward) = (None, None);
    pattern.distance = Some(distance);
    let kind = BotKind {
        name: "Bot".to_owned(),
        weight: 1.0,
        places: Vec::new(),
        profile: Some(Sourced::unsourced(bot)),
    };
    let map = map(&[]);
    let obstacles = Obstacles::of(&map);
    let role = Role::new(&kind, &[], &map, &obstacles).expect("there is a place for it");
    let manners = |_: &Bot, _: Option<&Pattern>| Manner {
        growth: None,
        acts: Arc::default(),
        glider: None,
        hops: None,
        is_raised: false,
        turns: Turning::pair(None, 1000.0),
        height: Height::Stopped,
        wings: None,
        legs: None,
        bursts: None,
        sweep: None,
    };
    let mut actor = Actor::new(&role, 1, &manners, true, None);
    let mut second = |from: usize| {
        for frame in from * 60..(from + 1) * 60 {
            actor.step(frame as f64 * PHYSICS.clock.frame);
        }
        let away = actor.away();
        actor.hit(0.0, from as f64 + 1.0);
        away
    };
    [0, 1].map(&mut second)
}

/// A bot that only finds the player once it is hurt keeps no distance before that.
#[test]
fn bots_that_find_the_player_late_keep_no_distance() {
    let [lost, found] = kept(true, Range::new(100.0, 200.0));
    assert!(lost > 200.0 && found < lost - 100.0, "{lost} {found}");
}

/// Returns how far ahead a bot is after a second that has not found the player, with a distance to another one of its team that is
/// 1000 cm away from it. A shot without damage hits it before, if it has to.
fn followed(distance: Range, has_mate: bool, is_hit: bool) -> f64 {
    let mut bot = runner();
    bot.finds_late = true;
    let pattern = &mut bot.patterns[0].value;
    (pattern.sideways, pattern.forward) = (None, None);
    pattern.mate_distance = Some(distance);
    let kind = BotKind {
        name: "Bot".to_owned(),
        weight: 1.0,
        places: Vec::new(),
        profile: Some(Sourced::unsourced(bot)),
    };
    let map = map(&[]);
    let obstacles = Obstacles::of(&map);
    let role = Role::new(&kind, &[], &map, &obstacles).expect("there is a place for it");
    let manners = |_: &Bot, _: Option<&Pattern>| Manner {
        growth: None,
        acts: Arc::default(),
        glider: None,
        hops: None,
        is_raised: false,
        turns: Turning::pair(None, 1000.0),
        height: Height::Stopped,
        wings: None,
        legs: None,
        bursts: None,
        sweep: None,
    };
    let mut actor = Actor::new(&role, 1, &manners, true, None);
    let first = actor.away();
    if is_hit {
        actor.hit(0.0, 0.0);
    }
    for frame in 0..60 {
        let mate = actor.middle() + Point::new(0.0, 0.0, 1000.0);
        actor.keep_to(has_mate.then_some(mate));
        actor.step(frame as f64 * PHYSICS.clock.frame);
    }
    first - actor.away()
}

/// A bot that has not found the player goes ahead if another one of its team is farther away than its longest distance, and back
/// if that is closer than the shortest one, which comes first (`FUN_1410391e0` of KovaaKs 3.9.16). A hit that would kill it changes
/// nothing about that.
#[test]
fn lost_bots_keep_their_distance_to_others_of_their_team() {
    let [near, far] = [Range::new(0.0, 500.0), Range::new(1e5, 1e5)];
    for is_hit in [false, true] {
        assert!(followed(near, true, is_hit) > 100.0);
        assert!(followed(far, true, is_hit) < -100.0);
        assert!(followed(Range::new(500.0, 2000.0), true, is_hit).abs() < 1.0);
        assert!(followed(near, false, is_hit).abs() < 1.0);
    }
}

/// A bot whose shortest distance is longer than its longest one goes back while it is between them.
#[test]
fn shortest_distances_come_first() {
    let [first, then] = kept(
        false,
        Range {
            min: 9e4,
            max: 10.0,
        },
    );
    assert!(then > first + 100.0, "{first} {then}");
}

/// Returns how far from the player a bot is in each frame of 20 s that sweeps through its distance.
fn sweeping(chance: f64) -> Vec<f64> {
    let mut bot = runner();
    let movement = &mut bot.character.movement;
    (movement.gravity, movement.braking_friction) = (1.0, 10.0);
    let ends = Range::new(1500.0, 2000.0);
    let pattern = &mut bot.patterns[0].value;
    pattern.distance = Some(ends);
    let sweep = Sweep {
        ends,
        chance,
        pause: Range::new(1.0, 1.0),
        rests: None,
        delay: 0.0,
    };
    let sweep = pattern.forward.map(|swing| (sweep, swing));
    let kind = BotKind {
        name: "Bot".to_owned(),
        weight: 1.0,
        places: Vec::new(),
        profile: Some(Sourced::unsourced(bot)),
    };
    let map = map(&[]);
    let obstacles = Obstacles::of(&map);
    let role = Role::new(&kind, &[], &map, &obstacles).expect("there is a place for it");
    let manners = |_: &Bot, _: Option<&Pattern>| Manner {
        growth: None,
        acts: Arc::default(),
        glider: None,
        hops: None,
        is_raised: false,
        turns: Turning::pair(None, 1000.0),
        height: Height::Stopped,
        wings: None,
        legs: None,
        bursts: None,
        sweep,
    };
    let mut actor = Actor::new(&role, 1, &manners, false, None);
    let frames = 0..(20.0 / PHYSICS.clock.frame) as usize;
    let away = frames.map(|frame| {
        actor.step(frame as f64 * PHYSICS.clock.frame);
        actor.away()
    });
    away.collect()
}

/// A bot that sweeps moves from one end of its distance to the other, although its own times are much longer.
/// It may pause before it turns around.
#[test]
fn bots_sweep_through_their_distance() {
    let is_still = |away: &[f64]| (away[0] - away[1]).abs() < 0.1;
    let [free, paused] = [0.0, 1.0].map(sweeping);
    for away in [&free, &paused] {
        let after = &away[(2.0 / PHYSICS.clock.frame) as usize..];
        let nearest = after.iter().copied().fold(f64::INFINITY, f64::min);
        let farthest = after.iter().copied().fold(0.0, f64::max);
        assert!((1350.0..1500.0).contains(&nearest), "{nearest}");
        assert!((2000.0..2150.0).contains(&farthest), "{farthest}");
    }
    let still = |away: &[f64]| away.windows(2).filter(|pair| is_still(pair)).count();
    assert!(still(&free) < 60, "{}", still(&free));
    assert!(
        still(&paused) as f64 * PHYSICS.clock.frame > 8.0,
        "{}",
        still(&paused)
    );
}

/// Returns something that a bot does at each end of a timer, or when something else happens.
fn act(cue: Cue, deed: Deed) -> Arc<[Act]> {
    let chance = 1.0;
    Arc::new([Act { cue, chance, deed }])
}

/// Returns a range with one value.
fn always(value: f64) -> Range {
    Range::new(value, value)
}

/// Returns a bot that goes to its left and its right by turns, one second each, and falls.
fn strafer() -> Bot {
    let mut bot = runner();
    bot.character.movement.speed = 300.0;
    bot.character.movement.gravity = 980.0;
    bot.character.movement.braking_friction = 8.0;
    bot.character.movement.braking_deceleration = 2000.0;
    let pattern = &mut bot.patterns[0].value;
    pattern.sideways = Some(Swing {
        there: always(1.0),
        back: always(1.0),
        ..Swing::default()
    });
    pattern.first.sideways = pattern.first.forward.take();
    pattern.forward = None;
    bot
}

/// Returns how fast such a bot goes to the side after each frame of three seconds, if it does something by itself.
fn sideways(cue: Cue, deed: Deed) -> Vec<f64> {
    let change = |manner: &mut Manner<Turning>| manner.acts = act(cue, deed);
    observe(strafer(), &map(&[]), change, 3.0, |actor| {
        actor.run.body.speed[1]
    })
}

/// Returns the speeds at some moments, in whole tens.
fn at<const N: usize>(speeds: &[f64], times: [f64; N]) -> [f64; N] {
    times.map(|time| (speeds[(time / PHYSICS.clock.frame).round() as usize] / 10.0).round() * 10.0)
}

/// A bot can stop, and change its speed.
#[test]
fn bots_change_their_speed_by_themselves() {
    let stops = sideways(Cue::Timer(always(1.5)), Deed::Stop(always(0.3)));
    let [before, stopped, after] = at(&stops, [1.4, 1.7, 1.95]);
    assert_eq!(stopped, 0.0);
    assert_eq!((before.abs(), after), (300.0, before));
    let slows = sideways(Cue::Timer(always(1.5)), Deed::Pace(always(0.5)));
    let [before, after] = at(&slows, [1.4, 1.9]);
    assert_eq!(after, before / 2.0);
}

/// A bot can turn around by itself, with a new time for its new direction. If it does that when it changes its direction, it
/// stays with the old one.
#[test]
fn bots_turn_around_by_themselves() {
    let usual = sideways(Cue::Hit, Deed::Turn(Axis::Aside));
    let turned = sideways(Cue::Timer(always(1.5)), Deed::Turn(Axis::Aside));
    let times = [0.9, 1.4, 1.9, 2.4];
    let ways = |speeds: &[f64]| at(speeds, times).map(f64::signum);
    let [first, ..] = ways(&usual);
    assert_eq!(ways(&usual), [first, -first, -first, first]);
    assert_eq!(ways(&turned), [first, -first, first, first]);
    let kept = sideways(Cue::Aside, Deed::Turn(Axis::Aside));
    assert_eq!(ways(&kept), [first; 4]);
}

/// Something that wants a bot to turn around in each moment only lets it do so again after a pause for each direction.
#[test]
fn bots_do_not_turn_around_in_each_moment() {
    let speeds = sideways(Cue::Timer(always(0.001)), Deed::Turn(Axis::Aside));
    let is_new = |pair: &&[f64]| pair[0].signum() != pair[1].signum();
    let count = speeds.windows(2).filter(is_new).count() as f64;
    let time = speeds.len() as f64 * PHYSICS.clock.frame;
    assert!(count <= 2.0 * time / SIMULATION.zones_acts.turn_pause);
    assert!(count > 1.0, "{count}");
}

/// A bot that is pushed up falls down again. Without gravity, it goes on until the ceiling, and a push down brings it back to
/// the floor.
#[test]
fn pushed_bots_fall_or_go_on() {
    let height = |gravity, speed: f64| {
        let mut bot = strafer();
        bot.character.movement.gravity = gravity;
        let push = Deed::Push {
            speed: always(speed),
            in_air: true,
            room: 0.0,
        };
        let change = |manner: &mut Manner<Turning>| manner.acts = act(Cue::Spawn, push);
        let places = observe(bot, &map(&[]), change, 2.0, |actor| actor.middle().z);
        places[places.len() - 1]
    };
    assert!((height(980.0, 300.0) - 50.0).abs() < 1.0);
    let free = height(0.0, 300.0);
    assert!((free - 650.0).abs() < 10.0, "{free}");
    assert!((height(0.0, -300.0) - 50.0).abs() < 1.0);
}

/// Returns when a bot that tries to jump after a second leaves the ground, if something pushes it all the time.
fn first_jump(pause: f64, speed: f64) -> Option<f64> {
    let push = Deed::Push {
        speed: always(speed),
        in_air: true,
        room: 0.0,
    };
    let change = |manner: &mut Manner<Turning>| {
        manner.acts = act(Cue::Timer(always(pause)), push);
        manner.hops = Some(Hops {
            pause: always(1.0),
            air_pause: always(1.0),
            chance: 1.0,
            speed: 400.0,
            most: 1,
            room: f64::NEG_INFINITY,
            restarts: true,
        });
    };
    let heights = observe(strafer(), &map(&[]), change, 2.5, |actor| actor.middle().z);
    let frame = heights.iter().position(|height| *height > 60.0)?;
    Some(frame as f64 * PHYSICS.clock.frame)
}

/// A push down on the ground counts as a landing, so the bot waits for its next jump anew.
#[test]
fn pushes_down_on_the_ground_are_landings() {
    let usual = first_jump(100.0, -50.0).expect("it jumps");
    assert!((1.0..1.1).contains(&usual), "{usual}");
    assert_eq!(first_jump(0.8, -50.0), None);
}

/// The body of a raised target stands on the ground, and only the target flies. Its distance to the player is that of the
/// body.
#[test]
fn only_the_targets_of_raised_bots_fly() {
    let mut map = map(&[]);
    map.spawn_groups[0].areas[0].position.z = 450.0;
    let change = |manner: &mut Manner<Turning>| {
        manner.is_raised = true;
        manner.acts = act(Cue::Timer(always(1.0)), Deed::Glide(always(200.0)));
        manner.glider = Some(Glider {
            speed: Some(400.0),
            shortest: 0.0,
            ends: [1.0; 2],
            is_whole: false,
            ranges: [0.0; 2],
        });
    };
    let places = observe(strafer(), &map, change, 1.9, |actor| {
        (
            actor.middle().z,
            actor.run.middle().z,
            actor.run.climb.stands,
        )
    });
    let (last, bodies) = (places[places.len() - 1].0, &places);
    assert!((places[30].0 - 450.0).abs() < 1.0, "{}", places[30].0);
    assert!((last - 650.0).abs() < 1.0, "{last}");
    assert!(bodies.iter().all(|it| (it.1 - 50.0).abs() < 1.0 && it.2));
}

/// Rules of a target that sinks for good.
static SINKING: LazyLock<Flying> = LazyLock::new(|| {
    let rules = json!({
        "inputs": ["frame", "height", "floor.height", "ceiling.height", "lift", "asked", "up.mark", "down.mark"],
        "values": { "fast": 300.0 },
        "state": { "direction": 0.0, "drain": 0.0, "place": 0.0 },
        "tells": ["turned"],
        "rules": { "begin": [], "frame": ["place = height - fast * frame"], "send": [] }
    });
    from_value(rules).expect("they are right")
});

/// Rules of a target that rises for good and takes its part of the speed.
static RISING: LazyLock<Flying> = LazyLock::new(|| {
    let rules = json!({
        "inputs": ["frame", "height", "floor.height", "ceiling.height", "lift", "asked", "up.mark", "down.mark"],
        "values": { "fast": 300.0 },
        "state": { "direction": 0.0, "place": 0.0, "drain": 0.0 },
        "tells": ["turned"],
        "rules": { "begin": [], "frame": ["place = height + fast * frame", "drain = fast"], "send": [] }
    });
    from_value(rules).expect("they are right")
});

/// A bot with a speed of 500 cm/s that flies up at 300 cm/s has `sqrt(500² - 300²)` left on the level, in each frame of a run
/// (`Update Movement Speed` 27 to 1739 of Aimbeast).
#[test]
fn flights_slow_the_way_on_the_level() {
    let mut bot = runner();
    bot.character.movement.speed = 500.0;
    bot.character.movement.gravity = 0.0;
    let change = |manner: &mut Manner<Turning>| {
        manner.wings = Some(Arc::new(RISING.wings(&[])));
    };
    let places = observe(bot, &map(&[]), change, 3.0, |actor| actor.middle().x);
    let at = |time: f64| places[(time / PHYSICS.clock.frame).round() as usize];
    let speed = at(2.0) - at(1.0);
    assert!((speed - 400.0).abs() < 1.0, "{speed}");
}

/// Only the target flies by rules. The body stays where it is, so not even the floor stops the target.
#[test]
fn bodies_stay_behind_flying_targets() {
    let mut map = map(&[]);
    map.spawn_groups[0].areas[0].position.z = 450.0;
    let change = |manner: &mut Manner<Turning>| {
        manner.wings = Some(Arc::new(SINKING.wings(&[])));
    };
    let places = observe(strafer(), &map, change, 1.9, |actor| {
        (actor.middle().z, actor.run.middle().z)
    });
    let last = places[places.len() - 1].0;
    assert!((last + 120.0).abs() < 10.0, "{last}");
    let first = places[0].1;
    assert!((first - 450.0).abs() < 1.0, "{first}");
    assert!(places.iter().all(|it| it.1 == first));
}

/// A bot that is pushed up against a ceiling notices that once, and what it does then takes it down again.
#[test]
fn bots_notice_a_ceiling() {
    let speeds = |cue| {
        let mut bot = strafer();
        bot.character.movement.gravity = 0.0;
        let push = |speed| Deed::Push {
            speed: always(speed),
            in_air: true,
            room: 0.0,
        };
        let act = |cue, speed| Act {
            cue,
            chance: 1.0,
            deed: push(speed),
        };
        let acts: Arc<[Act]> = Arc::new([act(Cue::Spawn, 1000.0), act(cue, -200.0)]);
        let ceiling = Solid {
            shape: Shape::Box,
            position: Point::new(0.0, 0.0, 700.0),
            rotation: Rotation::default(),
            size: Point::new(9000.0, 9000.0, 200.0),
            surface: Surface::Wall,
        };
        let mut map = map(&[]);
        map.solids.push(ceiling);
        let change = |manner: &mut Manner<Turning>| manner.acts = Arc::clone(&acts);
        let heights = observe(bot, &map, change, 1.5, |actor| actor.middle().z);
        (
            heights.iter().copied().fold(0.0, f64::max),
            heights[heights.len() - 1],
        )
    };
    let (highest, last) = speeds(Cue::Land);
    assert!(highest < 600.0 && last == highest, "{highest} {last}");
    let (same, last) = speeds(Cue::Touch);
    assert!(same == highest && last < highest - 150.0, "{same} {last}");
}

/// A bot that is pushed down on the floor lands again in the next frame of its game, and each of its acts answers each of
/// these landings, also those after the one that pushes it. So a stop that is shorter than such a frame never ends here.
#[test]
fn acts_answer_each_landing() {
    let down = Deed::Push {
        speed: always(-100.0),
        in_air: true,
        room: 0.0,
    };
    let stop = Deed::Stop(always(glide::frame() / 2.0));
    let acts = [(Cue::Spawn, down), (Cue::Land, down), (Cue::Land, stop)];
    let acts: Arc<[Act]> = Arc::new(acts.map(|(cue, deed)| Act {
        cue,
        chance: 1.0,
        deed,
    }));
    let change = |manner: &mut Manner<Turning>| manner.acts = Arc::clone(&acts);
    let paces = observe(strafer(), &map(&[]), change, 0.5, |actor| actor.acts.pace);
    assert!(paces[1..].iter().all(|pace| *pace == 0.0), "{paces:?}");
}

/// Rules of a bot that walks ahead until it is close to the player, and back from then on.
static WALKING: LazyLock<Walking> = LazyLock::new(|| {
    let names = [
        "frame",
        "mark",
        "is_blind",
        "keeps_distance",
        "player.way",
        "left.way",
        "right.way",
        "ahead.way",
        "back.way",
        "steer.sides",
        "steer.ends",
        "limit",
    ];
    let inputs = [&names[..], &PROFILE[..]].concat();
    let rules = json!({
        "early": 1e-6,
        "inputs": inputs,
        "values": {},
        "state": {
            "sides": 0.0, "ends": 0.0,
            "left.is_close": 0.0, "right.is_close": 0.0, "ahead.is_close": 0.0, "back.is_close": 0.0
        },
        "rules": {
            "begin": ["ends = 1"],
            "frame": [{ "if": "player.way < limit", "then": ["ends = -1"] }],
            "turn": [], "change": [], "switch_sides": [], "switch_ends": ["ends = 0 - ends"], "steer": []
        }
    });
    from_value(rules).expect("they are right")
});

/// A bot answers a change of its direction at once. So if it turns around as it jumps, it still stands then, and the event of the
/// change lets it jump with another speed.
#[test]
fn bots_answer_a_change_at_once() {
    let act = |cue, deed| Act {
        cue,
        chance: 1.0,
        deed,
    };
    let push = Deed::Push {
        speed: always(900.0),
        in_air: false,
        room: 0.0,
    };
    let acts: Arc<[Act]> = Arc::new([
        act(Cue::Jump, Deed::Turn(Axis::Along)),
        act(Cue::Along, push),
    ]);
    let change = |manner: &mut Manner<Turning>| {
        manner.acts = Arc::clone(&acts);
        manner.legs = Some(Arc::new(WALKING.legs(&[("limit", 0.0)])));
        manner.hops = Some(Hops {
            pause: always(0.5),
            air_pause: always(0.5),
            chance: 1.0,
            speed: 300.0,
            most: 1,
            room: f64::NEG_INFINITY,
            restarts: true,
        });
    };
    let speeds = observe(strafer(), &map(&[]), change, 1.0, |actor| {
        (actor.leads(0.0)[1], actor.run.climb.speed)
    });
    let highest = speeds.iter().map(|(_, speed)| *speed).fold(0.0, f64::max);
    assert!(speeds[0].0 > 0.0 && speeds.iter().any(|(ahead, _)| *ahead < 0.0));
    assert!((850.0..=900.0).contains(&highest), "{highest}");
}

/// A bot looks from where its body is at that moment, so it turns around in the frame in which it gets too close, and not in the
/// one before.
#[test]
fn bots_look_from_where_they_are() {
    let walk = |limit: f64| {
        let change = move |manner: &mut Manner<Turning>| {
            manner.legs = Some(Arc::new(WALKING.legs(&[("limit", limit)])));
        };
        observe(resting(), &map(&[]), change, 1.0, |actor| {
            (actor.away(), actor.leads(0.0)[1])
        })
    };
    let start = walk(0.0)[0].0;
    for more in 0..10 {
        let limit = start - 100.0 - f64::from(more) / 2.0;
        let places = walk(limit);
        let turn = places.iter().position(|(_, ahead)| *ahead < 0.0);
        let turn = turn.expect("it turns around");
        let [before, after] = [turn - 1, turn].map(|frame| places[frame].0);
        assert!(before >= limit && after < limit, "{before} {limit} {after}");
    }
}

/// Rules of a bot that jumps after half a second and leaps to its right 0.2 s later, or that blinks ahead then, for 0.1 s.
static BURSTING: LazyLock<Bursting> = LazyLock::new(|| {
    let rules = json!({
        "early": 1e-6,
        "inputs": [
            "frame", "sides", "ends", "left.is_close", "right.is_close", "ahead.is_close", "back.is_close",
            "down.mark", "up.mark", "floor.way", "ceiling.way", "aim.up", "trace.part", "trace.way", "blinks"
        ],
        "values": { "aim.ahead": 1.0, "aim.way": 1000.0, "speed.right": 700.0, "speed.up": 600.0 },
        "state": {
            "aim.right": 0.0, "aim.tilt": 0.0, "aim.lift": 0.0, "speed.ahead": 0.0, "steer.sides": 0.0, "steer.ends": 0.0,
            "blink.up": 0.0, "blink.reach": 0.0, "blink.part": 1.0, "start": 1e9
        },
        "tells": ["jump", "leap", "aim", "blink", "move", "arrive", "steer"],
        "rules": {
            "begin": [{ "wait": "0.5", "then": "go_on" }],
            "frame": [
                { "if": "now > start", "then": [
                    "blink.part = min((now - start) / 0.1, 1)",
                    "tell move",
                    { "if": "blink.part >= 1", "then": ["start = 1e9", "tell arrive"] }
                ] },
                "wake go_on leaps"
            ],
            "hit": [],
            "timers": [],
            "go_on": [{ "if": "blinks", "then": ["tell aim"], "else": ["tell jump", { "wait": "0.2", "then": "leaps" }] }],
            "leaps": ["tell leap"],
            "turn": ["blink.up = aim.up"],
            "blink": ["blink.reach = trace.part * trace.way", "start = now", "tell blink"]
        }
    });
    from_value(rules).expect("they are right")
});

/// Returns where such a bot is after each frame, and whether it stands. A wall is 400 cm ahead of it.
fn burst(blinks: bool, cue: Cue) -> Vec<(Point, bool)> {
    let mut map = map(&[]);
    let front = LazyLock::new(|| {
        let still = |_: &mut Manner<Turning>| ();
        observe(resting(), &map, still, 0.1, |actor| {
            (actor.middle(), actor.front()[0])
        })[0]
    });
    let (start, [x, y]) = *front;
    let wall = Solid {
        shape: Shape::Box,
        position: start + Point::new(x, y, 0.0) * 450.0,
        rotation: Rotation::default(),
        size: Point::new(100.0, 100.0, 1000.0),
        surface: Surface::Wall,
    };
    drop(front);
    map.solids.push(wall);
    let change = |manner: &mut Manner<Turning>| {
        let settings = [("blinks", f64::from(u8::from(blinks)))];
        manner.bursts = Some(Arc::new(BURSTING.bursts(&settings, 300.0)));
        manner.acts = act(cue, Deed::Pace(always(0.0)));
    };
    observe(resting(), &map, change, 1.5, |actor| {
        (actor.middle(), actor.run.climb.stands)
    })
}

/// Returns a bot that falls and does not walk.
fn resting() -> Bot {
    let mut bot = strafer();
    bot.patterns[0].value.sideways = None;
    bot.patterns[0].value.first.sideways = None;
    bot
}

/// A bot jumps before it leaps, and then has the whole speed of its leap.
#[test]
fn bots_leap() {
    let places = burst(false, Cue::Hit);
    let place = |time: f64| places[(time / PHYSICS.clock.frame).round() as usize];
    let [(before, stands), (jumped, _), (leapt, _)] = [0.45, 0.65, 0.95].map(place);
    let level = |from: Point, to: Point| (to.x - from.x).hypot(to.y - from.y);
    assert!(stands && jumped.z > before.z + 20.0, "{jumped:?}");
    assert!(level(before, jumped) < 1e-6, "{jumped:?}");
    assert!(leapt.z > jumped.z + 50.0, "{leapt:?}");
    let far = level(before, leapt);
    assert!((150.0..200.0).contains(&far), "{far}");
}

/// A bot blinks until its body meets a wall, stays there, and stands on the floor all the time.
#[test]
fn bots_blink_to_walls() {
    let places = burst(true, Cue::Dash);
    let place = |time: f64| places[(time / PHYSICS.clock.frame).round() as usize].0;
    let start = place(0.4);
    let [half, end, later] = [0.55, 0.65, 1.4].map(|time| (place(time) - start).length());
    let way = 400.0 - resting().character.hitbox.radius;
    assert!((half / way - 0.55).abs() < 0.2, "{half} of {way}");
    assert!((end - way).abs() < 20.0 && end == later, "{end} of {way}");
    assert!(places[10..].iter().all(|(_, stands)| *stands));
}

/// Returns where a bot is after each frame of three seconds. It is hurt after half of them.
fn wake(bot: Bot) -> Vec<f64> {
    let kind = BotKind {
        name: "Bot".to_owned(),
        weight: 1.0,
        places: Vec::new(),
        profile: Some(Sourced::unsourced(bot)),
    };
    let map = map(&[]);
    let obstacles = Obstacles::of(&map);
    let role = Role::new(&kind, &[], &map, &obstacles).expect("there is a place for it");
    let manners = |_: &Bot, _: Option<&Pattern>| Manner {
        growth: None,
        acts: Arc::default(),
        glider: None,
        hops: None,
        is_raised: false,
        turns: Turning::pair(None, 1000.0),
        height: Height::Stopped,
        wings: None,
        legs: None,
        bursts: None,
        sweep: None,
    };
    let mut actor = Actor::new(&role, 1, &manners, true, None);
    let frames = (0..180).map(|frame| {
        let now = frame as f64 * PHYSICS.clock.frame;
        actor.step(now);
        if frame == 90 {
            actor.hit(0.0, now);
        }
        actor.middle().x
    });
    frames.collect()
}

/// The keys of a bot that waits for the first hit go on without any effect, so it then moves like one that never waited, in the
/// middle of a direction (`FUN_1410392f0` of KovaaKs 3.9.16).
#[test]
fn directions_go_on_while_a_bot_waits() {
    let time = Range::new(0.4, 0.4);
    let [awake, waiting] = [false, true].map(|waits| {
        let mut bot = runner();
        bot.waits = waits;
        bot.patterns[0].value.forward = Some(Swing {
            there: time,
            back: time,
            ..Swing::default()
        });
        wake(bot)
    });
    assert!((waiting[90] - waiting[0]).abs() < 1e-9);
    for frame in 95..180 {
        let steps = [&awake, &waiting].map(|path| path[frame] - path[frame - 1]);
        assert!((steps[0] - steps[1]).abs() < 1e-3, "{frame}: {steps:?}");
    }
    assert!((waiting[179] - waiting[90]).abs() > 10.0);
}
