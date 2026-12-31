//! Tests for targets that fly away from their bodies.

use super::*;

/// A target that flies evenly, and turns around close to floors and ceilings.
const EVEN: Glider = Glider {
    speed: Some(100.0),
    shortest: 50.0,
    ends: [1.0; 2],
    curve: None,
    is_whole: false,
    ranges: [20.0; 2],
    shares: [f64::INFINITY; 2],
    turns: true,
};

/// Lets a target fly for some seconds between a floor and a ceiling that are so far away, and returns how far up its way has put it then.
fn fly(glider: &Glider, glide: &mut Glide, [down, up]: [f64; 2], time: f64) -> f64 {
    let mut dice = Dice(3);
    let mut height = 0.0;
    for _ in 0..(time / SIMULATION.play.beat).round() as usize {
        glide.begin_frame();
        height = glide.fly(glider, SIMULATION.play.beat).unwrap_or(height);
        let room = [down + height, up - height];
        glide.look(glider, room, (height, 400.0), &mut dice);
        height = glide.fly(glider, SIMULATION.play.beat).unwrap_or(height);
    }
    height
}

/// A way takes as long as the speed needs for it, and one that is too short is as long as the shortest one.
#[test]
fn ways_take_their_time() {
    let after = |way, time| {
        let mut glide = Glide::default();
        glide.begin(&EVEN, way, 0.0, 400.0);
        fly(&EVEN, &mut glide, [1e6; 2], time)
    };
    for (way, time, wanted) in [
        (300.0, 1.5, 150.0),
        (300.0, 4.0, 300.0),
        (-300.0, 1.5, -150.0),
        (10.0, 1.0, 50.0),
        (-10.0, 1.0, -50.0),
    ] {
        let found = after(way, time);
        assert!((found - wanted).abs() < 0.5, "{way} {time} {found}");
    }
}

/// One without its own speed is as fast as its body.
#[test]
fn the_body_can_give_the_speed() {
    let glider = Glider {
        speed: None,
        ..EVEN
    };
    let mut glide = Glide::default();
    glide.begin(&glider, 800.0, 0.0, 400.0);
    let found = fly(&glider, &mut glide, [1e6; 2], 1.0);
    assert!((found - 400.0).abs() < 0.5, "{found}");
}

/// Another way replaces the last one, unless each has to end first.
#[test]
fn some_ways_have_to_end() {
    for (is_whole, wanted) in [(false, 0.0), (true, 200.0)] {
        let glider = Glider { is_whole, ..EVEN };
        let mut glide = Glide::default();
        glide.begin(&glider, 300.0, 0.0, 400.0);
        let first = fly(&glider, &mut glide, [1e6; 2], 1.0);
        glide.begin(&glider, -300.0, first, 400.0);
        let found = fly(&glider, &mut glide, [1e6; 2], 1.0);
        assert!((found - wanted).abs() < 0.5, "{is_whole} {found}");
    }
}

/// A ceiling that is too close turns a target around, and so does a floor.
#[test]
fn floors_and_ceilings_turn_targets_around() {
    for (way, room) in [(300.0, [1e6, 100.0]), (-300.0, [100.0, 1e6])] {
        let mut glide = Glide::default();
        glide.begin(&EVEN, way, 0.0, 400.0);
        let half = fly(&EVEN, &mut glide, room, 0.75);
        assert!((half - way / 4.0).abs() < 0.5, "{half}");
        let mut glide = Glide::default();
        glide.begin(&EVEN, way, 0.0, 400.0);
        let end = fly(&EVEN, &mut glide, room, 5.0);
        assert!(end * way.signum() < 81.0, "{end}");
    }
}

/// A target that starts too close to a floor and has not flown yet begins a way that never ends.
#[test]
fn ways_without_a_length_never_end() {
    for (is_whole, moves) in [(true, false), (false, true)] {
        let glider = Glider { is_whole, ..EVEN };
        let mut glide = Glide::default();
        fly(&glider, &mut glide, [0.0, 1e6], 0.1);
        glide.begin(&glider, 300.0, 0.0, 400.0);
        let found = fly(&glider, &mut glide, [0.0, 1e6], 0.5);
        assert_eq!(found > 0.0, moves, "{found}");
    }
}
