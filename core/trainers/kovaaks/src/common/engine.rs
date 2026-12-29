//! Numbers of the game's engine that several features count with.
use crate::KOVAAKS;
use geometry::space::Point;

/// Returns the acceleration in cm/s² of the fall of whatever has the multiplier 1 in this game.
pub(crate) fn pull() -> f64 {
    KOVAAKS.common_engine.world
}

/// Returns the scale that a body gets from the one of its object. The body is there before that, with a scale of 1, and keeps it if the other one is nearly
/// the same (0x142e8a520). An axis without a scale has a small one (0x142e731e0).
pub(crate) fn body_scale(own: Point) -> Point {
    let numbers = &KOVAAKS.play;
    let is_same = own
        .axes()
        .iter()
        .all(|own| (own - 1.0).abs() <= numbers.same_scale);
    let own = own.axes().map(|own| match own {
        _ if is_same => 1.0,
        own if own.abs() <= numbers.no_scale => numbers.least_scale,
        own => own,
    });
    own.into()
}
