//! Tests for how the timer for jumps is read.

use super::*;
use crate::file::format::Value;
use crate::file::parts::number;
use crate::file::presets::{BOT_RECORDS, MOVEMENT_RECORDS};
use crate::file::schema::{BOT, MOVEMENT};
use crate::recorded::{NAME, file, with_files};

/// Returns how a bot jumps whose movement profile has a version, with 0.25 to 0.5 s on the ground and 0.125 to 0.25 s in the air. It
/// needs 300 cm of room above it, and its body ends 80 cm above the place from which that counts.
fn read(version: f64, can_jump: bool) -> Option<Hops> {
    let profile = vec![
        ("CanJump?", Value::Bool(can_jump)),
        ("JumpChance", number(0.5)),
        ("JumpTimer", number(0.25)),
        ("JumpTimerMax", number(0.5)),
        ("InAirJumpTimer", number(0.125)),
        ("InAirJumpTimerMax", number(0.25)),
        ("GameVersion", number(version)),
    ];
    let bot = vec![
        ("JumpVelocity", number(600.0)),
        ("MinJumpCeilingClearance", number(300.0)),
    ];
    with_files(&[file(&BOT, bot), file(&MOVEMENT, profile)], |files| {
        let bot = files.load(&BOT, &BOT_RECORDS, NAME);
        hops(&files.load(&MOVEMENT, &MOVEMENT_RECORDS, NAME), &bot, 80.0)
    })
}

/// The longest time only counts from one version on, and the times in the air from a later one on.
#[test]
fn versions_have_other_times() {
    let times = |version| {
        let hops = read(version, true).expect("the bot jumps");
        (hops.pause, hops.air_pause, hops.restarts)
    };
    let (single, drawn) = (Range::new(0.25, 0.25), Range::new(0.25, 0.5));
    assert_eq!(times(2.0), (single, single, false));
    assert_eq!(times(2.1), (drawn, drawn, false));
    assert_eq!(times(2.2), (drawn, Range::new(0.125, 0.25), true));
}

/// A bot jumps with its own speed, and only if its profile lets it. The room counts from the top of its body.
#[test]
fn bots_jump_like_their_profiles_say() {
    let hops = read(2.2, true).expect("the bot jumps");
    assert_eq!((hops.speed, hops.chance, hops.room), (600.0, 0.5, 220.0));
    assert_eq!(read(2.2, false), None);
}
