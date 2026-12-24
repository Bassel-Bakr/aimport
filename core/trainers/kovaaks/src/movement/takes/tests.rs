//! Tests for saved movement.

use super::*;
use geometry::space::Point;

/// Returns a movement with a name that no profile can have.
fn take_of(moves: Moves) -> Take {
    Take {
        name: "A; B".to_owned(),
        moves,
    }
}

/// Returns a movement to the left with a jump, and then back and to the right.
fn take() -> Take {
    let left = Press {
        sideways: Some(Half::There),
        jumps: true,
        ..Press::default()
    };
    let back = Press {
        sideways: Some(Half::Back),
        forward: Some(Half::Back),
        crouches: true,
        ..Press::default()
    };
    take_of(Moves::keys(&[left, left, back], 0.5))
}

/// Every change of the keys is a step, and the last one ends the recording.
#[test]
fn keys_become_steps() {
    let saved = save(&take());
    assert_eq!(saved.losses, [FREE]);
    let recording = recordings::read_one(&saved.parts[0].content).expect("it is valid");
    assert_eq!(recording.name, "A_ B");
    let steps = recording.steps.iter();
    let steps: Vec<_> = steps
        .map(|it| (it.time, it.forward, it.right, it.jumps, it.crouches))
        .collect();
    let expected = [
        (0.0, 0.0, -1.0, true, false),
        (1.0, -1.0, 1.0, false, true),
        (1.5, 0.0, 0.0, false, false),
    ];
    assert_eq!(steps, expected);
}

/// Every place is a step, and the profile puts the bot there.
#[test]
fn places_become_steps() {
    let points = [Point::new(1.0, 2.0, 3.0), Point::new(1.0, 7.0, 3.0)];
    let saved = save(&take_of(Moves::places(&points, 0.5, true)));
    assert_eq!(saved.losses, [FIXED]);
    let recording = recordings::read_one(&saved.parts[0].content).expect("it is valid");
    let steps = recording.steps.iter();
    let steps: Vec<_> = steps
        .map(|it| (it.time, it.place, it.speed, it.forward, it.right))
        .collect();
    let expected = [
        (0.0, [1.0, 2.0, 3.0], [0.0, 10.0, 0.0], 0.0, 0.0),
        (0.5, [1.0, 7.0, 3.0], [0.0, 0.0, 0.0], 0.0, 0.0),
        (1.0, [1.0, 2.0, 3.0], [0.0, -10.0, 0.0], 0.0, 0.0),
    ];
    assert_eq!(steps, expected);
    let text = String::from_utf8(saved.parts[1].content.clone()).expect("it is text");
    let mode = "PlaybackOptions.PlaybackMode=AbsolutePosition";
    assert!(text.lines().any(|line| line == mode));
}

/// The profile looks like one of the game, and names the recording next to it.
#[test]
fn the_profile_plays_the_recording() {
    let saved = save(&take());
    let [recording, profile] = saved.parts.as_slice() else {
        panic!("there are two files");
    };
    assert_eq!(recording.file_name(), "A_ B.plbck");
    assert_eq!(profile.file_name(), "A_ B.dodge");
    let text = String::from_utf8(profile.content.clone()).expect("it is text");
    assert!(text.starts_with("\u{feff}Name=A_ B\r\n"), "{text}");
    for line in [
        "PlaybackProfile=A_ B",
        "PlaybackOptions.PlaybackMode=Input",
        "PlaybackOptions.OverrideMovement=true",
        "PlaybackOptions.LoopUponCompletion=true",
    ] {
        assert!(text.lines().any(|it| it == line), "{line}");
    }
}
