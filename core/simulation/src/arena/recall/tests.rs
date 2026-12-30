//! Tests of what an ability remembers that takes a character back, against the code of the game (docs/porting-followup.md, C-107).

use super::*;

/// An ability that remembers two places.
const RECALL: Recall = Recall {
    time: 1.0,
    pause: 0.0,
    places: 2,
    beat: 0.1,
    fills: false,
};

/// A way back that begins before anything new is remembered ends with the oldest health of the time before, because the game only counts from 0 again and leaves
/// its memory as it is (0x14103fce0 and 0x14103f5a0). The first one of all finds nothing.
#[test]
fn an_empty_memory_still_has_the_last_health() {
    let mut trail = Trail::new(0, RECALL);
    trail.forget();
    assert_eq!(trail.oldest(), None);
    for health in [90.0, 80.0, 70.0] {
        trail.remember((Point::default(), Rotation::default(), health));
    }
    let oldest = trail.oldest();
    trail.forget();
    trail.forget();
    assert_eq!([oldest, trail.oldest()], [Some(90.0); 2]);
    trail.remember((Point::default(), Rotation::default(), 50.0));
    assert_eq!(trail.oldest(), Some(50.0));
}
