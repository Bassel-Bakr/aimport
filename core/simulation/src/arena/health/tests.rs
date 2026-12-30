//! Tests of the health of a character, against the code of the game.

use super::*;

/// Returns how many hits with some damage a character survives with some health, and one more.
fn hits([most, damage]: [f64; 2]) -> usize {
    let vigor = Vigor {
        most,
        ..Vigor::default()
    };
    let mut health = Health::new(vigor, 0.0, [Ledger::default(), Ledger::default()]);
    health.fill();
    let hits = (1..).find(|_| health.hit(damage, By::Other, 0.0).kills);
    hits.expect("it dies at some time")
}

/// The game keeps health with 32 bits and rounds it after each hit, so some characters take one hit more or less than their numbers say (0x14106bbf0 and 0x141072000).
#[test]
fn hits_are_counted_with_32_bits() {
    let found = [
        [1.0, 0.1],
        [3.0, 0.1],
        [50.0, 0.1],
        [150.0, 0.3],
        [100.0, 20.0],
    ]
    .map(hits);
    assert_eq!(found, [10, 31, 501, 500, 5]);
}
