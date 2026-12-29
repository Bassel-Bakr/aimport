//! Tests for the outside of round blocks.

use super::*;
use crate::maths::Maths;
use std::collections::BTreeMap;

/// Returns a round part with 8 sides, and 4 rings if it is a ball.
fn round(form: Form) -> Form {
    Form::Round {
        sides: 8,
        rings: Some(4),
        form: Box::new(form),
    }
}

/// Returns a part that is 20 wide, stands in the middle and goes from one height to another one.
fn ends(bottom: f64, top: f64) -> Ends {
    [[-10.0, -10.0, bottom], [10.0, 10.0, top]]
}

/// Asserts that something has this many corners and no holes, and returns how much it holds.
#[track_caller]
fn held(forms: &[Form], corners: usize) -> f64 {
    let all = outside(forms).expect("it is round");
    assert_eq!(all.corners.len(), corners);
    let mut edges = BTreeMap::new();
    for side in &all.sides {
        for (from, to) in side.iter().zip(side.iter().cycle().skip(1)) {
            *edges.entry((*from.min(to), *from.max(to))).or_insert(0) +=
                if from < to { 1 } else { -1 };
        }
    }
    assert!(
        edges.values().all(|count| *count == 0),
        "each edge belongs to two sides"
    );
    let part = |side: &Vec<usize>| {
        let [first, rest @ ..] = &side[..] else {
            return 0.0;
        };
        let pairs = rest
            .windows(2)
            .map(|pair| all.corners[*first].dot(all.corners[pair[0]].cross(all.corners[pair[1]])));
        pairs.sum::<f64>() / 6.0
    };
    all.sides.iter().map(part).sum()
}

/// A pillar has a corner in the middle of each end, and a ball one at each pole.
#[test]
fn round_parts_are_closed() {
    let eighth = 100.0 * std::f64::consts::FRAC_PI_4.sine() / 2.0;
    assert!((held(&[round(Form::Cylinder(ends(0.0, 10.0)))], 18) - 80.0 * eighth).abs() < 1e-6);
    assert!(
        (held(
            &[round(Form::Tube {
                hole: 0.5,
                ends: ends(0.0, 10.0)
            })],
            32
        ) - 60.0 * eighth)
            .abs()
            < 1e-6
    );
    assert!(held(&[round(Form::Ball(ends(-10.0, 10.0)))], 26) > 0.0);
    assert!((held(&[round(Form::Quarter(ends(0.0, 10.0)))], 8) - 80.0 * eighth).abs() < 1e-6);
    assert!(
        (held(&[round(Form::Cove(ends(0.0, 10.0)))], 8) - (4000.0 - 80.0 * eighth)).abs() < 1e-6
    );
}

/// Parts that touch each other are one body: nothing is left between them, and a wall that goes on has no edge there.
#[test]
fn parts_are_joined() {
    let rim = |bottom| {
        round(Form::Tube {
            hole: 0.5,
            ends: ends(bottom, 15.0),
        })
    };
    let foot = round(Form::Cylinder(ends(0.0, 10.0)));
    let whole = held(std::slice::from_ref(&foot), 18) + held(&[rim(10.0)], 32);
    assert!((held(&[foot, rim(10.0)], 34) - whole).abs() < 1e-6);
    let bowl = round(Form::Bowl {
        left: 0.25,
        ends: [[-5.0, -5.0, 0.0], [5.0, 5.0, 8.0]],
    });
    let whole = held(std::slice::from_ref(&bowl), 18) + held(&[rim(0.0)], 32);
    assert!((held(&[bowl, rim(0.0)], 34) - whole).abs() < 1e-6);
}
