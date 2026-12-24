//! Tests for growth.

//! Tests of the growth.

use super::*;
use contracts::model::profiles::Leg;

/// A bot looks nearly as large as one that flies, also if that flies back. Three even changes
/// cannot come closer than 12 percent on average to a flight that ends right before the eyes.
#[test]
fn growth_looks_like_the_flight() {
    let leg = |time, speed| Leg { time, speed };
    let back = vec![leg(0.1, 0.0), leg(3.5, 5000.0), leg(1.1, -7500.0)];
    let fast = vec![leg(0.1, 0.0), leg(0.98, 10_000.0)];
    let slow = vec![leg(0.5, 0.0), leg(2.0, 2500.0)];
    for (start, legs, most) in [
        (18_400.0, back, 0.125),
        (10_000.0, fast, 0.135),
        (10_000.0, slow, 0.02),
    ] {
        let approach = Approach { start, legs };
        let growth = fitting(&approach);
        let time = approach.time();
        let moments = (0..1000).map(|moment| (f64::from(moment) + 0.5) / 1000.0 * time);
        let wanted = moments.map(|time| (time, start / approach.distance(time)));
        let gap = crate::body::growth::gap(&growth, &Vec::from_iter(wanted));
        assert!(gap < most, "{gap} {growth:?}");
    }
}
