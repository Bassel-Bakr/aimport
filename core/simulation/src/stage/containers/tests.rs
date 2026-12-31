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

/// Something that jumps has numbers of 32 bits like in the game (0x142d32697 to 0x142d326f2): a tenth of the time is the first of ten jumps, and before the begin and at the end it is just there.
#[test]
fn jumps_have_32_bits() {
    let game = |steps: f32, time: f32| {
        if steps <= 1.0 || time <= 0.0 {
            return 0.0;
        }
        if time >= 1.0 {
            return 1.0;
        }
        let product = steps * time;
        let whole = product.floor();
        whole / (steps - 1.0)
    };
    let mut differs = 0;
    for steps in 0..60_u8 {
        let steps = f32::from(steps);
        for number in 0..=60_u8 {
            let time = f32::from(number) / 60.0;
            let [steps, time] = [steps, time].map(f64::from);
            let expected = game(steps as f32, time as f32);
            let found = Ease::Steps(steps).part(time);
            assert_eq!(found, f64::from(expected), "{number} of {steps}");
            let long = (steps * time).floor() / (steps - 1.0);
            differs += usize::from(steps > 1.0 && time < 1.0 && (long - found).abs() > 1e-3);
        }
    }
    assert!(differs > 0);
}
