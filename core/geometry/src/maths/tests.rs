//! Tests for the functions of mathematics.

use super::*;

/// The length of a way is that of `libm` to the last bit, for numbers of every size and also for those that are none.
#[test]
fn lengths_are_those_of_the_library() {
    let mut bits = 1_u64;
    let mut next = || {
        bits ^= bits << 13;
        bits ^= bits >> 7;
        bits ^= bits << 17;
        bits
    };
    let odd = [
        0.0,
        -0.0,
        1.0,
        f64::MIN_POSITIVE,
        5e-324,
        f64::MAX,
        f64::INFINITY,
        f64::NAN,
        two_to(LEAST),
        two_to(MOST),
        two_to(MOST).next_down(),
        two_to(FAR),
    ];
    let odd: Vec<f64> = odd.into_iter().chain(odd.map(|number| -number)).collect();
    let pairs = odd
        .iter()
        .flat_map(|one| odd.iter().map(move |other| (*one, *other)));
    let wild: Vec<_> = (0..200_000)
        .map(|_| (f64::from_bits(next()), f64::from_bits(next())))
        .collect();
    let usual = (0..2_000_000).map(|_| {
        let [one, other] = [next(), next()].map(|bits| (bits >> 40) as f64 / 1000.0 - 8000.0);
        (one, other / (1.0 + (bits_of(one) % 5) as f64 * 1000.0))
    });
    for (one, other) in pairs.chain(wild).chain(usual.collect::<Vec<_>>()) {
        assert_eq!(
            one.hypotenuse(other).to_bits(),
            libm::hypot(one, other).to_bits(),
            "{one:e} {other:e}"
        );
    }
}

/// Returns some number that a number stands for.
fn bits_of(number: f64) -> u64 {
    number.to_bits() >> 20
}
