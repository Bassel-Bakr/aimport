//! Tests of the points of a run, against the code of the game.

use super::*;

/// The points of all strafes have a limit only if that is above 1e-8 (0x14107a9f0, 0x143bb29a8).
#[test]
fn a_tiny_limit_for_strafes_is_none() {
    let sums = [-1.0, 0.0, 9e-9, 2e-8, 5.0].map(|most| {
        let strafes = Strafes {
            most,
            ..Strafes::default()
        };
        strafes.add(4.0, 3.0)
    });
    assert_eq!(sums, [7.0, 7.0, 7.0, 2e-8, 5.0]);
}
