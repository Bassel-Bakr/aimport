//! Tests for how values follow others.

use super::*;

/// Returns a speed after a frame that follows another one, as the machine code reckons (0x141294680 to 0x1412946da in Aimbeast): each step has 32 bits, and a way whose square is below 1e-8 is gone at once.
fn translated([value, goal, frame, share]: [f32; 4]) -> f32 {
    let way = goal - value;
    let square = way * way;
    if share <= 0.0 || square < f32::from_bits(0x322b_cc77) {
        return goal;
    }
    let product = frame * share;
    let part = if product < 0.0 { 0.0 } else { product.min(1.0) };
    let step = part * way;
    step + value
}

/// Values follow others by the same digits as in the game, and the last bit of a way at once.
#[test]
fn values_follow_like_in_the_game() {
    let follow = |[value, goal, frame, share]: [f32; 4]| {
        let following = Following {
            share: f64::from(share),
            close: 1e-8,
        };
        let [value, goal, frame] = [value, goal, frame].map(f64::from);
        following.follow(value, goal, frame) as f32
    };
    assert_eq!(follow([0.000_09, 0.0, 0.01, 5.0]), 0.0);
    assert_eq!(
        follow([0.000_11, 0.0, 0.01, 5.0]),
        translated([0.000_11, 0.0, 0.01, 5.0])
    );
    assert!(follow([0.000_11, 0.0, 0.01, 5.0]) > 0.0);
    assert_eq!(follow([-700.0, -300.0, 0.125, 0.0]), -300.0);
    let mut seed = 7_u32;
    let mut draw = |from: f32, to: f32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        from + (to - from) * ((seed >> 8) as f32 / 16_777_216.0)
    };
    for _ in 0..20_000 {
        let case = [
            draw(-3000.0, 3000.0),
            draw(-3000.0, 3000.0),
            draw(0.0005, 0.05),
            draw(-1.0, 30.0),
        ];
        assert_eq!(
            follow(case).to_bits(),
            translated(case).to_bits(),
            "{case:?}"
        );
    }
}
