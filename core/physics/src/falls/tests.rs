//! Tests of how long a body is in the air.

use super::Fall;
use contracts::scenario::profiles::Movement;

/// A body that never reaches its highest speed is as long in the air as without a limit, and another one takes longer. Its
/// height is 0 when it lands.
#[test]
fn slow_falls_take_longer() {
    let pull = 800.0;
    let fall = |limit| {
        let movement = Movement {
            gravity: pull,
            fall_speed: limit,
            ..Movement::default()
        };
        Fall::new(&movement, 0.0, pull).expect("it falls")
    };
    assert_eq!(fall(None).time().to_bits(), 2.0_f64.to_bits());
    assert_eq!(fall(Some(pull)).time().to_bits(), 2.0_f64.to_bits());
    let slow = fall(Some(pull / 2.0));
    assert_eq!(slow.time().to_bits(), 2.25_f64.to_bits());
    assert_eq!(slow.height_after(slow.time()).abs().to_bits(), 0);
}
