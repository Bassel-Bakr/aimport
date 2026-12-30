//! Tests for blocks that change during a run (docs/app.md).

use super::*;
use geometry::space::Rotation;

/// The page gets a block as long and as thin as it is. Until 2026-12-30, its axes were rounded to a tenth like places, so a plate of 1 cm had no thickness, lay in the floor and flickered.
#[test]
fn sizes_are_not_rounded() {
    let size = Point::new(0.52, 0.52, 0.01);
    let place = Placement {
        position: Point::new(1.0, 2.0, 3.0),
        rotation: Rotation::default(),
        scale: size,
    };
    let axes = state(&place, [true; 2]).axes;
    let found = [0, 1, 2].map(|axis| f64::from(axes[axis][axis]));
    let is_same = |(found, size): (f64, f64)| (found - size).abs() < 1e-6;
    assert!(
        found.into_iter().zip(size.axes()).all(is_same),
        "BLOCKED: a block of {size:?} reaches the page as {found:?}. `numbers` rounds to 0.1 cm and is only for places: give the axes as they are."
    );
}
