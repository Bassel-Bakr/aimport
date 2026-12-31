//! Tests for bots in their rooms.

use super::*;
use crate::samples::{RATES, TIMES, customs, due, map, runner};
use crate::stage::customs::Customs;
use crate::stage::{Living, Stage};
use crate::zones::acts::{Axis, Deed};
use crate::zones::bursts::Bursting;
use crate::zones::doors::Doors;
use crate::zones::gait::{Build, Gait, Leftover, Low, Markers, Profiles};
use crate::zones::glide::Curve;
use crate::zones::growth::End;
use crate::zones::hops::Hops;
use crate::zones::legs::Walking;
use crate::zones::tries::{Tries, Trying};
use crate::zones::wings::Flying;
use constants::Numbers;
use contracts::scenario::Sourced;
use contracts::scenario::map::Map;
use contracts::scenario::profiles::{
    Boost, Crouching, Dash, Draws, Flight, Freeze, Half, Head, Held, Jumps, Leg, Lowering, Renewal,
    Start, Swing, WallTurn,
};
use contracts::scenario::{BotKind, Bots};
use geometry::maths::Maths;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::Rotation;
use physics::PHYSICS;
use physics::easing::Following;
use physics::obstacles::Obstacles;
use physics::walls::Turning;
use serde_json::{Value, from_value};
use std::sync::LazyLock;

mod begins;
mod blinks;
mod traps;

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
/// picture, until it dies.
fn observe<T>(
    bot: Bot,
    map: &Map,
    change: impl Fn(&mut Manner<Turning>),
    time: f64,
    look: impl Fn(&Actor<Turning>) -> T,
) -> Vec<T> {
    let mut manner = calm(Turning::pair(None, 0.0));
    change(&mut manner);
    let count = (PHYSICS.clock.frame / manner.beat).round() as usize;
    let all = each_frame(bot, map, change, time, look);
    all.into_iter().skip(count - 1).step_by(count).collect()
}

/// Does the same, and returns what is to see after each frame of its game, of which several can be in one picture.
fn each_frame<T>(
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
        let walls = pattern.and_then(|it| it.walls);
        let mut manner = calm(Turning::pair(walls, bot.character.movement.speed));
        change(&mut manner);
        manner
    };
    let mut actor = Actor::new(&role, 1, &manners, true, None);
    let beat = actor.beat();
    let mut places = Vec::new();
    for frame in 0..(time / beat).round() as usize {
        if actor.live(frame as f64 * beat) {
            break;
        }
        places.push(look(&actor));
    }
    places
}

/// Returns how high the middle of a bot is that stands on a floor at 0, if its lower end is so far below that. It goes to the middle of the heights above the floor at which
/// the engine lets it walk (0x1443ea050 and 0x1443ea054 in KovaaKs).
fn standing(half: f64) -> f64 {
    let [least, most] = PHYSICS.walking.above_floor;
    half + (least + most) / 2.0
}

/// Returns how a bot behaves in the model of the conversions that turns around at walls by these rules, and does nothing else by itself.
fn calm(turns: [Turning; 2]) -> Manner<Turning> {
    Manner {
        turns,
        height: Height::Stopped,
        wings: None,
        legs: None,
        bursts: None,
        beat: PHYSICS.clock.frame,
        sweep: None,
        growth: None,
        acts: Arc::default(),
        glider: None,
        hops: None,
        is_raised: false,
        gait: None,
    }
}

/// The numbers that Aimbeast gives to each of its bots.
static BEAST: LazyLock<Value> = LazyLock::new(|| constants::read("aimbeast"));

/// The rules by which bots of Aimbeast stop, crouch and jump by looping timers.
static TRIES: Numbers<Trying> = Numbers::new("aimbeast/tries");

/// Returns how a ball of Aimbeast moves that does nothing by itself, with a usual size.
pub(crate) fn gait() -> Gait {
    let [gaits, bodies] = ["play_gaits", "common_bodies"].map(|name| &BEAST[name]);
    let of = |part: &Value, name: &str| part[name].as_f64().expect("it is a number");
    let number = |name| of(gaits, name);
    Gait {
        markers: Markers {
            way: number("marker"),
            parts: [1.0; 2],
            first: number("first"),
            frames: number("frames"),
            keeps_direction: false,
            beyond: number("beyond"),
            still: number("still").to_radians().tangent(),
            eyes: number("eyes"),
            near: number("near"),
            tall: number("tall"),
            nothing: number("nothing"),
        },
        brake: None,
        tries: TRIES.tries(&[]),
        squat: Low {
            parts: Some([1.0; 2]),
            own: [None; 2],
            time: of(&BEAST["crouch_read"], "time"),
        },
        jump: 0.0,
        room: f64::NEG_INFINITY,
        jumps: 1,
        shrinking: None,
        build: Build {
            wide: always(1.0),
            round: 1.0,
            ..Build::default()
        },
        haste: 1.0,
        is_flat: false,
        takes: None,
        profiles: Profiles::default(),
        is_still: false,
        is_led: false,
        leftover: Leftover {
            draws_from_rest: true,
            cools: false,
            cooldown: Range::default(),
            joins: false,
        },
        guest: ["player_radius", "half_player"].map(|name| of(bodies, name)),
        blank: from_value(gaits["blank"].clone()).expect("it is a body"),
    }
}

/// The rules by which bots of Aimbeast walk.
static WALK: Numbers<Walking> = Numbers::new("aimbeast/walk");

/// Returns how a bot walks with these settings.
fn walk(settings: &[(&str, f64)]) -> Option<Arc<Legs>> {
    Some(Arc::new(WALK.legs(settings)))
}

/// Settings of a bot that walks ahead or back for good, almost surely ahead at first.
const AHEAD: [(&str, f64); 6] = [
    ("ahead.weight", 1.0),
    ("ahead.time.min", 100.0),
    ("ahead.time.max", 100.0),
    ("back.weight", 0.01),
    ("back.time.min", 100.0),
    ("back.time.max", 100.0),
];

/// Settings of a bot that goes to its left and its right by turns, one second each.
const SIDES: [(&str, f64); 8] = [
    ("alternates", 1.0),
    ("sides.is_forced", 1.0),
    ("left.weight", 1.0),
    ("left.time.min", 1.0),
    ("left.time.max", 1.0),
    ("right.weight", 1.0),
    ("right.time.min", 1.0),
    ("right.time.max", 1.0),
];

/// Lets a bot move like one of Aimbeast, in the frames of a run.
fn play(manner: &mut Manner<Turning>) {
    (manner.gait, manner.beat) = (Some(Arc::new(gait())), SIMULATION.play.beat);
}

