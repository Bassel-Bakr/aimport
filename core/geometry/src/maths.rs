//! The functions for angles, powers and lengths of all simulations, from the crate `libm` (docs/web.md, "The same run").
//!
//! Rust takes its own ones from the system, and they round some results in another way in a browser than in the program. Bots that turn by chance make such a
//! difference larger, until they are somewhere else. `sqrt`, `floor`, `round` and the like are exact everywhere, so those of Rust stay in use.
//!
//! The games use 32 bits and the functions of Windows for that (`sinf`, `atan2f`). These are nearly always the exact result, rounded. So numbers of 32 bits get the
//! result of 64 bits here, which is much closer to the games than `libm` with 32 bits.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use std::ops::MulAssign;

/// These functions for numbers of 32 and of 64 bits. Their names differ from those of Rust, which would take the place of these otherwise.
pub trait Maths: Copy {
    /// Returns the sine of an angle (`sin`).
    #[must_use]
    fn sine(self) -> Self;

    /// Returns the cosine of an angle (`cos`).
    #[must_use]
    fn cosine(self) -> Self;

    /// Returns both (`sin_cos`).
    #[must_use]
    fn sine_cosine(self) -> (Self, Self);

    /// Returns the tangent of an angle (`tan`).
    #[must_use]
    fn tangent(self) -> Self;

    /// Returns the angle with a sine (`asin`).
    #[must_use]
    fn arcsine(self) -> Self;

    /// Returns the angle with a cosine (`acos`).
    #[must_use]
    fn arccosine(self) -> Self;

    /// Returns the angle with a tangent (`atan`).
    #[must_use]
    fn arctangent(self) -> Self;

    /// Returns the angle of a way that is so long to one side, and so long ahead (`atan2`).
    #[must_use]
    fn arctangent_over(self, ahead: Self) -> Self;

    /// Returns the length of a way that has another part at a right angle to this one (`hypot`).
    #[must_use]
    fn hypotenuse(self, other: Self) -> Self;

    /// Returns the power of e with this exponent (`exp`).
    #[must_use]
    fn exponential(self) -> Self;

    /// Returns the power of 2 with this exponent (`exp2`).
    #[must_use]
    fn doubled(self) -> Self;

    /// Returns the power of e with this exponent, less 1 (`exp_m1`).
    #[must_use]
    fn exponential_less_one(self) -> Self;

    /// Returns the exponent that makes this number out of e (`ln`).
    #[must_use]
    fn logarithm(self) -> Self;

    /// Returns the exponent that makes this number and 1 out of e (`ln_1p`).
    #[must_use]
    fn logarithm_with_one(self) -> Self;

    /// Returns a power of this number (`powf`).
    #[must_use]
    fn power(self, exponent: Self) -> Self;

    /// Returns a power of this number whose exponent is whole (`powi`). It multiplies in a fixed order: with the number, its square, the square of that and so on.
    #[must_use]
    fn whole_power(self, exponent: i32) -> Self;
}

/// Returns 2 to the power of a whole number.
const fn two_to(exponent: i32) -> f64 {
    f64::from_bits(((f64::MAX_EXP - 1 + exponent) as u64) << (f64::MANTISSA_DIGITS - 1))
}

/// The number of bits in the lower half of a number.
const HALF: i32 = 27;

/// The power of 2 from which on a number is large enough that its square loses nothing at its lower end.
const LEAST: i32 = -450;

/// The power of 2 below which a number is small enough for its square.
const MOST: i32 = 511;

/// The power of 2 by which a length is so many times as long as another one that it hides that.
const FAR: i32 = 64;

/// Returns the square of a number, and what is lost there by rounding.
#[inline]
fn squared(number: f64) -> (f64, f64) {
    let split = number * const { two_to(HALF) + 1.0 };
    let high = number - split + split;
    let low = number - high;
    let square = number * number;
    (square, high * high - square + 2.0 * high * low + low * low)
}

/// Multiplies a number with a factor as often as an exponent says.
#[inline]
fn multiplied<T: Copy + MulAssign>(mut factor: T, mut number: T, mut exponent: u32) -> T {
    while exponent > 0 {
        if exponent % 2 == 1 {
            number *= factor;
        }
        exponent /= 2;
        factor *= factor;
    }
    number
}

/// Those of `libm`.
impl Maths for f64 {
    /// Returns the sine.
    fn sine(self) -> Self {
        libm::sin(self)
    }

    /// Returns the cosine.
    fn cosine(self) -> Self {
        libm::cos(self)
    }

    /// Returns the tangent.
    fn tangent(self) -> Self {
        libm::tan(self)
    }

