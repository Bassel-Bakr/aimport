//! Tests of how a model puts its pose together, against the code of the game.

use super::*;

/// If only one of two poses counts, it does so as it is, also if the share of the other one is not quite nothing (0x14268da20 and 0x14266c3f0).
#[test]
fn a_pose_alone_counts_as_a_whole() {
    let found = [-1.0, 0.0, 5e-6, 0.25, 0.999995, 1.0, 2.0].map(shares);
    let [low, high] = [[Some(1.0), None], [None, Some(1.0)]];
    assert_eq!(
        found,
        [low, low, low, [Some(0.75), Some(0.25)], high, high, high]
    );
}