/// Lets a bot live for some seconds in a map like one of Aimbeast, with a change of how it behaves, and returns what is to see of it after each picture.
fn beast<T>(
    bot: Bot,
    map: &Map,
    change: impl Fn(&mut Manner<Turning>),
    time: f64,
    look: impl Fn(&Actor<Turning>) -> T,
) -> Vec<T> {
    let change = |manner: &mut Manner<Turning>| {
        play(manner);
        change(manner);
    };
    observe(bot, map, change, time, look)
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
    let manners =
        |bot: &Bot, _: Option<&Pattern>| calm(Turning::pair(None, bot.character.movement.speed));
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
    (movement.can_jump, movement.jump_speed) = (true, always(jump_speed));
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
        held_in_air: None,
        speed: 2.0,
        own_speed: 0.0,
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
/// (docs/porting-followup.md, C-066). This one crouches from 1 s to 1.75 s with twice its speed, and gets three times its speed at 1.5 s.
#[test]
fn the_last_change_of_the_speed_counts() {
    let mut bot = strafer();
    bot.character.movement.speed = 200.0;
    let act = Act {
        cue: Cue::Timer(always(1.5)),
        chance: 1.0,
        deed: Deed::Pace(always(3.0)),
        pause: Range::default(),
    };
    let crouches = [
        ("crouches", 1.0),
        ("crouch.timer", 1.0),
        ("crouch.chance", 1.0),
        ("crouch.time.min", 0.75),
        ("crouch.time.max", 0.75),
    ];
    let change = |manner: &mut Manner<Turning>| {
        let usual = gait();
        let squat = Low {
            parts: Some([1.0, 2.0]),
            ..usual.squat
        };
        manner.gait = Some(Arc::new(Gait {
            tries: TRIES.tries(&crouches),
            squat,
            ..usual
        }));
        manner.legs = walk(&AHEAD);
        manner.acts = Arc::new([act]);
    };
    let places = beast(bot, &map(&[]), change, 2.0, |actor| actor.middle().x);
    let at = |time: f64| places[(time / PHYSICS.clock.frame).round() as usize];
    let speeds = [0.5, 1.25, 1.6, 1.85].map(|time| (at(time + 0.1) - at(time)) / 0.1);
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
            held_in_air: None,
            speed: 1.0,
            own_speed: 0.0,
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

/// The head of a capsule with random sizes has one size from the begin of a life on, and another one from the first change of its size on, also if that leaves the size as it is
/// (`LoadBotModel` 2488 and 6957 and `Update Bot Size By Multiplier` 1152 in `AB_M_BOT`). Shots and looks go by it.
#[test]
fn heads_get_another_size_with_the_first_change() {
    let mut bot = resting();
    let radius = 20.0;
    bot.character.hitbox.head = Some(Head {
        radius,
        offset: 5.0 + radius,
    });
    let still = Growth {
        sizes: [1.0; 3],
        times: [100.0; 3],
        end: End::Stays,
    };
    let [first, next] = [None, Some(still)].map(|growth| {
        let change = |manner: &mut Manner<Turning>| {
            let mut gait = gait();
            gait.build.head = Some(Range::new(0.5, 1.5));
            (manner.gait, manner.growth) = (Some(Arc::new(gait)), growth);
        };
        let heads = beast(bot.clone(), &map(&[]), change, 0.5, |actor| {
            let head = actor.target().1.head.expect("it has one");
            assert!((head.offset - head.radius - 5.0).abs() < 1e-9, "{head:?}");
            assert!((actor.marks().sizes[1] - 2.0 * head.radius).abs() < 1e-9);
            head.radius / radius
        });
        assert!(heads.iter().all(|head| *head == heads[0]), "{heads:?}");
        assert!((0.5..=1.5).contains(&heads[0]) && heads[0] != 1.0);
        heads[0]
    });
    assert_ne!(first, next);
}

/// A bot that crouches on the ground gets lower with its feet in place. One that grows does so around its middle, but its body gets out of the floor each time that it moves.
#[test]
fn bots_change_their_size() {
    let grown = Growth {
        sizes: [2.0, 3.0, 3.0],
        times: [1.0, 100.0, 1.0],
        end: End::Stays,
    };
    let change = |manner: &mut Manner<Turning>| manner.growth = Some(grown);
    let sizes = beast(resting(), &map(&[]), change, 2.0, |actor| actor.seen());
    let (middle, size) = sizes[(0.5 / PHYSICS.clock.frame) as usize];
    assert!(
        (size[0] - 2.5).abs() < 0.03 && size[0] == size[1],
        "{size:?}"
    );
    let [least, most] = PHYSICS.walking.above_floor;
    let gap = middle.z - 50.0 * size[1];
    assert!((least..=most).contains(&gap), "{gap}");
    let mut bot = runner();
    bot.character.movement.gravity = 980.0;
    bot.patterns[0].value.crouching = Some(Crouching {
        interval: Range::new(9.0, 9.0),
        held: Held::ByChance(1.0),
        held_in_air: None,
        speed: 1.0,
        own_speed: 0.0,
        acceleration: 1.0,
        height: 0.5,
        lowering: Lowering::default(),
    });
    let sizes = watch(bot, &map(&[]), (Height::Stopped, None), 2.0, |actor| {
        actor.seen()
    });
    let (middle, size) = sizes[60];
    assert_eq!(size, [1.0, 0.5]);
    assert!((middle.z - standing(25.0)).abs() < 1.0, "{middle:?}");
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
        held_in_air: None,
        speed: 0.5,
        own_speed: 0.0,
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
    let (sin, cos) = angle.to_radians().sine_cosine();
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
        braking: Following {
            share: 0.0,
            close: 0.0,
        },
        clearances: [600.0, 0.0],
        grounded: false,
        jump: None,
        control: None,
    };
    for waits in [false, true] {
        bot.waits = waits;
        let lowest = |height| {
            let change = |manner: &mut Manner<Turning>| manner.height = height;
            let heights = beast(bot.clone(), &room, change, 6.0, |actor| actor.middle().z);
            heights.into_iter().fold(f64::INFINITY, f64::min)
        };
        assert!((lowest(Height::Stopped) - standing(50.0)).abs() < 1.0);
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
        assert!(end.x.hypotenuse(end.y) < 1.0, "{end:?}");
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
        trip: None,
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

/// Returns how far from the player a bot is that keeps a distance, after one second and after two.
fn kept(distance: Range) -> [f64; 2] {
    let mut bot = runner();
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
    let manners = |_: &Bot, _: Option<&Pattern>| calm(Turning::pair(None, 1000.0));
    let mut actor = Actor::new(&role, 1, &manners, true, None);
    let mut second = |from: usize| {
        for frame in from * 60..(from + 1) * 60 {
            actor.step(frame as f64 * PHYSICS.clock.frame);
        }
        actor.away()
    };
    [0, 1].map(&mut second)
}

/// A bot whose shortest distance is longer than its longest one goes back while it is between them.
#[test]
fn shortest_distances_come_first() {
    let [first, then] = kept(Range {
        min: 9e4,
        max: 10.0,
    });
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
        sweep,
        ..calm(Turning::pair(None, 1000.0))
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
    Arc::new([Act {
        cue,
        chance,
        deed,
        pause: Range::default(),
    }])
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
    let change = |manner: &mut Manner<Turning>| {
        manner.legs = walk(&SIDES);
        manner.acts = act(cue, deed);
    };
    beast(strafer(), &map(&[]), change, 3.0, |actor| {
        actor.run.speed().y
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
        let places = beast(bot, &map(&[]), change, 2.0, |actor| actor.middle().z);
        places[places.len() - 1]
    };
    assert!((height(980.0, 300.0) - standing(50.0)).abs() < 1.0);
    let free = height(0.0, 300.0);
    assert!((free - 650.0).abs() < 10.0, "{free}");
    assert!((height(0.0, -300.0) - standing(50.0)).abs() < 1.0);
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
    let heights = beast(strafer(), &map(&[]), change, 2.5, |actor| actor.middle().z);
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
            curve: None,
            is_whole: false,
            ranges: [0.0; 2],
            shares: [f64::INFINITY; 2],
            turns: true,
        });
    };
    let places = beast(strafer(), &map, change, 1.9, |actor| {
        (
            actor.middle().z,
            actor.run.middle().z,
            actor.run.climb.stands,
        )
    });
    let (last, bodies) = (places[places.len() - 1].0, &places);
    let start = 400.0 + standing(50.0);
    assert!((places[30].0 - start).abs() < 1.0, "{}", places[30].0);
    assert!((last - start - 200.0).abs() < 1.0, "{last}");
    assert!(
        bodies
            .iter()
            .all(|it| (it.1 - standing(50.0)).abs() < 1.0 && it.2)
    );
}

/// The rules by which bots of Aimbeast fly.
static FLIGHT: Numbers<Flying> = Numbers::new("aimbeast/flight");

/// Returns how a target flies in one direction for good with 300 cm/s, which it reaches at once, after the delay of 0.15 s before its first choice. It may have another
/// setting too.
fn flight(direction: &str, setting: &str) -> Option<Arc<Wings>> {
    let parts = [
        ("weight", 1.0),
        ("time.min", 100.0),
        ("time.max", 100.0),
        ("speed.min", 300.0),
        ("acceleration", 1e6),
    ];
    let own = parts.map(|(part, value)| (format!("{direction}.{part}"), value));
    let own = own.iter().map(|(name, value)| (name.as_str(), *value));
    let all: Vec<_> = own.chain([("is_scaled", 1.0), (setting, 1.0)]).collect();
    Some(Arc::new(FLIGHT.wings(&all)))
}

/// A bot with a speed of 500 cm/s that flies up at 300 cm/s has `sqrt(500² - 300²)` left on the level, in each frame of a run
/// (`Update Movement Speed` 27 to 1739 of Aimbeast).
#[test]
fn flights_slow_the_way_on_the_level() {
    let mut bot = runner();
    bot.character.movement.speed = 500.0;
    bot.character.movement.gravity = 0.0;
    let change = |manner: &mut Manner<Turning>| {
        manner.wings = flight("up", "normalizes");
    };
    let places = beast(bot, &map(&[]), change, 3.0, |actor| actor.middle().x);
    let at = |time: f64| places[(time / PHYSICS.clock.frame).round() as usize];
    let speed = at(2.0) - at(1.0);
    assert!((speed - 400.0).abs() < 1.0, "{speed}");
}

/// A flight comes before the movement of the same frame, so what it takes of the whole speed is already missing in that (`FlyUp/Down_TL__UpdateFunc` 78569 in `AB_M_BOT`, 0x142bf2720).
#[test]
fn flights_come_before_the_movement() {
    let mut bot = strafer();
    bot.character.movement.speed = 500.0;
    let change = |manner: &mut Manner<Turning>| {
        let settings = [
            ("up.weight", 1.0),
            ("up.time.min", 100.0),
            ("up.time.max", 100.0),
            ("up.speed.min", 300.0),
            ("up.acceleration", 500.0),
            ("is_scaled", 1.0),
            ("is_blind", 1.0),
            ("normalizes", 1.0),
        ];
        manner.wings = Some(Arc::new(FLIGHT.wings(&settings)));
        manner.legs = walk(&AHEAD);
    };
    let rate = 240.0;
    let frames = staged((bot, &map(&[])), rate, change, |stage, begin| {
        let frames = (0..120).map(|frame| {
            let now = begin + f64::from(frame) / rate;
            stage.open(now + 1.0 / rate);
            let place = |stage: &Stage<Turning>| {
                let actor = &stage.slots[0].bot.as_ref().expect("it lives").actor;
                (actor.run.middle(), actor.movement.speed)
            };
            let (from, _) = place(stage);
            stage.grow(now);
            stage.step(now, None, &mut ());
            stage.fill(now + 1.0 / rate, &mut ());
            let (to, whole) = place(stage);
            ((to - from).length() * rate, whole)
        });
        frames.collect::<Vec<_>>()
    });
    for (frame, (speed, whole)) in frames.iter().enumerate().skip(110) {
        assert!(*whole < 480.0, "{frame}: {whole}");
        assert!((speed - whole).abs() < 0.1, "{frame}: {speed} {whole}");
    }
}

/// Lets an event give a bot's flight a direction as it is hit, and another one turn the bot to the other side as something happens. Returns after which time it chooses a side anew then,
/// if a new direction to the side has 0.3 s and one of the flight delays that by 0.5 s.
fn left_after_a_flight(cue: Cue) -> f64 {
    let mut left = 0.0;
    let cools = [("cools", 1.0), ("cooldown.min", 0.5), ("cooldown.max", 0.5)];
    let change = move |manner: &mut Manner<Turning>| {
        let flight = [("is_blind", 1.0)].into_iter().chain(cools);
        manner.wings = Some(Arc::new(FLIGHT.wings(&flight.collect::<Vec<_>>())));
        let mut sides = striding(0.3, 100.0);
        sides.push(("cools", 0.0));
        manner.legs = walk(&sides);
        let glide = act(Cue::Hit, Deed::Glide(always(100.0)))[0];
        let turn = act(cue, Deed::Turn(Axis::Aside))[0];
        manner.acts = Arc::new([glide, turn]);
    };
    staged((strafer(), &map(&[])), 240.0, change, |stage, now| {
        let actor = &mut stage.slots[0].bot.as_mut().expect("it lives").actor;
        let side = |actor: &Actor<Turning>| {
            actor
                .legs
                .as_ref()
                .map(|legs| (legs.halves()[0], legs.ends()[0]))
        };
        let hit = |actor: &mut Actor<Turning>| {
            actor.acts.hear(Cue::Hit, now);
            actor.finish_acts(now, true);
        };
        hit(actor);
        let (before, _) = side(actor).expect("it walks");
        hit(actor);
        let (after, end) = side(actor).expect("it walks");
        assert_ne!(before, after);
        left = end - now;
    });
    left
}

/// An event that sends a flight another way lets the others answer to that before it delays the axes of the walk (`Force Fly Up/Down V2` 24214 and 24190 in `AB_M_BOT`). So a new direction to the side
/// that comes of it already has its own time of 0.3 s then, and gets the delay of 0.5 s on top. No event hears of the first direction of a flight (24165).
/// Another event of the same hit only comes after all of that, so its new direction has the time of 0.3 s alone.
#[test]
fn sent_flights_delay_the_others_after_the_events() {
    for (cue, least) in [(Cue::Upright, 0.79), (Cue::Hit, 0.29)] {
        let left = left_after_a_flight(cue);
        assert!((least..least + 0.03).contains(&left), "{cue:?}: {left}");
    }
}

/// Only the target flies by rules. The body goes on below it by its own gravity (`AB_M_BOT` 15639 to 16080), and the target keeps its way from that. So not even the floor stops a
/// target that does not look for it. It begins to fly in frame 36 of 456, in which it goes two steps, so it has flown 422 of them, each of which rounds its height to 32 bits.
#[test]
fn bodies_stay_behind_flying_targets() {
    let mut map = map(&[]);
    map.spawn_groups[0].areas[0].position.z = 450.0;
    let change = |manner: &mut Manner<Turning>| {
        manner.wings = flight("down", "is_blind");
    };
    for (gravity, expected) in [(0.0, 450.0), (980.0, standing(50.0))] {
        let mut bot = strafer();
        bot.character.movement.gravity = gravity;
        let places = beast(bot, &map, change, 1.9, |actor| {
            (actor.middle().z, actor.run.middle().z)
        });
        let (target, body) = places[places.len() - 1];
        assert!((body - expected).abs() < 1.0, "{gravity}: {body}");
        let flown = body - target - 422.0 * 300.0 * SIMULATION.play.beat;
        let grain = f64::from(expected as f32).max(256.0) * f64::from(f32::EPSILON);
        assert!(flown.abs() < 422.0 * grain, "{gravity}: {target}");
    }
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
            pause: Range::default(),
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
        let change = |manner: &mut Manner<Turning>| {
            play(manner);
            manner.acts = Arc::clone(&acts);
        };
        let heights = each_frame(bot, &map, change, 1.5, |actor| actor.middle().z);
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

/// A bot that is pushed down on the floor, fast enough to get through the gap below it in one frame, lands again in the next one. Each of its acts answers each of these landings,
/// also those after the one that pushes it. It lands before its delays go on, so a stop that is shorter than a frame is over in the same one, and a longer one never ends here because each landing begins it anew.
#[test]
fn acts_answer_each_landing() {
    let down = Deed::Push {
        speed: always(-600.0),
        in_air: true,
        room: 0.0,
    };
    for (frames, pace) in [(0.5, 1.0), (1.5, 0.0)] {
        let stop = Deed::Stop(always(SIMULATION.play.beat * frames));
        let acts = [(Cue::Spawn, down), (Cue::Land, down), (Cue::Land, stop)];
        let acts: Arc<[Act]> = Arc::new(acts.map(|(cue, deed)| Act {
            cue,
            chance: 1.0,
            deed,
            pause: Range::default(),
        }));
        let change = |manner: &mut Manner<Turning>| {
            play(manner);
            manner.acts = Arc::clone(&acts);
        };
        let paces = each_frame(strafer(), &map(&[]), change, 0.5, |actor| actor.acts.pace);
        assert!(
            paces[2..].iter().all(|it| *it == pace),
            "{frames}: {paces:?}"
        );
    }
}

/// Returns how fast up a bot is after each frame of a second in which it walks ahead, if it does one thing and pushes itself up with 900 cm/s from the ground at another moment.
/// It jumps with 300 cm/s after half a second, if it has to.
fn lifted(cue: Cue, deed: Deed, answer: Cue, jumps: bool) -> Vec<f64> {
    let act = |cue, deed| Act {
        cue,
        chance: 1.0,
        deed,
        pause: Range::default(),
    };
    let push = Deed::Push {
        speed: always(900.0),
        in_air: false,
        room: 0.0,
    };
    let acts: Arc<[Act]> = Arc::new([act(cue, deed), act(answer, push)]);
    let change = |manner: &mut Manner<Turning>| {
        play(manner);
        manner.acts = Arc::clone(&acts);
        manner.legs = walk(&AHEAD);
        manner.hops = jumps.then(|| Hops {
            pause: always(0.5),
            air_pause: always(0.5),
            chance: 1.0,
            speed: 300.0,
            most: 1,
            room: f64::NEG_INFINITY,
            restarts: true,
        });
    };
    each_frame(strafer(), &map(&[]), change, 1.0, |actor| {
        actor.run.climb.speed
    })
}

/// A bot still stands as it jumps, because only its next movement takes it off the ground. So what its jump lets it do can be a push from the ground, whose speed counts instead of
/// that of the jump (0x1429ffac8).
#[test]
fn bots_still_stand_as_they_jump() {
    for (answer, speed) in [(Cue::Jump, 900.0), (Cue::Hit, 300.0)] {
        let speeds = lifted(Cue::Hit, Deed::Turn(Axis::Along), answer, true);
        let highest = speeds.iter().copied().fold(0.0, f64::max);
        assert!(
            (highest - (speed - 980.0 * SIMULATION.play.beat)).abs() < 1e-6,
            "{highest}"
        );
        assert_eq!(speeds.iter().position(|speed| *speed > 0.0), Some(120));
    }
}

/// A bot that has turned around notices that when it chooses the next time where to walk, which it does in every fourth frame (`UpdateNextMovementPosition` in `AB_M_BOT`,
/// 0x143079108). It moves by what that lets it do from the next frame on. Its first direction is none that has changed.
#[test]
fn bots_answer_a_new_direction() {
    let speeds = lifted(
        Cue::Timer(always(0.5)),
        Deed::Turn(Axis::Along),
        Cue::Along,
        false,
    );
    let first = speeds.iter().position(|speed| *speed > 0.0);
    let first = first.expect("it notices that it has turned around");
    assert!((120..=124).contains(&first), "{first}");
}

/// A bot looks from where its body is at that moment, so one that turns around without a delay does that in the frame in which it gets too close to the player, and not in
/// the one before or after that.
#[test]
fn bots_look_from_where_they_are() {
    let walk = |limit: f64| {
        let ends = [
            ("distance.min", limit),
            ("distance.max", limit),
            ("keeps_distance", 1.0),
            ("threshold", 1.0),
        ];
        let change = move |manner: &mut Manner<Turning>| {
            play(manner);
            manner.legs = walk(&[&AHEAD[..], &ends].concat());
        };
        each_frame(resting(), &map(&[]), change, 1.0, |actor| {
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

/// The rules by which bots of Aimbeast leap and blink.
static BURSTS: Numbers<Bursting> = Numbers::new("aimbeast/bursts");

/// Settings of a bot that jumps after each half of a second and leaps to its right 0.2 s later.
const LEAPS: [(&str, f64); 9] = [
    ("leap.is_on", 1.0),
    ("leap.chance", 1.0),
    ("leap.pause.min", 0.5),
    ("leap.pause.max", 0.5),
    ("leap.right.weight", 1.0),
    ("leap.speed.min", 700.0),
    ("leap.speed.max", 700.0),
    ("leap.up.min", 600.0),
    ("leap.up.max", 600.0),
];

/// Settings of a bot that wants to blink 1000 cm ahead after each 0.8 s, for 0.1 s.
const BLINKS: [(&str, f64); 9] = [
    ("blink.is_on", 1.0),
    ("blink.chance", 1.0),
    ("blink.pause.min", 0.8),
    ("blink.pause.max", 0.8),
    ("blink.ahead.weight", 1.0),
    ("blink.way.min", 1000.0),
    ("blink.way.max", 1000.0),
    ("blink.time.min", 0.1),
    ("blink.time.max", 0.1),
];

/// Returns where such a bot is after each frame, and whether it stands. A wall is 400 cm ahead of it, and nothing slows it down in the air.
fn burst(settings: &'static [(&str, f64)], cue: Cue) -> Vec<(Point, bool)> {
    let mut bot = resting();
    bot.character.movement.air_control = 0.0;
    let mut map = map(&[]);
    let front = LazyLock::new(|| {
        let still = |_: &mut Manner<Turning>| ();
        beast(resting(), &map, still, 0.1, |actor| {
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
        manner.bursts = Some(Arc::new(BURSTS.bursts(settings, 300.0)));
        manner.acts = act(cue, Deed::Pace(always(0.0)));
    };
    beast(bot, &map, change, 1.5, |actor| {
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
    let places = burst(&LEAPS, Cue::Hit);
    let place = |time: f64| places[(time / PHYSICS.clock.frame).round() as usize];
    let [(before, stands), (jumped, _), (leapt, _)] = [0.45, 0.65, 0.95].map(place);
    let level = |from: Point, to: Point| (to.x - from.x).hypotenuse(to.y - from.y);
    assert!(stands && jumped.z > before.z + 20.0, "{jumped:?}");
    assert!(level(before, jumped) < 1e-6, "{jumped:?}");
    assert!(leapt.z > jumped.z + 50.0, "{leapt:?}");
    let far = level(before, leapt);
    assert!((150.0..200.0).contains(&far), "{far}");
}

/// A bot blinks until its body meets a wall, stays there, and stands on the floor all the time.
#[test]
fn bots_blink_to_walls() {
    let places = burst(&BLINKS, Cue::Dash);
    let place = |time: f64| places[(time / PHYSICS.clock.frame).round() as usize].0;
    let start = place(0.7);
    let [half, end, later] = [0.85, 0.95, 1.4].map(|time| (place(time) - start).length());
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
    let manners = |_: &Bot, _: Option<&Pattern>| calm(Turning::pair(None, 1000.0));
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

/// Lets a bot of Aimbeast live in a run with so many frames per second and with a change of how it behaves, and returns after which frames one of its timers has another end than before. A
/// hit comes in the middle of the frame with a number.
fn renewals(
    (bot, map): (Bot, &Map),
    change: impl Fn(&mut Manner<Turning>),
    (timer, rate): (Timer, f64),
    (hit, seconds): (Option<usize>, f64),
) -> Vec<usize> {
    let kind = BotKind {
        name: "Bot".to_owned(),
        weight: 1.0,
        places: Vec::new(),
        profile: Some(Sourced::unsourced(bot)),
    };
    let obstacles = Obstacles::of(map);
    let bots = Bots {
        count: 1,
        kinds: vec![kind],
        ..Bots::default()
    };
    let roles = [Role::new(&bots.kinds[0], &bots.kinds, map, &obstacles)];
    let beat = 1.0 / rate;
    let manners = |bot: &Bot, _: Option<&Pattern>| {
        let mut manner = calm(Turning::pair(None, bot.character.movement.speed));
        (manner.gait, manner.beat) = (Some(Arc::new(gait())), beat);
        change(&mut manner);
        manner
    };
    let rules = customs(map, 1, 0.0);
    let mut stage = Stage::new(&bots, &roles, &manners, (1, beat), false).ruled_by(&rules);
    stage.fill(0.0, &mut ());
    let place = TIMED.iter().position(|it| *it == timer);
    let place = place.expect("there is such a timer");
    let look = |stage: &Stage<Turning>| {
        let living = stage.slots[0].bot.as_ref()?;
        Some((living.actor.ends()[place], living.number))
    };
    let mut frames = (1..).map(|frame| [frame - 1, frame].map(|frame| f64::from(frame) * beat));
    let mut step = |stage: &mut Stage<Turning>, hits: Option<u64>| {
        let [now, until] = frames.next().expect("there is always one more");
        stage.open(until);
        if let Some(number) = hits {
            stage.hit(0, number, 0.0, now);
        }
        stage.grow(now);
        stage.step(now, None, &mut ());
        stage.fill(until, &mut ());
        look(stage)
    };
    let mut first = look(&stage);
    while first.is_none() {
        first = step(&mut stage, None);
    }
    let (mut last, number) = first.expect("it is there");
    let mut found = Vec::new();
    for frame in 1..=(seconds * rate).round() as usize {
        let hits = (hit == Some(frame)).then_some(number);
        let (next, _) = step(&mut stage, hits).expect("it lives on");
        if next != last {
            found.push(frame);
        }
        last = next;
    }
    found
}

/// Checks that a timer that a bot sets anew at each of its ends comes after as many frames as in the game, at all rates and for all times.
fn comes_like_in_the_game(timer: Timer, change: impl Fn(&mut Manner<Turning>, f64)) {
    for (rate, time) in RATES
        .into_iter()
        .flat_map(|rate| TIMES.map(|time| (rate, time)))
    {
        let mut bot = resting();
        if timer == Timer::Profile {
            bot.pattern_time = always(time);
            bot.patterns.push(bot.patterns[0].clone());
        }
        let found = renewals(
            (bot, &map(&[])),
            |manner| change(manner, time),
            (timer, rate),
            (None, 2.6),
        );
        let ways: Vec<_> = found.windows(2).map(|ends| ends[1] - ends[0]).collect();
        assert!(
            ways.len() >= 3,
            "{timer:?} of {time} s at {rate}: {found:?}"
        );
        let expected = vec![due(time, rate); ways.len()];
        assert_eq!(ways, expected, "{timer:?} of {time} s at {rate}");
    }
}

/// Settings of a bot that goes to its left and its right by turns, and ahead for good, for as long as given each.
fn striding(aside: f64, along: f64) -> Vec<(&'static str, f64)> {
    let mut settings = vec![
        ("alternates", 1.0),
        ("sides.is_forced", 1.0),
        ("left.weight", 1.0),
        ("right.weight", 1.0),
        ("ahead.weight", 1.0),
    ];
    for name in [
        "left.time.min",
        "left.time.max",
        "right.time.min",
        "right.time.max",
    ] {
        settings.push((name, aside));
    }
    for name in [
        "ahead.time.min",
        "ahead.time.max",
        "back.time.min",
        "back.time.max",
    ] {
        settings.push((name, along));
    }
    settings
}

/// The directions of a walk last as many frames as in the game (AB_M_BOT 65448 and 72483).
#[test]
fn walks_have_the_frames_of_the_game() {
    for number in 0..2 {
        comes_like_in_the_game(Timer::Leg(number), |manner, time| {
            manner.legs = walk(&striding(time, time));
        });
    }
}

/// So does the pause between two directions (55059), after which the next one begins.
#[test]
fn pauses_have_the_frames_of_the_game() {
    for (rate, time) in RATES
        .into_iter()
        .flat_map(|rate| TIMES.map(|time| (rate, time)))
    {
        let pauses = [
            ("sides.pause.chance", 1.0),
            ("sides.pause.min", time),
            ("sides.pause.max", time),
        ];
        let settings: Vec<_> = striding(0.3, 100.0).into_iter().chain(pauses).collect();
        let change = |manner: &mut Manner<Turning>| manner.legs = walk(&settings);
        let found = renewals(
            (resting(), &map(&[])),
            change,
            (Timer::Leg(2), rate),
            (None, 2.0),
        );
        let (pairs, _) = found.as_chunks();
        let ways: Vec<_> = pairs.iter().map(|[begin, end]| end - begin).collect();
        assert!(ways.len() >= 2, "{found:?}");
        assert_eq!(
            ways,
            vec![due(time, rate); ways.len()],
            "{time} s at {rate}"
        );
    }
}

/// A looping timer after which a bot tries to stop, to crouch and to jump several times keeps to its beat (72616, 73463 and 86108), so all of its ends are where those of the game
/// are.
#[test]
fn tries_have_the_frames_of_the_game() {
    let names = [
        ("stops", "stop.timer"),
        ("crouches", "crouch.timer"),
        ("jumps", "jumps.timer"),
    ];
    for (number, (name, timer)) in names.into_iter().enumerate() {
        for (rate, time) in RATES
            .into_iter()
            .flat_map(|rate| TIMES.map(|time| (rate, time)))
        {
            let change = |manner: &mut Manner<Turning>| {
                let tries = TRIES.tries(&[(name, 1.0), (timer, time)]);
                manner.gait = Some(Arc::new(Gait { tries, ..gait() }));
            };
            let found = renewals(
                (resting(), &map(&[])),
                change,
                (Timer::Try(number), rate),
                (None, 2.0),
            );
            let ends = (1..=3).map(|round| {
                let (mut clock, frame) = (0.0_f64, (1.0 / rate) as f32);
                let end = f64::from(round) * f64::from(time as f32);
                let mut is_over = |_: &usize| {
                    clock += f64::from(frame);
                    clock > end
                };
                (1..100_000).find(&mut is_over).expect("it ends")
            });
            let expected: Vec<_> = ends.collect();
            assert_eq!(found[..3], expected, "{name}, {time} s at {rate}");
        }
    }
}

/// Blinks and leaps wait as many frames as in the game (86829 and 87131).
#[test]
fn bursts_have_the_frames_of_the_game() {
    for (number, name) in ["blink", "leap"].into_iter().enumerate() {
        comes_like_in_the_game(Timer::Burst(number), |manner, time| {
            let parts = [("is_on", 1.0), ("pause.min", time), ("pause.max", time)];
            let parts = parts.map(|(part, value)| (format!("{name}.{part}"), value));
            let settings: Vec<_> = parts
                .iter()
                .map(|(name, it)| (name.as_str(), *it))
                .collect();
            manner.bursts = Some(Arc::new(BURSTS.bursts(&settings, 300.0)));
        });
    }
}

/// The directions of a flight last as many frames as in the game (51988).
#[test]
fn flights_have_the_frames_of_the_game() {
    comes_like_in_the_game(Timer::Wing, |manner, time| {
        let settings = [
            ("up.weight", 1.0),
            ("up.time.min", time),
            ("up.time.max", time),
            ("up.speed.min", 1.0),
            ("is_blind", 1.0),
        ];
        manner.wings = Some(Arc::new(FLIGHT.wings(&settings)));
    });
}

/// A jetpack waits as many frames as in the game for each try to start or to stop (104576, 4854 and 105664).
#[test]
fn jetpacks_have_the_frames_of_the_game() {
    let jet = |starts: f64, time: f64| Jet {
        interval: always(if starts == 0.0 { time } else { 0.05 }),
        duration: always(time),
        starts,
        stops: 0.0,
        force: always(0.0),
        ramp: 0.0,
        speed: 1000.0,
        braking: Following {
            share: 0.0,
            close: 0.0,
        },
        clearances: [0.0; 2],
        grounded: false,
        jump: None,
        control: None,
    };
    for (timer, starts) in [(Timer::Start, 0.0), (Timer::Stop, 1.0)] {
        comes_like_in_the_game(timer, |manner, time| {
            manner.height = Height::Lifted(jet(starts, time));
        });
    }
}

/// A bot takes its next movement profile after as many frames as in the game (97116).
#[test]
fn profiles_have_the_frames_of_the_game() {
    comes_like_in_the_game(Timer::Profile, |manner, _| {
        let profiles = Profiles {
            weights: Box::new([0.5; 2]),
            in_order: true,
            ..Profiles::default()
        };
        manner.gait = Some(Arc::new(Gait { profiles, ..gait() }));
    });
}

/// Returns an empty map with a wall that begins some way to the left of the bot, or to its right.
fn walled(side: f64, way: f64) -> Map {
    let mut map = map(&[]);
    map.solids.push(Solid {
        shape: Shape::Box,
        position: Point::new(0.0, side * (way + 100.0), 0.0),
        rotation: Rotation::default(),
        size: Point::new(20_000.0, 200.0, 1000.0),
        surface: Surface::Wall,
    });
    map
}

/// A bot that an event turns around while bodies move, because it lands, touches a wall or is hit, counts its new time from the end of that frame, like everything that begins in it
/// (AB_M_BOT 96789 and 98702, 0x14307188a to 0x1430718e6).
#[test]
fn turns_in_a_movement_count_from_the_end_of_the_frame() {
    let mut high = map(&[]);
    high.spawn_groups[0].areas[0].position.z = 55.0;
    let [left, right] = [-1.0, 1.0].map(|side| walled(side, 52.0));
    for (rate, time) in RATES
        .into_iter()
        .flat_map(|rate| TIMES.map(|time| (rate, time)))
    {
        let turns = |cue, map: &Map, hit| {
            let mut bot = strafer();
            bot.character.movement.gravity = 5000.0;
            bot.character.movement.speed = 2000.0;
            let settings = striding(time, 100.0);
            let change = |manner: &mut Manner<Turning>| {
                manner.legs = walk(&settings);
                manner.acts = act(cue, Deed::Turn(Axis::Aside));
            };
            let found = renewals((bot, map), change, (Timer::Leg(0), rate), (hit, 2.0));
            let begins = [0].into_iter().chain(found.iter().copied());
            let mut lasts = found.iter().zip(begins).map(|(end, begin)| end - begin);
            lasts.find(|frames| *frames < due(time, rate))?;
            lasts.next()
        };
        let frame = (0.05 * rate) as usize;
        let expected = Some(due(time, rate));
        assert_eq!(turns(Cue::Land, &high, None), expected, "{time} at {rate}");
        let hit = turns(Cue::Hit, &map(&[]), Some(frame));
        assert_eq!(hit, expected, "{time} at {rate}");
        let touches = [&left, &right].map(|map| turns(Cue::Touch, map, None));
        let touches: Vec<_> = touches.into_iter().filter(Option::is_some).collect();
        assert!(!touches.is_empty(), "{time} at {rate}");
        assert_eq!(touches, vec![expected; touches.len()], "{time} at {rate}");
    }
}

/// A bot that turns away from a wall in its own step delays its next direction ahead by what that has left. The clock still shows the end of the frame before then, and all of it has 32 bits
/// (`Add Movement Dodge Cooldowns` 1249 to 1360, 0x1430715e0).
#[test]
fn delayed_directions_have_the_frames_of_the_game() {
    let rooms = [-1.0, 1.0].map(|side| walled(side, 200.0));
    let looks = ["left", "right"].map(|way| {
        [("range", 100.0), ("sight", 100.0)].map(|(part, value)| (format!("{way}.{part}"), value))
    });
    let looks = looks.iter().flatten();
    let looks: Vec<_> = looks.map(|(name, it)| (name.as_str(), *it)).collect();
    for (rate, delay) in RATES
        .into_iter()
        .flat_map(|rate| TIMES.map(|time| (rate, 1.0 + time)))
    {
        let cools = [
            ("threshold", 1.0),
            ("cools", 1.0),
            ("cooldown.min", delay),
            ("cooldown.max", delay),
        ];
        let settings = striding(100.0, 1.0).into_iter().chain(cools);
        let settings: Vec<_> = settings.chain(looks.iter().copied()).collect();
        let change = |manner: &mut Manner<Turning>| manner.legs = walk(&settings);
        let turns = rooms.each_ref().map(|room| {
            let found = renewals(
                (strafer(), room),
                change,
                (Timer::Leg(1), rate),
                (None, 3.0),
            );
            let turn = found[0];
            let left = 1.0 - (turn - 1) as f64 * f64::from((1.0 / rate) as f32);
            let expected = due(f64::from(left as f32 + delay as f32), rate);
            (turn < due(1.0, rate)).then_some([found[1] - turn, expected])
        });
        let found: Vec<_> = turns.into_iter().flatten().collect();
        assert_eq!(found.len(), 1, "{delay} s at {rate}: {turns:?}");
        assert_eq!(found[0][0], found[0][1], "{delay} s at {rate}");
    }
}

/// The first look around of a life can lead to a new direction at once, but that does not delay the other axis yet, because the bot only counts as alive after it (AB_M_BOT 73614, 7963, 1415
/// and 2736). So the first time on that axis lasts as long as in the settings: with a wall that is too close on one side, and with a player to whom the bot keeps its distance.
#[test]
fn first_looks_delay_nothing() {
    let looks = ["left", "right"].map(|way| {
        [("range", 300.0), ("sight", 300.0)].map(|(part, value)| (format!("{way}.{part}"), value))
    });
    let looks = looks.iter().flatten();
    let walls = looks.map(|(name, it)| (name.as_str(), *it));
    let near: Vec<_> = walls.chain([("threshold", 1.0)]).collect();
    let far = vec![("keeps_distance", 1.0), ("distance.max", 1e6)];
    let cools = [
        ("cools", 1.0),
        ("cooldown.min", 0.25),
        ("cooldown.max", 0.25),
    ];
    let cases = [
        (1, walled(-1.0, 200.0), [100.0, 0.2], &near),
        (1, walled(1.0, 200.0), [100.0, 0.2], &near),
        (0, map(&[]), [0.2, 100.0], &far),
    ];
    for (rate, (number, map, [aside, along], looks)) in RATES
        .into_iter()
        .flat_map(|rate| cases.iter().map(move |case| (rate, case)))
    {
        let settings = striding(*aside, *along).into_iter().chain(cools);
        let settings: Vec<_> = settings.chain(looks.iter().copied()).collect();
        let change = |manner: &mut Manner<Turning>| manner.legs = walk(&settings);
        let ends = staged((strafer(), map), rate, change, |stage, _| {
            let living = stage.slots[0].bot.as_ref().expect("it lives");
            living.actor.legs.as_ref().expect("it walks").ends()
        });
        let expected = logic::beats::lasting(0.2, 1.0 / rate);
        assert_eq!(ends[*number], expected, "{number} at {rate}: {ends:?}");
    }
}

/// A bot chooses the place to which it walks after three times 0.05 s, and then after three of its own frames, each time in the first frame that ends beyond that (AB_M_BOT 915 and 65556 to 65598,
/// 0x142a37da1).
#[test]
fn places_have_the_frames_of_the_game() {
    let rates = [30.0, 300.0, 480.0, 540.0, 600.0, 1200.0];
    for (rate, haste) in RATES
        .into_iter()
        .chain(rates)
        .flat_map(|rate| [1.0, 0.5, 3.0].map(|haste| (rate, haste)))
    {
        let change = |manner: &mut Manner<Turning>| {
            manner.gait = Some(Arc::new(Gait { haste, ..gait() }));
        };
        let found = renewals(
            (resting(), &map(&[])),
            change,
            (Timer::Goal, rate),
            (None, 2.0),
        );
        let first = due(f64::from(0.05_f32 * 3.0), rate);
        let delta = (1.0 / rate) as f32 * haste as f32;
        let next = due(f64::from(delta * 3.0), rate);
        let expected: Vec<_> = (0..4).map(|round| first + round * next).collect();
        assert_eq!(found[..4], expected, "{haste} at {rate}");
    }
}

/// So does the time until a bot tries to jump (`JumpATimer` 24791 in `AB_M_BOT`), and that of an event of its own (88727).
#[test]
fn jumps_and_events_have_the_frames_of_the_game() {
    comes_like_in_the_game(Timer::Hop, |manner, time| {
        manner.hops = Some(Hops {
            pause: always(time),
            air_pause: always(time),
            chance: 0.0,
            speed: 0.0,
            most: 1,
            room: 0.0,
            restarts: false,
        });
    });
    comes_like_in_the_game(Timer::Act(0), |manner, time| {
        manner.acts = act(Cue::Timer(always(time)), Deed::Pace(always(1.0)));
    });
}

/// Lets a bot of Aimbeast appear in a run with so many frames per second, does something with that as the next frame begins, and returns what that finds.
fn staged<T>(
    room: (Bot, &Map),
    rate: f64,
    change: impl Fn(&mut Manner<Turning>),
    act: impl FnOnce(&mut Stage<Turning>, f64) -> T,
) -> T {
    staged_again(room, (rate, 0.0), change, act)
}

/// Does the same in a run in which each later bot appears some time after the last one has died, or never without that.
fn staged_again<T>(
    room: (Bot, &Map),
    (rate, pause): (f64, f64),
    change: impl Fn(&mut Manner<Turning>),
    act: impl FnOnce(&mut Stage<Turning>, f64) -> T,
) -> T {
    let rules = customs(room.1, 1, pause);
    staged_by(room, (rate, &rules), change, act)
}

/// Does the same in a run with some rules.
fn staged_by<T>(
    (bot, map): (Bot, &Map),
    (rate, rules): (f64, &Customs),
    change: impl Fn(&mut Manner<Turning>),
    act: impl FnOnce(&mut Stage<Turning>, f64) -> T,
) -> T {
    let kind = BotKind {
        name: "Bot".to_owned(),
        weight: 1.0,
        places: Vec::new(),
        profile: Some(Sourced::unsourced(bot)),
    };
    let obstacles = Obstacles::of(map);
    let bots = Bots {
        count: 1,
        kinds: vec![kind],
        ..Bots::default()
    };
    let roles = [Role::new(&bots.kinds[0], &bots.kinds, map, &obstacles)];
    let beat = 1.0 / rate;
    let manners = |bot: &Bot, _: Option<&Pattern>| {
        let mut manner = calm(Turning::pair(None, bot.character.movement.speed));
        (manner.gait, manner.beat) = (Some(Arc::new(gait())), beat);
        change(&mut manner);
        manner
    };
    let mut stage = Stage::new(&bots, &roles, &manners, (1, beat), false).ruled_by(rules);
    stage.fill(0.0, &mut ());
    let mut frames = (1..).map(|frame| [frame - 1, frame].map(|frame| f64::from(frame) * beat));
    while stage.slots[0].bot.is_none() {
        let [now, until] = frames.next().expect("there is always one more");
        stage.open(until);
        stage.grow(now);
        stage.step(now, None, &mut ());
        stage.fill(until, &mut ());
    }
    let [now, until] = frames.next().expect("there is always one more");
    stage.open(until);
    act(&mut stage, now)
}

/// The health of a bot has 32 bits, so one with 100 needs 501 hits for 0.2 each, and not 500 (AB_M_BOT 59499). Steps of its health come as long as it has another one than its whole one, and lead to no more
/// than that and to no less than none (62293 to 62438).
#[test]
fn health_has_the_digits_of_the_game() {
    let mut bot = resting();
    (bot.character.health, bot.character.invincible) = (100.0, false);
    let still = |_: &mut Manner<Turning>| ();
    staged((bot, &map(&[])), 240.0, still, |stage, now| {
        let actor = &mut stage.slots[0].bot.as_mut().expect("it lives").actor;
        assert!(!actor.is_hurt());
        let hits = (1..).find(|_: &usize| actor.hit(0.2, now));
        assert_eq!(hits, Some(501));
        assert!(!actor.mend(200.0) && actor.health() == 100.0 && !actor.is_hurt());
        assert!(!actor.hit(99.9, now));
        let mut left = 100.0_f32 - 99.9;
        for amount in [0.1, 33.3, -12.7, 0.3] {
            left = (left + amount as f32).clamp(0.0, 100.0);
            assert!(!actor.mend(amount) && actor.is_hurt());
            assert_eq!(actor.health(), f64::from(left), "{amount}");
        }
        assert!(actor.mend(-500.0) && actor.is_hurt() && !actor.mend(50.0));
        assert_eq!(actor.health(), 50.0);
    });
}

/// A bot that lives without a file still has the frames of its game: its flight goes as far in each of them as its speed wants, and its times and those of its blinks have as many frames as before
/// (AB_M_BOT `Respawn Bot At Location & Initiate` 722 to 1114, 59577, 0x143078f43).
#[test]
fn bots_without_a_file_have_the_frames_of_the_game() {
    let flight = [
        ("up.weight", 1.0),
        ("up.time.min", 0.5),
        ("up.time.max", 0.5),
        ("up.speed.min", 100.0),
        ("up.acceleration", 1e9),
        ("is_scaled", 1.0),
        ("is_blind", 1.0),
    ];
    let change = |manner: &mut Manner<Turning>| {
        manner.wings = Some(Arc::new(FLIGHT.wings(&flight)));
        manner.bursts = Some(Arc::new(BURSTS.bursts(&BLINKS, 300.0)));
    };
    let empty = map(&[]);
    let begin = |rate, act: &mut dyn FnMut(&mut Actor<Turning>)| {
        staged((resting(), &empty), rate, change, |stage, _| {
            act(&mut stage.slots[0].bot.as_mut().expect("it lives").actor);
        });
    };
    for rate in RATES {
        let beat = 1.0 / rate;
        begin(rate, &mut |last| {
            let carried = last.carried(0, [0.0; 2]).expect("it goes on");
            begin(rate, &mut |actor| {
                actor.hollow(last, &carried);
                actor.burst(Moment::Delay(0), actor.front(), 1.0);
                let [blink, _] = actor.bursts.as_ref().expect("it blinks").ends();
                assert_eq!(blink, 1.0 + lasting(0.8, beat), "{rate}");
                let (dice, wings) = (&mut Dice(1), actor.wings.as_mut().expect("it flies"));
                wings.go_on(0, 1.0, dice);
                wings.settle(1.0, dice);
                assert_eq!(wings.end(), 1.0 + lasting(0.5, beat), "{rate}");
                let flown = wings.fly(0.0, 1.0, 1.0, dice).expect("it flies");
                assert!((flown * rate - 100.0).abs() < 1e-3, "{flown} at {rate}");
            });
        });
    }
}

/// A bot that turns to the other side sets the time of that first and then the longer one of its way ahead, also at the end of a blink, after which it chooses its place (AB_M_BOT 55289, 55314, 13619
/// to 13721). The run hears of them in that order.
#[test]
fn timers_come_in_the_order_in_which_they_are_set() {
    let cools = [("cools", 1.0), ("cooldown.min", 2.0), ("cooldown.max", 2.0)];
    let settings: Vec<_> = striding(0.5, 1.0).into_iter().chain(cools).collect();
    let change = |manner: &mut Manner<Turning>| {
        manner.legs = walk(&settings);
        manner.acts = act(Cue::Hit, Deed::Turn(Axis::Aside));
    };
    let (sides, both) = staged((resting(), &map(&[])), 240.0, change, |stage, now| {
        let order = |stage: &Stage<Turning>| {
            let mut found = Vec::new();
            let living = stage.slots[0].bot.as_ref().expect("it lives");
            living.actor.take_order(|place, _| found.push(TIMED[place]));
            found
        };
        order(stage);
        let number = stage.slots[0].bot.as_ref().expect("it lives").number;
        stage.hit(0, number, 0.0, now);
        let sides = order(stage);
        let living = stage.slots[0].bot.as_mut().expect("it lives");
        let legs = living.actor.legs.as_mut().expect("it walks");
        legs.aim([1.0, 0.0]);
        living.actor.do_steps(Part::Steer, now);
        living.actor.choose_goal(now);
        let both = order(stage);
        stage.slots[0]
            .bot
            .as_mut()
            .expect("it lives")
            .actor
            .choose_goal(now);
        stage.hear(&());
        assert_eq!(order(stage), [], "the run has heard of them");
        (sides, both)
    });
    assert_eq!(sides, [Timer::Leg(0), Timer::Leg(1)]);
    let last = both.last().copied();
    assert_eq!(last, Some(Timer::Goal), "{both:?}");
}

/// Lets a bot of Aimbeast that walks to its sides for good die by a hit, with two events at its death and one at each spawn that turn it around. It appears again after so many frames
/// If the last one turns it away from the same side as the first one, this returns after how many frames since its death it does that, and after how many more ones it can turn away
/// from there again.
fn locked_after_death(pause: usize) -> Option<[usize; 2]> {
    let mut bot = strafer();
    bot.character.health = 100.0;
    let kind = BotKind {
        name: "Bot".to_owned(),
        weight: 1.0,
        places: Vec::new(),
        profile: Some(Sourced::unsourced(bot)),
    };
    let map = map(&[]);
    let obstacles = Obstacles::of(&map);
    let bots = Bots {
        count: 1,
        kinds: vec![kind],
        ..Bots::default()
    };
    let roles = [Role::new(&bots.kinds[0], &bots.kinds, &map, &obstacles)];
    let beat = SIMULATION.play.beat;
    let acts = [Cue::Death, Cue::Death, Cue::Spawn].map(|cue| act(cue, Deed::Turn(Axis::Aside))[0]);
    let acts: Arc<[Act]> = Arc::new(acts);
    let manners = |bot: &Bot, _: Option<&Pattern>| {
        let mut manner = calm(Turning::pair(None, bot.character.movement.speed));
        play(&mut manner);
        (manner.legs, manner.acts) = (walk(&striding(100.0, 100.0)), Arc::clone(&acts));
        manner
    };
    let rules = customs(&map, 1, pause as f64 * beat);
    let mut stage = Stage::new(&bots, &roles, &manners, (1, beat), false).ruled_by(&rules);
    stage.fill(0.0, &mut ());
    let (mut death, mut turn) = (None, None);
    for frame in 1.. {
        let [now, until] = [frame - 1, frame].map(|frame| frame as f64 * beat);
        stage.open(until);
        let living = stage.slots[0].bot.as_ref();
        let first = living.filter(|_| death.is_none() && now > 1.0);
        let first = first.map(|living| (living.number, side(living)));
        if let Some((number, from)) = first {
            death = Some((frame, number, from));
            stage.hit(0, number, 1000.0, now);
        }
        stage.grow(now);
        stage.step(now, None, &mut ());
        stage.fill(until, &mut ());
        let Some((died, number, from)) = death else {
            continue;
        };
        let living = stage.slots[0].bot.as_ref();
        let next = living.filter(|living| living.number != number);
        let Some(living) = next.filter(|it| it.actor.acts.delayed().1.iter().all(Option::is_none))
        else {
            continue;
        };
        if side(living) == from {
            return None;
        }
        let turned = *turn.get_or_insert(frame);
        let mut legs = living.actor.legs.clone().expect("it walks");
        legs.take(from, None);
        legs.switch(Axis::Aside, 0.0, &mut Dice(1));
        if legs.halves()[0] != from {
            return Some([turned - died, frame - turned]);
        }
    }
    unreachable!("it appears again")
}

/// Returns to which side a bot walks.
fn side(living: &Living<Turning>) -> Option<Half> {
    living.actor.legs.as_ref()?.halves()[0]
}

/// The delay that a turn at the death of a bot has begun goes on in its next life, at its place in the same list. If it ends in the frame of the event for the next spawn, it comes first
/// and opens nothing. So the bot cannot turn away from the same side again before the delay of its own turn is over (AB_M_BOT 47127, 0x142d60a50, 0x142d57a77).
#[test]
fn delays_keep_their_places_over_a_death() {
    let beat = SIMULATION.play.beat;
    let mut lock = logic::beats::Delay::default();
    lock.begin(0.05);
    let whole = (1..).find(|_| lock.pass(beat)).expect("it ends");
    let ends = whole - 1;
    let found: Vec<_> = (1..=whole + 2).filter_map(locked_after_death).collect();
    assert!(found.iter().any(|[frame, _]| *frame == ends), "{found:?}");
    for [frame, locked] in found {
        let left = if frame < ends { ends - frame } else { whole };
        assert_eq!(locked, left, "{frame} of {ends}");
    }
}

/// A bot whose timer lets it stop or crouch again before the time of the last one is over begins that time anew, because these are `RetriggerableDelay`s (AB_M_BOT 73846 and 87412). So it
/// stays like that, and once its timer is longer, it does not.
#[test]
fn short_timers_begin_their_rests_anew() {
    let names = [("stops", "stop"), ("crouches", "crouch")];
    for ((name, part), (timer, goes_on)) in names
        .into_iter()
        .flat_map(|name| [(0.2, false), (0.8, true)].map(|case| (name, case)))
    {
        let settings = [
            ("timer", timer),
            ("chance", 1.0),
            ("time.min", 0.5),
            ("time.max", 0.5),
        ];
        let settings = settings.map(|(end, value)| (format!("{part}.{end}"), value));
        let settings: Vec<_> = settings
            .iter()
            .map(|(name, value)| (name.as_str(), *value))
            .chain([(name, 1.0)])
            .collect();
        let change = |manner: &mut Manner<Turning>| {
            manner.gait = Some(Arc::new(Gait {
                tries: TRIES.tries(&settings),
                ..gait()
            }));
        };
        let rests = beast(resting(), &map(&[]), change, 3.0, |actor| {
            let is_low = actor.tries.as_ref().is_some_and(Tries::is_low);
            is_low || actor.acts.paced() == Some(0.0)
        });
        let first = rests.iter().position(|rests| *rests);
        let first = first.expect("it rests");
        let ends = rests[first..].iter().any(|rests| !rests);
        assert_eq!(ends, goes_on, "{name} each {timer} s");
    }
}

/// Returns a plate that is 2 cm thick, so high above the ground, and turned.
fn plate(middle: Point, side: f64, rotation: Rotation) -> Solid {
    Solid {
        shape: Shape::Box,
        position: middle,
        rotation,
        size: Point::new(side, side, 2.0),
        surface: Surface::Wall,
    }
}

/// Bots look down and up from the ends of their targets, so a plate that is within one is neither a floor nor a ceiling for a flight (`Get Wall Detection Vectors New` 2875 and
/// 3424 in `AB_M_BOT`), for a jump (`Check Ceiling Clearance` 94) or for a jetpack (`Check Floor Clearance` 75).
#[test]
fn looks_begin_at_the_ends_of_a_target() {
    let mut map = map(&[]);
    map.spawn_groups[0].areas[0].position.z = 450.0;
    for height in [430.0, 470.0] {
        let middle = Point::new(0.0, 0.0, height);
        map.solids.push(plate(middle, 200.0, Rotation::default()));
    }
    let ceiling = Point::new(0.0, 0.0, 1001.0);
    map.solids.push(plate(ceiling, 200.0, Rotation::default()));
    let mut bot = resting();
    bot.character.movement.gravity = 0.0;
    let change = |manner: &mut Manner<Turning>| {
        manner.glider = Some(Glider {
            turns: true,
            speed: Some(400.0),
            shortest: 0.0,
            ends: [1.0; 2],
            curve: None,
            is_whole: false,
            ranges: [0.0; 2],
            shares: [f64::INFINITY; 2],
        });
    };
    let rooms = beast(bot, &map, change, 0.5, |actor| {
        let perch = actor.perch.as_ref().expect("its target is away from it");
        let flight = perch.room(actor.run.middle(), None);
        (flight, [actor.legroom(), actor.headroom()])
    });
    assert!(
        rooms
            .iter()
            .all(|it| *it == ([400.0, 500.0], [400.0, 500.0]))
    );
}

/// A bot with `V1` looks down anew in each frame, also while its body stays where it is (`CheckWallDistance` 76265 to 76417 in `AB_M_BOT`). So a plate that is within its target at first is the floor of
/// that once all of the target is above it.
#[test]
fn plates_become_floors_of_targets_on_the_way_up() {
    let mut map = map(&[]);
    map.spawn_groups[0].areas[0].position.z = 450.0;
    for height in [460.0, 1001.0] {
        let middle = Point::new(0.0, 0.0, height);
        map.solids.push(plate(middle, 200.0, Rotation::default()));
    }
    let mut bot = resting();
    bot.character.movement.gravity = 0.0;
    let change = |manner: &mut Manner<Turning>| {
        falling(None)(manner);
        manner.acts = act(Cue::Spawn, Deed::Glide(always(300.0)));
    };
    let rooms = beast(bot, &map, change, 1.0, |actor| {
        let perch = actor.perch.as_ref().expect("its target is away from it");
        perch.room(actor.run.middle(), None)
    });
    assert!(rooms[0][0] > 400.0);
    assert_eq!(rooms[rooms.len() - 1], [239.0, 200.0]);
}

/// A bot looks for the room above it each time that it asks for it, so a ceiling counts from the first frame in which the bot is below it (`Check Ceiling Clearance` 466 in
/// `AB_M_BOT`).
#[test]
fn ceilings_count_from_their_edge_on() {
    let (mut map, edge) = (map(&[]), 23.0);
    let ceiling = Point::new(edge + 500.0, 0.0, 301.0);
    map.solids.push(plate(ceiling, 1000.0, Rotation::default()));
    let change = |manner: &mut Manner<Turning>| manner.legs = walk(&AHEAD);
    let mut bot = strafer();
    bot.character.movement.speed = 100.0;
    let looks = beast(bot, &map, change, 1.0, |actor| {
        (actor.middle().x, actor.headroom() < 300.0)
    });
    assert!(looks.iter().any(|(place, _)| *place > edge));
    for (place, is_below) in looks {
        assert_eq!(is_below, place > edge, "{place}");
    }
}

/// A bot that leans looks down along its body for the room below it, and up along it for that above (`Check Floor Clearance` 278 to 403 and `Check Ceiling Clearance` 341 in
/// `AB_M_BOT`).
#[test]
fn leaning_bots_look_along_their_bodies() {
    let mut map = map(&[]);
    let area = &mut map.spawn_groups[0].areas[0];
    area.position.z = 500.0;
    area.rotation = Rotation::from_degrees(0.0, 60.0, 0.0);
    let mut bot = resting();
    bot.character.movement.gravity = 0.0;
    let rooms = beast(
        bot,
        &map,
        |_| {},
        0.2,
        |actor| (actor.legroom(), actor.up().z),
    );
    let (room, up) = rooms[rooms.len() - 1];
    assert!((up - 0.5).abs() < 1e-6, "{up}");
    assert!((room - (500.0 / up - 50.0)).abs() < 1.0, "{room}");
}

/// Returns a bot with a model that is 162 cm high, above the ground or on it, and falls or not.
fn model(gravity: f64) -> Bot {
    let mut bot = strafer();
    (bot.character.hitbox.radius, bot.character.hitbox.height) = (23.0, 162.0);
    bot.character.movement.gravity = gravity;
    bot
}

/// Lets a bot move with a capsule that is wider and higher than its model.
fn be_model(manner: &mut Manner<Turning>) {
    let mut own = gait();
    own.build.capsule = Some([45.0, 90.0]);
    own.build.is_restless = true;
    manner.gait = Some(Arc::new(own));
}

/// A bot with a model walks with a capsule of its own, whose feet are where those of the model are (`LoadBotModel` 3439 to 3892 in `AB_M_BOT`). So a wall stops it earlier, and a
/// change of its size leaves the middle of that capsule where it is (`Update Bot Size By Multiplier` 3636 to 4089).
#[test]
fn models_move_with_their_own_capsule() {
    let mut walled = map(&[]);
    walled.spawn_groups[0].areas[0].position.z = 81.0;
    walled.solids.push(Solid {
        shape: Shape::Box,
        position: Point::new(510.0, 0.0, 500.0),
        rotation: Rotation::default(),
        size: Point::new(20.0, 9000.0, 1000.0),
        surface: Surface::Wall,
    });
    let change = |manner: &mut Manner<Turning>| {
        be_model(manner);
        manner.legs = walk(&AHEAD);
    };
    let places = beast(model(980.0), &walled, change, 3.0, |actor| actor.middle());
    let last = places[places.len() - 1];
    assert!((last.x - 455.0).abs() < 0.5, "{last:?}");
    assert!((last.z - standing(81.0)).abs() < 1.0, "{last:?}");
    let mut map = map(&[]);
    map.spawn_groups[0].areas[0].position.z = 500.0;
    let change = |manner: &mut Manner<Turning>| {
        be_model(manner);
        manner.growth = Some(Growth {
            sizes: [1.0, 2.0, 2.0],
            times: [1.0, 100.0, 1.0],
            end: End::Stays,
        });
    };
    let sizes = beast(model(0.0), &map, change, 1.5, |actor| {
        let trunk = actor.trunk([45.0, 90.0]);
        let feet = actor.run.feet.as_ref().expect("it has a capsule");
        let own = feet.capsule(actor.run.middle());
        assert!((own.middle - trunk.middle).length() < 1e-6);
        assert!((own.half - trunk.half).abs() < 1e-6 && own.radius == trunk.radius);
        (own, actor.middle().z)
    });
    let (own, middle) = sizes[sizes.len() - 1];
    assert!((own.middle.z - 509.0).abs() < 1e-6, "{own:?}");
    assert!((own.half - 180.0).abs() < 1e-6 && (own.radius - 90.0).abs() < 1e-6);
    assert!((middle - (509.0 - 18.0)).abs() < 1e-6, "{middle}");
}

/// Returns how a target flies down 400 cm in a second from the begin of its life on, along a curve or evenly.
fn falling(curve: Option<Curve>) -> impl Fn(&mut Manner<Turning>) {
    move |manner| {
        manner.acts = act(Cue::Spawn, Deed::Glide(always(-400.0)));
        manner.glider = Some(Glider {
            turns: true,
            speed: Some(400.0),
            shortest: 0.0,
            ends: [1.0; 2],
            curve,
            is_whole: false,
            ranges: [0.0; 2],
            shares: [f64::INFINITY; 2],
        });
    }
}

/// Returns how far the target of a bot is below its body after each frame, and its size then, which grows to 1.5 in a second.
fn grown(is_model: bool, flies: impl Fn(&mut Manner<Turning>)) -> Vec<[f64; 2]> {
    let mut map = map(&[]);
    map.spawn_groups[0].areas[0].position.z = 2000.0;
    let change = |manner: &mut Manner<Turning>| {
        if is_model {
            be_model(manner);
        }
        flies(manner);
        manner.growth = Some(Growth {
            sizes: [1.0, 1.5, 1.5],
            times: [1.0, 1.0, 1.0],
            end: End::Stays,
        });
    };
    beast(model(0.0), &map, change, 0.9, |actor| {
        [actor.run.middle().z - actor.middle().z, actor.scale]
    })
}

/// Each change of the size of a model puts its target back to where it began (`Update Bot Size By Multiplier` 3839 to 4089 in `AB_M_BOT`), which nothing does with that of a ball. So
/// its flight only goes on once its size stays the same.
#[test]
fn changes_of_the_size_put_models_back() {
    let flown = |is_model: bool| {
        let ways = grown(is_model, |manner| manner.wings = flight("down", "is_blind"));
        ways[ways.len() - 1][0]
    };
    assert!(flown(false) > 200.0);
    assert!((0.0..5.0).contains(&flown(true)));
}

/// A way of `V1` puts the feet of a model where it wants to have them in each frame, however large the model is meanwhile (`LastFlyLocation` 7100, 74968, 75348 and 75673 in `AB_M_BOT`). They
/// are 90 cm times its size below the middle of its capsule. No time line begins for a curve that the game does not know (8204), so the size puts such a model back.
#[test]
fn ways_lead_the_feet_of_models() {
    let [ball, model] = [false, true].map(|is_model| grown(is_model, falling(None)));
    let begin = 2;
    let start = ball[begin][0];
    assert!(ball[ball.len() - 1][0] > 300.0);
    for (ball, now) in ball.iter().zip(&model).skip(begin) {
        let [way, size] = [0, 1].map(|part| now[part] - model[begin][part]);
        let feet = way + 90.0 * size;
        assert!((feet - (ball[0] - start)).abs() < 1e-9, "{feet}");
    }
    let stays = grown(true, falling(Some(Curve::Unknown)));
    assert!(stays.iter().all(|[way, _]| *way == 0.0));
}

/// Nothing touches or stops a bot whose game has switched off its collision. One that walks stands still from then on, and one that falls falls through the floor (0x142a02c78 to 0x142a02c9e, AB_M_BOT `Respawn Bot At
/// Location & Initiate` 2658).
#[test]
fn loose_bots_stand_still_or_fall_through_everything() {
    let mut bot = resting();
    (bot.character.movement.speed, bot.character.movement.gravity) = (300.0, 980.0);
    let change = |manner: &mut Manner<Turning>| manner.legs = walk(&AHEAD);
    for is_loose in [false, true] {
        staged((bot.clone(), &map(&[])), 240.0, change, |stage, now| {
            let beat = stage.beat;
            let mut now = now;
            let mut live = |stage: &mut Stage<Turning>, frames: u32| {
                for _ in 0..frames {
                    stage.open(now + beat);
                    stage.step(now, None, &mut ());
                    stage.fill(now + beat, &mut ());
                    now += beat;
                }
                let living = stage.slots[0].bot.as_ref();
                living.expect("it lives").actor.middle()
            };
            live(stage, 240);
            let actor = &mut stage.slots[0].bot.as_mut().expect("it lives").actor;
            assert!(actor.stands());
            if is_loose {
                actor.come_loose(&mut Doors::default());
            }
            assert_eq!(stage.slots[0].felt().is_none(), is_loose);
            let [from, to] = [0, 120].map(|frames| live(stage, frames));
            assert_eq!(from == to, is_loose, "{from:?} to {to:?}");
            let actor = &mut stage.slots[0].bot.as_mut().expect("it lives").actor;
            assert!(actor.barrier().is_none() == is_loose);
            actor.run.send(Point::new(0.0, 0.0, 100.0));
            let end = live(stage, 240);
            assert_eq!(end.z < -100.0, is_loose, "{end:?}");
        });
    }
}
