//! Moves the bodies of several runs at once, frame by frame.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::PHYSICS;
use crate::numbers::Clock;
use geometry::maths::Maths;
use std::{array, ops};

use super::{Body, Course, LANES, Lanes, Rise, Rule, Tape, Way};

use crate::heights::dice::Dice;

impl Course {
    /// Plays some groups of runs, each with a new rule, and writes them to a tape.
    pub fn play<R: Rule>(
        &self,
        tape: &mut Tape,
        body: &Body,
        groups: ops::Range<usize>,
        rule: impl Fn(Dice) -> R,
    ) {
        let offset = self.gauge.offset() as f32;
        let Clock {
            length,
            sample,
            frames,
            frame: time,
            ..
        } = PHYSICS.clock;
        for group in groups {
            let runs: Lanes<_> = array::from_fn(|lane| self.runs[group * LANES + lane]);
            let mut rules = runs.map(|(seed, _)| rule(Dice(seed)));
            let mut walkers = Walkers::new(body, runs.map(|(_, start)| start as f32));
            let first = tape.distances.len();
            tape.distances.resize(first + LANES * length, 0.0);
            let sides = &self.sides[group * frames..][..frames];
            for (index, sides) in sides.chunks(sample).enumerate() {
                for (lane, away) in walkers.away.iter().enumerate() {
                    tape.distances[first + lane * length + index] = away - offset;
                }
                for (frame, sides) in (index * sample..).zip(sides) {
                    let now = frame as f64 * time;
                    let rises = self.rises.get(group * frames + frame);
                    let rises = rises.copied().unwrap_or([Rise::NONE; LANES]);
                    let ways = array::from_fn(|lane| {
                        let away = walkers.away[lane].hypotenuse(rises[lane].above);
                        rules[lane].way(frame, now, f64::from(away))
                    });
                    walkers.step(ways, *sides, rises.map(|rise| rise.stands));
                }
            }
            tape.ways_aside += walkers
                .ways_aside
                .iter()
                .copied()
                .map(f64::from)
                .sum::<f64>();
        }
    }
}

/// The bodies of a group of runs, which move around the player. The direction away from the player is the
/// first one of their own, and that to the side is the second one.
#[derive(Debug)]
pub(super) struct Walkers {
    /// Their distances from the player.
    pub(super) away: Lanes<f32>,
    /// Their speeds in both directions.
    pub(super) speed: [Lanes<f32>; 2],
    /// How far they have moved to the sides.
    pub(super) ways_aside: Lanes<f32>,
    /// The direction of the keys for each [`Way`], with the one side, none, and the other one.
    keys: [[[f32; 2]; 3]; 3],
    /// The highest speed for each [`Way`].
    speeds: [f32; 3],
    /// The speed that they gain in a frame.
    gain: f32,
    /// The share of their speed that friction turns in a frame.
    turned: f32,
    /// The share of their speed that is left after a frame without a key.
    kept: f32,
    /// The speed that they lose besides in such a frame.
    lost: f32,
    /// The speed that they gain in a frame while they fall, and that while they are slow.
    falling_gains: [f32; 2],
    /// The share of their speed that is left after a frame in which they fall and are too fast.
    falling_kept: f32,
    /// The speed below which they are slow.
    slow: f32,
    /// Seconds of a frame.
    frame: f32,
    /// Square of the shortest length.
    least: f32,
}

impl Walkers {
    /// Returns bodies that start without speed.
    pub(super) fn new(body: &Body, away: Lanes<f32>) -> Self {
        let frame = PHYSICS.clock.frame;
        let [ahead, back] = body.parts;
        let keys = [(-1.0, ahead), (0.0, 1.0), (1.0, back)].map(|(way, part)| {
            let part = way * part;
            let length = part.hypotenuse(1.0);
            let keys = [
                [part / length, -1.0 / length],
                [way, 0.0],
                [part / length, 1.0 / length],
            ];
            keys.map(|keys| keys.map(|key| key as f32))
        });
        Self {
            away,
            speed: [[0.0; LANES]; 2],
            ways_aside: [0.0; LANES],
            keys,
            speeds: body.speeds.map(|speed| speed as f32),
            gain: (body.acceleration * frame) as f32,
            turned: (body.friction * frame).min(1.0) as f32,
            kept: (1.0 - body.braking * frame).max(0.0) as f32,
            lost: (body.deceleration * frame) as f32,
            falling_gains: [body.falling.acceleration, body.falling.slow]
                .map(|gain| (gain * frame) as f32),
            falling_kept: (1.0 - body.falling.braking * frame).max(0.0) as f32,
            slow: PHYSICS.walking.slow as f32,
            frame: frame as f32,
            least: PHYSICS.distances.shortest * PHYSICS.distances.shortest,
        }
    }

