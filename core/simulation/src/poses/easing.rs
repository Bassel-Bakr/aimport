//! How a value goes from one end to the other.

use crate::SIMULATION;
use geometry::maths::Maths;
use std::f64::consts::{FRAC_PI_2, PI};

/// The shape of a way (0x142a149f0). The one that follows a curve of a file is missing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Easing {
    /// Always equally fast (0).
    #[default]
    Linear,
    /// Slow at both ends, by a cubic formula (1 and 2).
    Cubic,
    /// Slow at both ends, by a sine (3).
    Sine,
    /// Slow at both ends, by two powers with this exponent (4 to 7 have 2 to 5).
    Power(i32),
    /// Slow at the start, by a circle (8).
    CircleIn,
    /// Slow at the end, by a circle (9).
    CircleOut,
    /// Slow at both ends, by two circles (10).
    Circle,
    /// Slow at the start, by a power of 2 (11).
    DoublingIn,
    /// Slow at the end, by a power of 2 (12).
    DoublingOut,
    /// Slow at both ends, by two powers of 2 (13).
    Doubling,
}

impl Easing {
    /// Returns how far a value is after some share of the time.
    pub fn at(self, time: f64) -> f64 {
        let far = match self {
            Self::Linear => time,
            Self::Cubic => (SIMULATION.poses.cubic - 2.0 * time) * time * time,
            Self::Sine => ((time * PI - FRAC_PI_2).sine() + 1.0) * 0.5,
            Self::Power(exponent) => both_ways(time, |time| time.whole_power(exponent)),
            Self::CircleIn => circle(time),
            Self::CircleOut => 1.0 - circle(1.0 - time),
            Self::Circle => both_ways(time, circle),
            Self::DoublingIn => doubling(time),
            Self::DoublingOut => 1.0 - doubling(1.0 - time),
            Self::Doubling => both_ways(time, doubling),
        };
        far.clamp(0.0, 1.0)
    }
}

/// Goes one shape to the middle and the same one backwards to the end.
fn both_ways(time: f64, shape: impl Fn(f64) -> f64) -> f64 {
    if time < 0.5 {
        shape(2.0 * time) * 0.5
    } else {
        1.0 - shape(2.0 - 2.0 * time) * 0.5
    }
}

/// The height of a quarter of a circle.
fn circle(time: f64) -> f64 {
    1.0 - (1.0 - time * time).sqrt()
}

/// A power of 2 that is 1 at the end, and exactly 0 at the start.
fn doubling(time: f64) -> f64 {
    if time == 0.0 {
        return 0.0;
    }
    ((time - 1.0) * SIMULATION.poses.doublings).doubled()
}

/// A value on its way from one end to another (0x142a29220, 0x142a27b50, 0x142a28f00).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Fade {
    /// The shape of the way.
    easing: Easing,
    /// Both ends.
    ends: [f64; 2],
    /// How much of the time has passed, from 0 to 1.
    share: f64,
    /// How many seconds are left.
    left: f64,
    /// Where it is now.
    value: f64,
}

/// Returns the nearest number of 32 bits. The game counts soft changes with such numbers.
pub(super) fn single(value: f64) -> f64 {
    f64::from(value as f32)
}

impl Fade {
    /// Starts one that is at some value between its ends.
    pub fn new(easing: Easing, ends: [f64; 2], value: f64, length: f64) -> Self {
        let [start, end] = ends;
        let share = if start == end {
            1.0
        } else {
            single(single(value - start) / single(end - start)).clamp(0.0, 1.0)
        };
        let mut fade = Self {
            easing,
            ends,
            share,
            left: single(single(1.0 - share) * single(length)),
            value,
        };
        fade.value = fade.reached();
        if length <= 0.0 {
            fade.finish();
        }
        fade
    }

    /// Returns where it is now.
    pub fn value(&self) -> f64 {
        self.value
    }

    /// Tells whether it is at its end (0x142a25160).
    pub fn is_over(&self) -> bool {
        self.value == self.goal()
    }

    /// Lets some time pass.
    pub fn step(&mut self, time: f64) {
        if self.is_over() {
            return;
        }
        if self.left <= time {
            self.finish();
            return;
        }
        let pace = single(single(1.0 - self.share) / self.left);
        self.left = single(self.left - time);
        self.share = single(single(pace * time) + self.share).clamp(0.0, 1.0);
        self.value = self.reached();
    }

    /// Puts it at its end.
    fn finish(&mut self) {
        self.left = 0.0;
        self.share = 1.0;
        self.value = self.goal();
    }

    /// Returns where it is at the end.
    fn goal(&self) -> f64 {
        self.between(self.easing.at(1.0))
    }

    /// Returns where it is after the time that has passed.
    fn reached(&self) -> f64 {
        self.between(self.easing.at(self.share))
    }

    /// Returns the value at some part of the way.
    fn between(&self, far: f64) -> f64 {
        let [start, end] = self.ends;
        (end - start) * far + start
    }
}

#[cfg(test)]
mod tests;
