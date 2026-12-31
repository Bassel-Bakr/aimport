//! Tests for time lines, which send an update as they begin and still run for the whole frame after that (`PlayFromStart`, 0x143073010 and 0x143077b5b to 0x143077bbf, docs/app.md).

use super::*;
use crate::zones::gait::{Leader, Shrinking};
use crate::zones::glide::{Curve, Form, Side as Slow};

/// Returns the bot of a run.
fn actor<'s, 'a>(stage: &'s mut Stage<'a, Turning>) -> &'s mut Actor<'a, Turning> {
    &mut stage.slots[0].bot.as_mut().expect("it lives").actor
}

/// Lets some frames of a run go by, and returns how far its target is above its body after each of them.
fn raised(stage: &mut Stage<Turning>, start: f64, frames: usize) -> Vec<f64> {
    let mut now = start;
    let mut pass = |_| {
        let until = now + stage.beat;
        stage.grow(now);
        stage.step(now, None, &mut ());
        stage.fill(until, &mut ());
        stage.open(until + stage.beat);
        now = until;
        above(actor(stage))
    };
    (0..frames).map(&mut pass).collect()
}

/// Returns how far the target of a bot is above its body.
fn above(actor: &Actor<Turning>) -> f64 {
    actor.middle().z - actor.run.middle().z
}

/// Returns a bot that hangs so high in the air.
fn hanging(height: f64) -> (Bot, Map) {
    let (mut bot, mut map) = (resting(), map(&[]));
    bot.character.movement.gravity = 0.0;
    map.spawn_groups[0].areas[0].position.z = height;
    (bot, map)
}

/// A flight goes twice as far in the frame in which it begins: once as its time line begins, and once as that runs in the same frame (77934 and 77967 in `AB_M_BOT`). If its speed grows, the second
/// step is already a faster one.
#[test]
fn flights_go_two_steps_in_their_first_frame() {
    let (bot, map) = hanging(500.0);
    for (rate, is_scaled) in RATES
        .into_iter()
        .flat_map(|rate| [1.0, 0.0].map(|is_scaled| (rate, is_scaled)))
    {
        let change = |manner: &mut Manner<Turning>| {
            let settings = [
                ("up.weight", 1.0),
                ("up.time.min", 100.0),
                ("up.time.max", 100.0),
                ("up.speed.min", 300.0),
                ("up.acceleration", 3000.0),
                ("is_scaled", is_scaled),
                ("is_blind", 1.0),
            ];
            manner.wings = Some(Arc::new(FLIGHT.wings(&settings)));
        };
        let heights = staged((bot.clone(), &map), rate, change, |stage, now| {
            raised(stage, now, (0.25 * rate) as usize)
        });
        let first = heights.iter().position(|height| *height > 0.0);
        let first = first.expect("it flies");
        let gain = if is_scaled == 0.0 {
            300.0 * 3000.0 * 2.0 / 1000.0
        } else {
            3000.0
        };
        let after = |steps: u32| {
            let speeds = (1..=steps).map(|step| (gain * f64::from(step) / rate).min(300.0));
            speeds.sum::<f64>() / rate
        };
        for (frame, steps) in [(first, 2), (first + 1, 3), (first + 2, 4)] {
            let (found, expected) = (heights[frame], after(steps));
            assert!(
                (found - expected).abs() < 1e-3,
                "{frame} at {rate}: {found} and not {expected}"
            );
        }
    }
}

/// A flight that begins because a new bot finds the floor too close with its first own step goes both steps in the frame in which it appears, because the time lines that this switches on still run in it
/// (0x142d60613). The looks to the sides of that frame begin where the target was before, so they still find a wall that is only there (`CheckWallDistance` 76265 in `AB_M_BOT`).
#[test]
fn flights_can_begin_as_a_bot_appears() {
    let (bot, mut map) = hanging(500.0);
    map.solids.push(plate(
        Point::new(0.0, 0.0, 420.0),
        2000.0,
        Rotation::default(),
    ));
    map.solids.push(Solid {
        shape: Shape::Box,
        position: Point::new(0.0, 200.0, 500.0),
        rotation: Rotation::default(),
        size: Point::new(2000.0, 100.0, 20.0),
        surface: Surface::Wall,
    });
    for rate in RATES {
        let change = |manner: &mut Manner<Turning>| {
            let settings = [
                ("up.weight", 1.0),
                ("up.time.min", 100.0),
                ("up.time.max", 100.0),
                ("up.speed.min", 100.0 * rate),
                ("up.acceleration", 1e9),
                ("is_scaled", 1.0),
                ("floor.range", 50.0),
                ("floor.sight", 50.0),
            ];
            manner.wings = Some(Arc::new(FLIGHT.wings(&settings)));
            let sides = ["left.range", "left.sight", "right.range", "right.sight"];
            let sides = sides.map(|name| (name, 150.0));
            manner.legs = walk(&[striding(5.0, 5.0), sides.to_vec()].concat());
        };
        staged((bot.clone(), &map), rate, change, |stage, _| {
            let bot = actor(stage);
            assert!((above(bot) - 200.0).abs() < 1e-3, "{rate}: {}", above(bot));
            let close = bot.legs.as_ref().expect("it walks").close();
            assert!(close[0] || close[1], "{rate}: {close:?}");
        });
    }
}

/// A size that follows the health is worked out twice as the bot appears, each time with a frame of 0.05 s: as its time line begins and as that runs (58112 and 5800 in `AB_M_BOT`). That only shows without
/// any health. A whole health below 0 is a share of 1 of itself (58265).
#[test]
fn sizes_follow_the_health_at_once() {
    let step = |size: f64| size + (0.5 - size) * 5.0 * 0.05;
    let cases = [(100.0, 1.0), (0.0, step(step(1.0))), (-5.0, 1.0)];
    for (health, expected) in cases {
        let (mut bot, map) = hanging(500.0);
        bot.character.health = health;
        let change = |manner: &mut Manner<Turning>| {
            let mut own = gait();
            own.shrinking = Some(Shrinking {
                leader: Leader::Health,
                smallest: 0.5,
                pace: Following {
                    share: 5.0,
                    close: 1e-8,
                },
            });
            manner.gait = Some(Arc::new(own));
        };
        let size = staged((bot, &map), 240.0, change, |stage, _| actor(stage).scale);
        assert!((size - expected).abs() < 1e-6, "{health}: {size}");
    }
}

/// A target whose way goes by a power of 0 is at its end as soon as that begins, and not only as its time line runs (`Fly_TL_Linear` 8769 and 75489 in `AB_M_BOT`). With any other power, it does not move
/// before that.
#[test]
fn ways_with_a_power_of_nothing_are_over_at_once() {
    let (bot, map) = hanging(500.0);
    for (power, expected) in [(0.0, 200.0), (2.0, 0.0), (-1.0, 0.0)] {
        let change = |manner: &mut Manner<Turning>| {
            manner.acts = act(Cue::Hit, Deed::Glide(always(200.0)));
            manner.glider = Some(Glider {
                speed: Some(400.0),
                shortest: 0.0,
                ends: [1.0; 2],
                curve: Some(Curve::Eased(Form::Power(power), Slow::Start)),
                is_whole: false,
                ranges: [0.0; 2],
                shares: [f64::INFINITY; 2],
                turns: true,
            });
        };
        staged((bot.clone(), &map), 240.0, change, |stage, now| {
            let bot = actor(stage);
            bot.acts.hear(Cue::Hit, now);
            bot.finish_acts(now, true);
            assert_eq!(above(bot), expected, "{power}");
        });
    }
}
