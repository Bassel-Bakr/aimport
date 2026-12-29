//! Tests for scenarios in which everything is larger (docs/porting-followup.md, C-117).

use super::*;

/// Enlarges a text by 2, and returns it.
fn doubled(text: &str) -> Option<String> {
    enlarged(text.as_bytes(), 2.0).map(|file| String::from_utf8(file).expect("it is a text"))
}

/// Lengths, speeds and gravity grow, also in lists and on axes. Times, names and the map itself stay.
#[test]
fn everything_grows() {
    let text = "MapScale=1.5\r\nTimelimit=60.0\r\n[Character Profile]\r\nName=MaxSpeed 5\r\nMaxSpeed=250.0\r\nGravity=1.5\r\nMainBBRadius=0.00001\r\nSpawnOffsetMin=X=-1.000 Y=0.000 Z=20.000\r\nFriction=7.5\r\n[Map Data]\r\n{\"MaxSpeed\": 5}";
    let expected = "MapScale=3.000000000\r\nTimelimit=60.0\r\n[Character Profile]\r\nName=MaxSpeed 5\r\nMaxSpeed=500.000000000\r\nGravity=3.000000000\r\nMainBBRadius=0.000020000\r\nSpawnOffsetMin=X=-2.000000000 Y=0.000000000 Z=40.000000000\r\nFriction=7.5\r\n[Map Data]\r\n{\"MaxSpeed\": 5}";
    assert_eq!(doubled(text).as_deref(), Some(expected));
}

/// A map without a scale has the scale 1.
#[test]
fn maps_without_a_scale_get_one() {
    let new = doubled("Timelimit=60.0\r\n[Map Data]\r\n{}").expect("it can grow");
    assert!(new.starts_with("MapScale=2\r\n"));
}

/// Points for distances and recorded places would not fit any more.
#[test]
fn others_stay_as_they_are() {
    for line in [
        "ScorePerDistance=0.1",
        "PlaybackOnSpawn=Way\r\nPlaybackOptions.PlaybackMode=AbsolutePosition",
    ] {
        assert_eq!(doubled(&format!("{line}\r\n[Map Data]\r\n{{}}")), None);
    }
    for line in [
        "ScorePerDistance=0.0",
        "PlaybackOnSpawn=\r\nPlaybackOptions.PlaybackMode=AbsolutePosition",
        "PlaybackOnSpawn=Way\r\n[Character Profile]\r\nPlaybackOptions.PlaybackMode=AbsolutePosition",
    ] {
        assert!(doubled(&format!("{line}\r\n[Map Data]\r\n{{}}")).is_some());
    }
}
