//! Tests for bots that fly straight at the player (docs/porting-followup.md, C-044).

use super::*;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::Bot;
use geometry::solid::{Shape, Solid, Surface};

/// Returns a flight from 5000 cm away with some parts, each with its time and its speed.
fn approach(legs: &[(f64, f64)]) -> Approach {
    let legs = legs.iter().map(|(time, speed)| Leg {
        time: *time,
        speed: *speed,
    });
    Approach {
        start: 5000.0,
        legs: legs.collect(),
    }
}

/// Only a flight that goes to the player once and ends there is straight, with or without a wait before it.
#[test]
fn only_flights_without_turns_are_straight() {
    let flight = |wait: f64| {
        Some(Flight {
            wait,
            time: 2.0,
            speed: 1000.0,
        })
    };
    for (legs, expected) in [
        (&[(0.1, 0.0), (2.0, 1000.0)][..], flight(0.1)),
        (&[(2.0, 1000.0)], flight(0.0)),
        (&[(2.0, 1000.0), (3.0, -500.0)], None),
        (&[(2.0, 1000.0), (f64::INFINITY, 0.0)], None),
        (&[(0.1, 0.0)], None),
    ] {
        assert_eq!(straight(&approach(legs)), expected, "{legs:?}");
    }
}

/// The pad is around the bot and sends it to its goal. It starts as much farther away as it would fly while it still waits in the source, but not if a wall is there or if it already touches one. Then it is slower.
#[test]
fn pads_send_bots_to_their_goal() {
    let goal = Point::new(0.0, 300.0, 400.0);
    let wall = |x: f64| Solid {
        shape: Shape::Box,
        position: Point::new(x, 300.0, 400.0),
        rotation: Rotation::default(),
        size: Point::new(10.0, 5000.0, 5000.0),
        surface: Surface::Wall,
    };
    let flight = Flight {
        wait: 0.1,
        time: 0.4,
        speed: 2000.0,
    };
    for (walls, start, speed) in [
        (Obstacles::default(), 1200.0, 2000.0),
        (Obstacles::new([&wall(1100.0)]), 1000.0, 1600.0),
        (Obstacles::new([&wall(1040.0)]), 1000.0, 1600.0),
    ] {
        let mut point = Spawn {
            position: Point::new(1000.0, 300.0, 400.0),
            rotation: Rotation::default(),
        };
        let pad = launch(&mut point, goal, (flight, [50.0, 50.0]), &walls);
        assert!((point.position - Point::new(start, 300.0, 400.0)).length() < 1e-9);
        assert_eq!(pad.middle, point.position);
        assert!((pad.speed - Point::new(-speed, 0.0, 0.0)).length() < 1e-9);
    }
}

/// A body at one place does not reach the pad of another one that is so far away, in any direction. One that is higher than wide reaches farther.
#[test]
fn pads_only_touch_their_own_bot() {
    let corner = Point::new(1.0, 1.0, 1.0) * 25.0;
    for half in [50.0, 90.0] {
        assert!((apart([50.0, half]) - half - corner.length()).abs() < 1e-9);
    }
}

/// Returns a bot without gravity and friction that flies like this, if it flies.
fn flyer(legs: Option<&[(f64, f64)]>) -> Bot {
    let mut bot = simulation::samples::runner();
    bot.approach = legs.map(approach);
    let body = &mut bot.character;
    (body.movement.gravity, body.movement.air_friction) = (0.0, 0.0);
    (body.hitbox.radius, body.hitbox.height) = (50.0, 180.0);
    bot
}

/// Pads are only there if all bots fly alike and nothing slows them down, because they throw everybody.
#[test]
fn all_bots_have_to_fly_alike() {
    let [one, other] = [2.0, 3.0].map(|time| [(time, 1000.0)]);
    let own = || flyer(Some(&one));
    let mut falls = own();
    falls.character.movement.gravity = 980.0;
    let mut slows = own();
    slows.character.movement.air_friction = 1.0;
    let mut large = own();
    large.character.hitbox.radius = 70.0;
    let flight = straight(&approach(&one)).expect("it is straight");
    for (second, expected) in [
        (own(), Some((flight, [50.0, 90.0]))),
        (large, Some((flight, [70.0, 90.0]))),
        (flyer(Some(&other)), None),
        (flyer(None), None),
        (falls, None),
        (slows, None),
    ] {
        let kinds = [own(), second].map(|bot| BotKind {
            name: String::new(),
            weight: 1.0,
            places: Vec::new(),
            profile: Some(Sourced::unsourced(bot)),
        });
        assert_eq!(common(&kinds.each_ref()), expected);
    }
}
