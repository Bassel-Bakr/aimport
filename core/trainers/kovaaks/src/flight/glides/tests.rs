//! Tests for players who only glide.

use super::*;
use geometry::maths::Maths;
use geometry::solid::{Shape, Solid, Surface};

/// Returns a rink around a bot at 0 whose wall has some equal sides at a distance of 500.
fn rink(sides: usize) -> Rink {
    let side = |index: usize| {
        let angle = index as f64 / sides as f64 * std::f64::consts::TAU;
        let out = [angle.cosine(), angle.sine()];
        let right = [-out[1], out[0]];
        let back = out.map(|part| -part);
        let left = right.map(|part| -part);
        vec![(out, 520.0), (back, -500.0), (right, 90.0), (left, 90.0)]
    };
    let screen = Solid {
        shape: Shape::Tube(0.9),
        position: Point::default(),
        rotation: Rotation::default(),
        size: Point::new(1120.0, 1120.0, 200.0),
        surface: Surface::Wall,
    };
    Rink {
        walls: (0..sides).map(side).collect(),
        screens: Obstacles::new([&screen]),
        pushers: vec![Pusher {
            place: Point::default(),
            interval: 0.2,
            speed: 2000.0,
            reach: 512.0,
            push: 45.0,
        }],
        floor: -48.0,
        radius: 16.0,
    }
}

/// The pushes make up for what the bends of the wall take away, so the speed stays about the same,
/// and zones all around lead along the wall.
#[test]
fn explosions_keep_the_player_gliding() {
    let rink = rink(24);
    let round = rink
        .round([0.0, 450.0], [1.0, 0.0])
        .expect("the player goes round");
    let speed = mean_speed(&round);
    assert!((700.0..1100.0).contains(&speed), "{speed}");
    let gates = gates(&round);
    assert!((25..40).contains(&gates.len()), "{}", gates.len());
    for gate in &gates {
        let Effect::Launch(launch) = rink.zone(gate, speed).effect else {
            panic!("a zone gives a speed");
        };
        let out = Point::new(gate.place[0], gate.place[1], 0.0).unit();
        assert!(launch.way.dot(out) > 0.0, "{gate:?}");
        assert!(launch.way.cross(out).z > 0.9, "{gate:?}");
    }
}

/// Without explosions, nothing keeps the player going.
#[test]
fn bends_slow_the_player_down() {
    let mut rink = rink(24);
    rink.pushers.clear();
    let last = rink.play([0.0, 450.0], [1.0, 0.0]).pop().expect("it moves");
    assert!(last.speed[0].hypotenuse(last.speed[1]) < 200.0, "{last:?}");
}

/// Only a character without any friction, acceleration and jump glides.
#[test]
fn only_free_characters_glide() {
    let free = Movement {
        speed: 1000.0,
        gravity: 800.0,
        friction: 0.0,
        acceleration: 0.0,
        braking_deceleration: 0.0,
        jump_speed: Range::default(),
        ..Movement::default()
    };
    assert!(glides(&free));
    assert!(!glides(&Movement {
        friction: 4.0,
        ..free.clone()
    }));
    assert!(!glides(&Movement {
        acceleration: 1.0,
        ..free
    }));
}
