//! Tests of the way of the mouse between two pictures.

use super::Course;
use contracts::run::{Glance, Key, Stroke, Turn};
use std::f64::consts::TAU;

/// Returns a turn until some time, in which the mouse goes evenly until the player looks to the right by an angle.
fn turn(until: f64, yaw: f64, strokes: &[Stroke]) -> Turn {
    Turn {
        until,
        yaw,
        strokes: strokes.to_vec(),
        glides: true,
        ..Turn::default()
    }
}

/// Returns a stroke of the key for crouching, with the time and the angle of the view then if it says that.
fn crouch(is_down: bool, at: Option<(f64, f64)>) -> Stroke {
    let glance = |(time, yaw)| Glance {
        time,
        yaw,
        pitch: 0.0,
        steps: 0.0,
    };
    Stroke {
        key: Key::Crouch,
        index: 0,
        is_down,
        at: at.map(glance),
    }
}

/// Plays four frames and returns where the player looks at the end of each, in thousandths, how many strokes it has, and whether the player crouches.
fn play(course: &mut Course, crouches: bool) -> [(i64, usize, bool); 4] {
    [4, 3, 2, 1].map(|left| {
        course.step(left);
        let [yaw, _] = course.now().view;
        (
            (yaw * 1e3).round() as i64,
            course.strokes().count(),
            course.holds(Key::Crouch, 0, crouches),
        )
    })
}

/// The mouse goes evenly to each stroke and from there to the picture, and a key begins and ends in its frame.
#[test]
fn strokes_count_in_their_frame() {
    let mut course = Course::default();
    course.hear(&turn(4.0, 0.0, &[]));
    assert_eq!(play(&mut course, false), [(0, 0, false); 4]);
    course.hear(&turn(
        8.0,
        0.1,
        &[
            crouch(true, Some((5.5, 0.3))),
            crouch(false, Some((7.0, 0.3))),
        ],
    ));
    assert_eq!(
        play(&mut course, false),
        [
            (200, 0, false),
            (300, 1, true),
            (300, 1, false),
            (100, 0, false)
        ]
    );
}

/// Without a time, a stroke counts in the first frame, and the turn alone says how long its key is held.
#[test]
fn strokes_without_a_time_come_first() {
    let mut course = Course::default();
    course.hear(&turn(4.0, 0.0, &[]));
    play(&mut course, false);
    course.hear(&turn(8.0, 0.4, &[crouch(true, None), crouch(false, None)]));
    assert_eq!(
        play(&mut course, true),
        [
            (100, 2, true),
            (200, 0, true),
            (300, 0, true),
            (400, 0, true)
        ]
    );
}

/// Who only tells where the player looks has the mouse there from the first frame on.
#[test]
fn turns_alone_count_at_once() {
    let mut course = Course::default();
    let alone = |until, yaw| Turn {
        glides: false,
        ..turn(until, yaw, &[crouch(true, None)])
    };
    course.hear(&alone(4.0, 0.0));
    assert_eq!(
        play(&mut course, true),
        [(0, 1, true), (0, 0, true), (0, 0, true), (0, 0, true)]
    );
    course.hear(&alone(8.0, 0.4));
    assert_eq!(
        play(&mut course, true),
        [
            (400, 1, true),
            (400, 0, true),
            (400, 0, true),
            (400, 0, true)
        ]
    );
    assert_eq!(course.now().seen, 8.0);
}

/// The frames share all that the page has told since the ones before, also if a turn had none. The view turns to the nearer side.
#[test]
fn turns_without_frames_are_not_lost() {
    let mut course = Course::default();
    course.hear(&turn(4.0, 3.1, &[]));
    play(&mut course, false);
    course.hear(&turn(6.0, 3.1, &[crouch(true, Some((4.5, 3.1)))]));
    course.hear(&turn(8.0, 3.3 - TAU, &[]));
    assert_eq!(
        play(&mut course, true),
        [
            (3100, 1, true),
            (3100, 0, true),
            (3200, 0, true),
            (-2983, 0, true)
        ]
    );
}
