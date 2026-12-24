//! Tests for the jetpack.

use super::*;
use crate::reaction::samples::FORMULA;
use crate::reaction::samples::JUMPING;
use crate::reaction::samples::TUNED;
use physics::heights::look::assert_alike;
use physics::heights::pushed::samples::gain;
use physics::heights::pushed::samples::play_frames;
use physics::heights::pushed::samples::pushed;
use physics::heights::pushed::samples::sphere;

/// Plays some settings frame by frame. The timer for the next stop goes on if the ceiling has
/// stopped the jetpack.
fn play_slowly(settings: &Settings, runs: u64) -> Vec<f32> {
    let bot = sphere();
    let pushed = pushed(&bot);
    let (mut force, mut start, mut stop) = (None, 0.0, f64::INFINITY);
    play_frames(
        &pushed,
        settings.terminal,
        runs,
        |now, height, speed, dice| {
            if now == 0.0 {
                (force, start, stop) = (None, dice.span(settings.off), f64::INFINITY);
            }
            let is_low = height - 31.0 < settings.floor;
            let starts = now >= start && dice.roll() < settings.starts;
            if now >= stop {
                if dice.roll() < settings.stops {
                    (force, start, stop) = (None, now + dice.span(settings.off), f64::INFINITY);
                } else {
                    stop = now + dice.span(settings.on);
                }
            }
            let jumps = force.is_none() && (is_low || starts);
            if jumps {
                force = Some(dice.span(settings.force));
                (start, stop) = (f64::INFINITY, now + dice.span(settings.on));
            } else if now >= start {
                start = now + dice.span(settings.off);
            }
            let is_high = height + 31.0 > 2176.0 - settings.ceiling;
            if force.is_some() && settings.ceiling > 0.0 && is_high {
                (force, start) = (None, now + dice.span(settings.off));
            }
            let has_room = |jump: &Jump| height + 31.0 <= 2176.0 - jump.ceiling;
            let jump = settings.jump.filter(|jump| jumps && has_room(jump));
            let speed = jump.map_or(speed, |jump| jump.speed);
            let braked = if force.is_some() && speed < 0.0 {
                gain(speed, -speed * settings.braking)
            } else {
                speed
            };
            let lifted = gain(braked, force.unwrap_or(0.0)).min(settings.fastest);
            gain(
                if force.is_some() { lifted } else { speed },
                -settings.gravity,
            )
        },
    )
}

/// The jetpack of the game moves its bot as in a player that goes frame by frame.
#[test]
fn jetpacks_move_bots_as_frame_by_frame() {
    let bot = sphere();
    let pushed = pushed(&bot);
    for settings in [FORMULA, TUNED, JUMPING] {
        let (mut dice, mut pattern) = (Dice(1), Vec::new());
        for _ in 0..600 {
            settings.play(pushed.bounds(), pushed.start, &mut dice, &mut pattern);
        }
        let slow = play_slowly(&settings, 600);
        assert_alike(&pattern, &slow, pushed.bounds(), pushed.room);
    }
}
