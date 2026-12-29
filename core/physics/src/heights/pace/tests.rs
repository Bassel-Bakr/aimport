//! Tests for bots whose level speed counts for the limit of their whole speed.

use crate::PHYSICS;
use crate::heights::dice::Dice;
use crate::heights::pushed::samples::{pushed, sphere};
use crate::heights::pushed::{Braked, Pushed};
use contracts::scenario::profiles::{Bot, Drag, Range, Swing};

/// Returns the fastest way up or down of a target between two moments, in cm/s, which strafes with this speed and has such a limit for its whole speed.
fn fastest(speed: f64, limit: Option<f64>) -> f64 {
    let mut bot: Bot = sphere();
    let movement = &mut bot.character.movement;
    (movement.speed, movement.acceleration, movement.air_control) = (speed, 100_000.0, 1.0);
    let time = Range::new(0.5, 1.0);
    for pattern in &mut bot.patterns {
        pattern.value.sideways = Some(Swing {
            there: time,
            back: time,
            ..Swing::default()
        });
    }
    let free = pushed(&bot);
    let braked = limit.map(|speed| Braked {
        drag: Drag { speed, rate: 10.0 },
        movement: &bot.character.movement,
        lift: free.lift,
    });
    let pushed = Pushed { braked, ..free };
    let (mut dice, mut pattern) = (Dice(3), Vec::new());
    (0..20).for_each(|_| pushed.play(&mut dice, &mut pattern));
    let runs = pattern.chunks(PHYSICS.clock.length);
    let steps = runs.flat_map(|run| {
        run.windows(2)
            .map(|pair| f64::from((pair[1] - pair[0]).abs()))
    });
    steps.fold(0.0, f64::max) / PHYSICS.clock.step
}

/// A target that strafes with 960 of 1000 cm/s has 280 left for its way up and down, because all directions count together. One that stands still has all of them.
#[test]
fn level_speed_uses_up_the_limit() {
    let [still, strafing] = [0.0, 960.0].map(|speed| fastest(speed, Some(1000.0)));
    assert!((900.0..1010.0).contains(&still), "{still}");
    assert!((250.0..420.0).contains(&strafing), "{strafing}");
    assert!(fastest(960.0, None) > 900.0);
}
