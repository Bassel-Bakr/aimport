use super::shares;
use contracts::scenario::profiles::{Directions, Pattern, Range, Swing};

/// A bot that flies to the sides and up and down has as much of its speed in each as the game that it comes from gives these keys when they are held together: alike, unless
/// `ForwardSpeedBias` below 1 makes the key to the side longer (0x14106db20). One above 1 only counts with the key ahead.
#[test]
fn keys_share_the_speed_like_in_the_game() {
    let swing = Some(Swing {
        there: Range::new(1.0, 2.0),
        back: Range::new(1.0, 2.0),
        pause: Range::default(),
        first: None,
    });
    let beside = Pattern {
        sideways: swing,
        upward: swing,
        ..Pattern::default()
    };
    let ahead = Pattern {
        forward: swing,
        ..beside.clone()
    };
    for (pattern, part, level, up) in [
        (&beside, 1.0, 1.0, 1.0),
        (&beside, 0.37, 1.0, 0.37),
        (&beside, 2.0, 1.0, 1.0),
        (&ahead, 1.0, 2.0_f64.sqrt(), 1.0),
        (&ahead, 0.5, 5.0_f64.sqrt(), 1.0),
        (&ahead, 2.0, 5.0_f64.sqrt(), 1.0),
    ] {
        let factors = Directions {
            ahead_part: part,
            back_part: part,
            ..Directions::default()
        };
        let length = level.hypot(up);
        let [on_level, upward] = shares(&factors, pattern);
        assert!(
            (on_level - level / length).abs() < 1e-9,
            "{part}: {on_level}"
        );
        assert!((upward - up / length).abs() < 1e-9, "{part}: {upward}");
    }
}
