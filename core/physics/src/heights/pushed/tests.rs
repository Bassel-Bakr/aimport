//! Tests for pushed.

use super::samples::{JUMPS, gain, play_frames, pushed, sphere, sphere_with};
use super::{Key, Pushed};
use crate::heights::dice::Dice;
use crate::heights::look::assert_alike;
use contracts::scenario::profiles::{Bot, Held, Jumps, Range};

/// Lets a bot use its key for a time, and returns how often it pressed it and how long it held it
/// in each second.
fn use_key(bot: &Bot) -> [f64; 2] {
    let mut dice = Dice(5);
    let mut key = Key::new(bot, &mut dice);
    let [mut now, mut held, mut presses] = [0.0; 3];
    while now < 100_000.0 {
        let time = key.time_left();
        held += if key.is_held { time } else { 0.0 };
        now += time;
        presses += f64::from(u8::from(key.pass(time, &mut dice)));
    }
    [presses / now, held / now]
}

/// A bot without another pattern presses its key in every second interval, with a pause after
/// each, or by chance.
#[test]
fn keys_follow_the_pattern() {
    let pause = Range::new(0.5, 0.5);
    for (held, expected) in [
        (
            Held::InTurns {
                pause: Range::default(),
            },
            [1.0 / 3.0, 0.5],
        ),
        (Held::InTurns { pause }, [0.25, 0.375]),
        (Held::ByChance(0.25), [0.125, 0.25]),
    ] {
        let interval = Range::new(1.0, 2.0);
        let mut bot = sphere_with(Jumps { interval, held });
        bot.patterns.truncate(1);
        let found = use_key(&bot);
        let is_near = found
            .iter()
            .zip(expected)
            .all(|(one, two)| (one - two).abs() < 0.01);
        assert!(is_near, "{held:?}: {found:?} instead of {expected:?}");
    }
}

/// Each change to another pattern that chance leads to starts an interval with the other key, and a
/// pattern can have its own time. Patterns in their order change nothing.
#[test]
fn other_patterns_start_anew() {
    let interval = Range::new(100.0, 100.0);
    let held = Held::InTurns {
        pause: Range::default(),
    };
    let mut bot = sphere_with(Jumps { interval, held });
    bot.pattern_time = Range::new(2.0, 2.0);
    let by_chance = use_key(&bot)[0];
    assert!((by_chance - 1.0 / 6.0).abs() < 0.02, "{by_chance}");
    bot.patterns[1].value.time = Some(Range::new(5.0, 5.0));
    let with_own_time = use_key(&bot)[0];
    assert!((with_own_time - 1.0 / 9.0).abs() < 0.015, "{with_own_time}");
    bot.patterns_in_order = true;
    assert_eq!(use_key(&bot)[0], 0.005);
}

/// A pattern without jumps never holds the key.
#[test]
fn bots_without_jumps_do_not_press_the_key() {
    let mut bot = sphere();
    bot.patterns.iter_mut().for_each(|it| it.value.jumps = None);
    assert_eq!(use_key(&bot), [0.0; 2]);
}

/// Plays the sphere frame by frame: it holds its key in turns, and starts anew if it takes another
/// pattern.
fn play_slowly(pushed: &Pushed, runs: u64) -> Vec<f32> {
    let [mut next_key, mut next_pattern] = [0.0; 2];
    let (mut is_held, mut pattern) = (false, 0);
    play_frames(pushed, 1500.0, runs, |now, height, speed, dice| {
        if now == 0.0 {
            (is_held, next_key, next_pattern) = (false, 0.0, dice.span([3.0, 5.0]));
        }
        if now >= next_pattern {
            next_pattern = now + dice.span([3.0, 5.0]);
            let last = pattern;
            pattern = dice.pick(3);
            next_key = if pattern == last { next_key } else { now };
        }
        if now >= next_key {
            (is_held, next_key) = (!is_held, now + dice.span([1.0, 2.0]));
        }
        let up = if height - 31.0 < 486.0 { 400.0 } else { 0.0 };
        let down = if height + 31.0 > 1690.0 { 400.0 } else { 0.0 };
        gain(speed, up - down - 392.0 + if is_held { 640.0 } else { 0.0 })
    })
}

/// Plays the sphere frame by frame with jumps by chance: in the air at each new press after it has
/// landed, on the floor as long as it holds its key, and with a jetpack 0.8 s after the last jump.
fn jump_slowly(pushed: &Pushed, runs: u64) -> Vec<f32> {
    let [mut next_key, mut jumped] = [0.0; 2];
    let [mut is_held, mut has_landed] = [false; 2];
    play_frames(pushed, 1500.0, runs, |now, height, speed, dice| {
        if now == 0.0 {
            (is_held, has_landed, next_key, jumped) = (false, false, 0.0, -1.0);
        }
        let was_held = is_held;
        if now >= next_key {
            (is_held, next_key) = (dice.roll() < 0.4, now + dice.span([0.5, 1.0]));
        }
        let is_down = height <= 31.0;
        has_landed |= is_down;
        let speed = match (is_held, is_down) {
            (true, true) => 700.0,
            (true, false) if !was_held && has_landed => 900.0,
            _ => speed,
        };
        if is_held && (is_down || !was_held && has_landed) {
            jumped = now;
        }
        let lifts = is_held && now >= jumped + 0.8 && speed < 500.0;
        let up = if height - 31.0 < 486.0 { 400.0 } else { 0.0 };
        let down = if height + 31.0 > 1690.0 { 400.0 } else { 0.0 };
        gain(speed, up - down - 392.0 + if lifts { 250.0 } else { 0.0 })
    })
}

/// Bots that jump in the air move as in a player that goes frame by frame.
#[test]
fn jumping_bots_move_as_frame_by_frame() {
    let mut bot = sphere_with(Jumps {
        interval: Range::new(0.5, 1.0),
        held: Held::ByChance(0.4),
    });
    bot.patterns.truncate(1);
    bot.character.movement.jump_speed = Range::new(700.0, 700.0);
    bot.character.movement.keeps_jumping = true;
    let pushed = Pushed {
        lift: JUMPS,
        ..pushed(&bot)
    };
    let (mut dice, mut pattern) = (Dice(1), Vec::new());
    (0..600).for_each(|_| pushed.play(&mut dice, &mut pattern));
    let slow = jump_slowly(&pushed, 600);
    assert_alike(&pattern, &slow, pushed.bounds(), pushed.room);
}

/// The bot moves as in a player that goes frame by frame.
#[test]
fn pushed_bots_move_as_frame_by_frame() {
    let bot = sphere();
    let pushed = pushed(&bot);
    let (mut dice, mut pattern) = (Dice(1), Vec::new());
    (0..600).for_each(|_| pushed.play(&mut dice, &mut pattern));
    assert_alike(
        &pattern,
        &play_slowly(&pushed, 600),
        pushed.bounds(),
        pushed.room,
    );
}