    /// Moves for a frame, in which each stands or falls. Each step is worked out for all runs, so the compiler can do that at once.
    #[inline]
    pub(super) fn step(&mut self, ways: Lanes<Way>, sides: Lanes<i8>, stands: Lanes<bool>) {
        let Self { frame, least, .. } = *self;
        let lengths = |one: &Lanes<f32>, other: &Lanes<f32>| lengths(one, other, least);
        let keys = each(|lane| self.keys[ways[lane] as usize][(sides[lane] + 1) as usize]);
        let most = each(|lane| self.speeds[ways[lane] as usize]);
        let [along, aside] = [0, 1].map(|part| each(|lane| keys[lane][part]));
        let [out, round] = self.speed;
        let old = lengths(&out, &round);
        let too_fast = PHYSICS.walking.too_fast as f32;
        let is_too_fast = |speed: f32, most: f32| speed * speed > most * most * too_fast;
        let braked = each(|lane| {
            let leads_on = along[lane] * out[lane] + aside[lane] * round[lane] > 0.0;
            let least = if leads_on { most[lane] } else { 0.0 };
            if is_too_fast(old[lane], most[lane]) {
                (old[lane] * self.falling_kept).max(least)
            } else {
                old[lane]
            }
        });
        let most = each(|lane| {
            if !stands[lane] && is_too_fast(braked[lane], most[lane]) {
                braked[lane]
            } else {
                most[lane]
            }
        });
        let slowed = each(|lane| {
            if stands[lane] {
                (old[lane] * self.kept - self.lost).max(0.0) / old[lane]
            } else {
                braked[lane] / old[lane]
            }
        });
        let [gain, gain_if_slow] = self.falling_gains;
        let gain = each(|lane| match stands[lane] {
            true => self.gain,
            false if old[lane] < self.slow => gain_if_slow,
            false => gain,
        });
        let pull = |speed: &Lanes<f32>, key: &Lanes<f32>| {
            each(|lane| {
                let turned = (speed[lane] - key[lane] * old[lane]) * self.turned;
                let kept = if stands[lane] {
                    speed[lane] - turned
                } else {
                    speed[lane] * (braked[lane] / old[lane])
                };
                kept + key[lane] * gain[lane]
            })
        };
        let rests = each(|lane| along[lane] == 0.0 && aside[lane] == 0.0);
        let [pulled_out, pulled_round] = [pull(&out, &along), pull(&round, &aside)];
        let out = each(|lane| {
            if rests[lane] {
                out[lane] * slowed[lane]
            } else {
                pulled_out[lane]
            }
        });
        let round = each(|lane| {
            if rests[lane] {
                round[lane] * slowed[lane]
            } else {
                pulled_round[lane]
            }
        });
        let new = lengths(&out, &round);
        let scale = each(|lane| (most[lane] / new[lane]).min(1.0));
        let [out, round] = [
            each(|lane| out[lane] * scale[lane]),
            each(|lane| round[lane] * scale[lane]),
        ];
        let [ahead, beside] = [
            each(|lane| self.away[lane] + out[lane] * frame),
            each(|lane| round[lane] * frame),
        ];
        self.away = lengths(&ahead, &beside);
        let [cos, sin] = [
            each(|lane| ahead[lane] / self.away[lane]),
            each(|lane| beside[lane] / self.away[lane]),
        ];
        self.speed = [
            each(|lane| out[lane] * cos[lane] + round[lane] * sin[lane]),
            each(|lane| round[lane] * cos[lane] - out[lane] * sin[lane]),
        ];
        self.ways_aside = each(|lane| self.ways_aside[lane] + beside[lane].abs());
    }
}

/// Works out something for each run that is played at once.
#[inline(always)]
fn each<T>(work: impl Fn(usize) -> T) -> Lanes<T> {
    array::from_fn(work)
}

/// Returns the lengths of ways with two parts, whose squares are never below the least one.
#[inline(always)]
fn lengths(one: &Lanes<f32>, other: &Lanes<f32>, least: f32) -> Lanes<f32> {
    each(|lane| {
        let square = one[lane] * one[lane] + other[lane] * other[lane];
        square.max(least).sqrt()
    })
}