    /// Returns the angle with this sine.
    fn arcsine(self) -> Self {
        libm::asin(self)
    }

    /// Returns the angle with this cosine.
    fn arccosine(self) -> Self {
        libm::acos(self)
    }

    /// Returns the angle with this tangent.
    fn arctangent(self) -> Self {
        libm::atan(self)
    }

    /// Returns the power of e.
    fn exponential(self) -> Self {
        libm::exp(self)
    }

    /// Returns the power of 2.
    fn doubled(self) -> Self {
        libm::exp2(self)
    }

    /// Returns the power of e, less 1.
    fn exponential_less_one(self) -> Self {
        libm::expm1(self)
    }

    /// Returns the exponent of e.
    fn logarithm(self) -> Self {
        libm::log(self)
    }

    /// Returns the exponent of e for this number and 1.
    fn logarithm_with_one(self) -> Self {
        libm::log1p(self)
    }

    /// Returns both.
    fn sine_cosine(self) -> (Self, Self) {
        libm::sincos(self)
    }

    /// Returns the angle of a way.
    fn arctangent_over(self, ahead: Self) -> Self {
        libm::atan2(self, ahead)
    }

    /// Returns the length of a way. These are the steps of `libm::hypot`, which it only takes itself for numbers of unusual sizes, because a call would take longer than all of them.
    #[inline]
    fn hypotenuse(self, other: Self) -> Self {
        let [one, two] = [self.abs(), other.abs()];
        let (long, short) = if one < two { (two, one) } else { (one, two) };
        if short == 0.0 {
            return long;
        }
        let is_usual = short >= const { two_to(LEAST) }
            && long < const { two_to(MOST) }
            && long < short * const { two_to(FAR) };
        if !is_usual {
            return libm::hypot(self, other);
        }
        let [(long, long_rest), (short, short_rest)] = [long, short].map(squared);
        (short_rest + long_rest + short + long).sqrt()
    }

    /// Returns the power.
    fn power(self, exponent: Self) -> Self {
        libm::pow(self, exponent)
    }

    /// Returns the whole power.
    #[inline]
    fn whole_power(self, exponent: i32) -> Self {
        let power = multiplied(self, 1.0, exponent.unsigned_abs());
        if exponent < 0 { power.recip() } else { power }
    }
}

/// Those of 64 bits, rounded.
impl Maths for f32 {
    /// Returns the sine.
    fn sine(self) -> Self {
        f64::from(self).sine() as Self
    }

    /// Returns the cosine.
    fn cosine(self) -> Self {
        f64::from(self).cosine() as Self
    }

    /// Returns the tangent.
    fn tangent(self) -> Self {
        f64::from(self).tangent() as Self
    }

    /// Returns the angle with this sine.
    fn arcsine(self) -> Self {
        f64::from(self).arcsine() as Self
    }

    /// Returns the angle with this cosine.
    fn arccosine(self) -> Self {
        f64::from(self).arccosine() as Self
    }

    /// Returns the angle with this tangent.
    fn arctangent(self) -> Self {
        f64::from(self).arctangent() as Self
    }

    /// Returns the power of e.
    fn exponential(self) -> Self {
        f64::from(self).exponential() as Self
    }

    /// Returns the power of 2.
    fn doubled(self) -> Self {
        f64::from(self).doubled() as Self
    }

    /// Returns the power of e, less 1.
    fn exponential_less_one(self) -> Self {
        f64::from(self).exponential_less_one() as Self
    }

    /// Returns the exponent of e.
    fn logarithm(self) -> Self {
        f64::from(self).logarithm() as Self
    }

    /// Returns the exponent of e for this number and 1.
    fn logarithm_with_one(self) -> Self {
        f64::from(self).logarithm_with_one() as Self
    }

    /// Returns both.
    fn sine_cosine(self) -> (Self, Self) {
        let (sine, cosine) = f64::from(self).sine_cosine();
        (sine as Self, cosine as Self)
    }

    /// Returns the angle of a way.
    fn arctangent_over(self, ahead: Self) -> Self {
        f64::from(self).arctangent_over(f64::from(ahead)) as Self
    }

    /// Returns the length of a way.
    fn hypotenuse(self, other: Self) -> Self {
        f64::from(self).hypotenuse(f64::from(other)) as Self
    }

    /// Returns the power.
    fn power(self, exponent: Self) -> Self {
        f64::from(self).power(f64::from(exponent)) as Self
    }

    /// Returns the whole power.
    #[inline]
    fn whole_power(self, exponent: i32) -> Self {
        let power = multiplied(self, 1.0, exponent.unsigned_abs());
        if exponent < 0 { power.recip() } else { power }
    }
}

#[cfg(test)]
mod tests;
