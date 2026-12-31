//! A bot, a map, a weapon and the rules of a game for tests.

use crate::stage::containers::{Change, Container, Cue, Cycle, Ease, Touch};
use crate::stage::customs::{Custom, Customs, Spawning};
use crate::stage::gates::{Fitting, Gate, Gates};
use crate::zones::gait::Build;
use contracts::scenario::aiming::Aiming;
use contracts::scenario::map::{Area, Effect, Map, Spawn, SpawnGroup, Zone};
use contracts::scenario::profiles::{
    Bot, First, Half, Movement, Pattern, Range, Spread, Start, Swing, Weapon,
};
use contracts::scenario::{HitDamage, Sourced};
use geometry::mesh::Placement;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::{Point, Rotation};
use physics::heights::pushed::samples::sphere;

/// Returns a bot that moves to the player for 10 s, then back.
pub fn runner() -> Bot {
    let time = Range::new(10.0, 10.0);
    let mut bot = sphere();
    bot.character.invincible = false;
    bot.character.hitbox.radius = 50.0;
    bot.character.hitbox.height = 100.0;
    bot.character.movement = Movement {
        speed: 1000.0,
        acceleration: 100_000.0,
        friction: 8.0,
        air_control: 1.0,
        ..Movement::default()
    };
    bot.patterns = vec![Sourced::unsourced(Pattern {
        weight: 1.0,
        forward: Some(Swing {
            there: time,
            back: time,
            ..Swing::default()
        }),
        first: First {
            forward: Some(Start {
                half: Half::There,
                returns: true,
            }),
            ..First::default()
        },
        ..Pattern::default()
    })];
    bot
}

/// Returns a map with a floor whose top is at 0, the bot at 50 cm above it, the player 3000 cm before
/// it, and zones of which each is a cube of 200 cm.
pub fn map(zones: &[(Point, Effect)]) -> Map {
    let zones = zones.iter().map(|(position, effect)| Zone {
        position: *position,
        rotation: Rotation::default(),
        size: Point::new(200.0, 200.0, 200.0),
        effect: *effect,
    });
    Map {
        solids: vec![Solid {
            shape: Shape::Box,
            position: Point::new(0.0, 0.0, -50.0),
            rotation: Rotation::default(),
            size: Point::new(20_000.0, 20_000.0, 100.0),
            surface: Surface::Wall,
        }],
        player_spawns: vec![Spawn {
            position: Point::new(3000.0, 0.0, 50.0),
            ..Spawn::default()
        }],
        spawn_groups: vec![SpawnGroup {
            path: None,
            bots: vec!["Bot".to_owned()],
            areas: vec![Area {
                position: Point::new(0.0, 0.0, 50.0),
                ..Area::default()
            }],
        }],
        zones: zones.collect(),
        ..Map::default()
    }
}

/// Returns a weapon without anything special.
pub fn weapon() -> Weapon {
    Weapon {
        name: "Gun".to_owned(),
        damage: HitDamage {
            body: 1.0,
            head: 1.0,
        },
        falloff: None,
        reach: None,
        bullets: 1.0,
        shot_interval: 1.0,
        is_automatic: true,
        magazine: None,
        projectile: None,
        spread: Spread::default(),
        recoil: None,
        knockback: None,
        stun: None,
        slowdown: None,
        aiming: Aiming::default(),
    }
}

/// Returns the rules of a game in which so many kinds of bots like [`runner`] appear at all places of a map, one place after the other. Each bot waits for this
/// time before, except for the first one.
pub fn customs(map: &Map, kinds: usize, delay: f64) -> Customs {
    let areas = &map.spawn_groups[0].areas;
    let points = areas.iter().map(|area| Gate {
        place: area.position,
        turn: area.rotation,
        group: 0,
    });
    let one = |part: f64| Range::new(part, part);
    let fitting = Fitting {
        body: [50.0; 2],
        build: Build {
            wide: one(1.0),
            long: one(0.0),
            round: 1.0,
            is_restless: true,
            ..Build::default()
        },
        places: areas.iter().map(|area| area.position).collect(),
        stays: true,
        ..Fitting::default()
    };
    let custom = Custom {
        body: fitting.body,
        ..Custom::default()
    };
    Customs {
        bots: vec![custom; kinds],
        spawning: Spawning {
            delay: Some(one(delay)),
            skips_first: true,
            ..Spawning::default()
        },
        gates: Gates {
            points: points.collect(),
            areas: vec![areas.clone(); kinds],
            fittings: vec![fitting; kinds],
            groups: vec![0; kinds],
            is_in_turn: true,
            lows: vec![true; areas.len()],
            ..Gates::default()
        },
        ..Customs::default()
    }
}

/// Returns a box of 200 cm that does something to whoever touches its sides: it takes them away or ends the run. With the first kill of the run, it moves from a place to another one
/// within 0.1 s.
pub fn trap([from, to]: [Point; 2], ends_run: bool) -> Container {
    let at = |position| Placement {
        position,
        rotation: Rotation::default(),
        scale: Point::new(1.0, 1.0, 1.0),
    };
    Container {
        place: at(from),
        shape: Vec::new(),
        touch: Some(Touch {
            ends: [-100.0, 100.0].map(|side| Point::new(side, side, side)),
            ends_run,
            spares_player: false,
        }),
        cue: Some(Cue::Kills(1.0)),
        change: Some(Change::Cycle(Cycle {
            places: vec![at(to)],
            is_random: false,
            repeats: false,
            time: 0.1,
            ease: Ease::Even,
        })),
    }
}

/// Rates of frames at which a time of the game can end with the last whole one of its frames or not.
pub const RATES: [f64; 7] = [60.0, 100.0, 120.0, 128.0, 144.0, 240.0, 960.0];

/// Times of timers in seconds.
pub const TIMES: [f64; 3] = [0.1, 0.2, 0.5];

/// Returns in which frame of a game with so many per second a timer comes that is set at the end of another one. It adds up frames of 32 bits, and comes as soon as that is more than
/// its time (0x143078f43 to 0x143079108 in Aimbeast).
pub fn due(time: f64, rate: f64) -> usize {
    let (mut clock, frame) = (0.0_f64, (1.0 / rate) as f32);
    let mut is_over = |_: &usize| {
        clock += f64::from(frame);
        clock > f64::from(time as f32)
    };
    (1..100_000).find(&mut is_over).expect("it ends")
}
