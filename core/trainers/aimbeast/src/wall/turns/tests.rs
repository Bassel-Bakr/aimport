//! Tests for how a new bot may turn around at walls.

use crate::wall::turns::is_thrown_back;
use physics::heights::pushed::samples::sphere;

/// Only bots in the air are thrown back by walls.
#[test]
fn only_bots_in_the_air_bounce() {
    let mut bot = sphere();
    let movement = &mut bot.character.movement;
    (movement.speed, movement.gravity, movement.flight) = (500.0, 1.0, None);
    bot.character.knockback = 0.0;
    for pattern in &mut bot.patterns {
        pattern.value.jumps = None;
    }
    assert!(!is_thrown_back(&bot));
    bot.character.movement.bounces = true;
    assert!(!is_thrown_back(&bot), "it walks");
    bot.character.movement.gravity = 0.0;
    assert!(is_thrown_back(&bot));
    bot.character.movement.speed = 0.0;
    assert!(!is_thrown_back(&bot), "it is still");
}
