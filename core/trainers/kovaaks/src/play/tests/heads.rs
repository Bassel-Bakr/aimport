//! Tests of the capsule with which a character moves. It holds the head too, and only the body without that gets lower while somebody crouches
//! (0x141073510, docs/porting-followup.md, C-107).

use super::*;
use crate::file::kinds::CHARACTER;

/// The frames of a second and a half, after which a character is as low as it gets.
const LOWERED: usize = 90;

/// A block of 60 m whose top is at the height 0.
const FLOOR: &str = r#"{"version":"1.0.0","objects":[{"type":"brush","name":"Default","mesh":"Cube","location":"-3000, -3000, -100","rotation":"0, 0, 0","scale":"60, 60, 1"}]}"#;

/// Begins a run in which only the player is there, without weight, at the height 0 and with some settings, and looks at that.
fn alone<T>(settings: &str, map: &str, look: impl FnOnce(&mut Arena) -> T) -> T {
    let text = format!(
        "IsChallenge=true\nTimelimit=60\nPlayerProfile=Me\nPlayerTeam=1\n[Character Profile]\nName=Me\nMaxHealth=100\nMaxSpeed=0\n{settings}\n[Map Data]\n{map}\n"
    );
    run(&text, (&[], &[], &[place(Point::default())]), 1, look)
}

/// Lets the player hold his key for crouching in each frame, or not.
fn wait(arena: &mut Arena, crouches: bool, frames: usize) {
    for _ in 0..frames {
        arena.frame(&Wish {
            held: [crouches, false],
            ..Wish::default()
        });
    }
}

/// Returns the radius of the capsule of the player, half of its height, and how high its middle is.
fn capsule(arena: &Arena) -> [f64; 3] {
    let capsule = arena.all[PLAYER].figure.capsule();
    [capsule.radius, capsule.half, capsule.middle.z]
}

/// Checks that numbers are as near to others as the 32 bits of the game.
fn assert_near<const N: usize>(found: [f64; N], wanted: [f64; N]) {
    let mut pairs = found.iter().zip(&wanted);
    assert!(
        pairs.all(|(one, other)| (one - other).abs() < 1e-3),
        "{found:?} instead of {wanted:?}"
    );
}

/// Half of the capsule is half of the height of the body and its head, `(H + off + 2 * hr) / 2`. A profile without `MainBBHasHead` has a head, and appearing puts
/// the middle as high above the place as the body without it is high (0x141064600).
#[test]
fn capsules_hold_the_head() {
    let radius = CHARACTER.plain(None).signed("MainBBHeadRadius");
    for (head, half) in [
        ("", 50.0 + radius),
        ("MainBBHasHead=false", 50.0),
        ("MainBBHeadRadius=20", 70.0),
        ("MainBBHeadRadius=20\nMainBBHeadOffset=-6", 67.0),
        ("MainBBHeadRadius=20\nMainBBType=spheroid", 70.0),
    ] {
        let found = alone(
            &format!("Gravity=0\nMainBBHeight=100\n{head}"),
            "",
            |arena| {
                wait(arena, false, 1);
                capsule(arena)
            },
        );
        assert_near(found, [50.0, half, 100.0]);
    }
}

/// A character with a head stands on the floor with its feet and not with its body in it, and its eyes are in the middle of its head. The movement of the
/// engine keeps it 1.9 to 2.4 cm above the floor (0x142b36920).
#[test]
fn heads_do_not_press_a_body_into_the_floor() {
    let settings = "Gravity=1\nMainBBHeight=100\nMainBBHeadRadius=20";
    alone(settings, FLOOR, |arena| {
        wait(arena, false, LOWERED);
        let figure = &arena.all[PLAYER].figure;
        let above = |place: Point, height: f64| (1.9..=2.4).contains(&(place.z - height));
        assert!(above(figure.middle(), 70.0), "{:?}", figure.middle());
        assert!(above(figure.trunk(), 50.0), "{:?}", figure.trunk());
        assert!(above(figure.eyes(), 120.0), "{:?}", figure.eyes());
    });
}

/// Crouching makes only the body lower and not the head, and the feet stay where they are.
#[test]
fn crouching_keeps_the_head_as_it_is() {
    let settings = "Gravity=0\nMainBBHeight=230\nMainBBHeadRadius=45";
    alone(settings, "", |arena| {
        wait(arena, false, 1);
        assert_near(capsule(arena), [50.0, 160.0, 230.0]);
        wait(arena, true, LOWERED);
        assert_near(capsule(arena), [50.0, 102.5, 230.0 - 57.5]);
    });
}

/// The last step down does not count if the body is lower than it is wide by the rounding of the game, although it would be exactly as low as wide without
/// that: 150 cm times 0.4 are less than 60 cm in numbers of 32 bits (0x141065d70).
#[test]
fn the_last_step_down_can_fail_by_rounding() {
    let settings = "Gravity=0\nMainBBHasHead=false\nMainBBHeight=150\nMainBBRadius=30\nCrouchHeightModifier=0.4";
    alone(settings, "", |arena| {
        wait(arena, true, LOWERED);
        let [_, half, _] = capsule(arena);
        assert!(half > 30.0 && half < 31.0, "{half}");
    });
}

/// Sizes below 0 pass the look whether a body is too low for its width, and only the engine makes them 0 (0x142b26770). A body that does not pass keeps the
/// capsule with which the game made it.
#[test]
fn sizes_below_0_become_0() {
    for (sizes, wanted) in [
        ("MainBBHeight=-10\nMainBBRadius=-10", [0.0, 0.0]),
        ("MainBBHeight=-10\nMainBBRadius=0", [1.0, 1.0]),
    ] {
        let settings = format!("Gravity=0\nMainBBHasHead=false\n{sizes}");
        let [radius, half, _] = alone(&settings, "", |arena| {
            wait(arena, false, 1);
            capsule(arena)
        });
        assert_near([radius, half], wanted);
    }
}

/// A head far inside of the body makes the capsule lower than it is wide, which the engine does not allow. The game does not notice that: each step down
/// moves the character by the difference to the height that it should have. Only the first steps count here, because so far below the map everybody dies soon.
#[test]
fn a_head_far_down_pulls_the_feet_along() {
    let settings =
        "Gravity=0\nMainBBHeight=200\nMainBBRadius=30\nMainBBHeadRadius=10\nMainBBHeadOffset=-220";
    alone(settings, "", |arena| {
        wait(arena, false, 1);
        let [_, half, mut place] = capsule(arena);
        assert_near([half], [30.0]);
        let mut share = 1.0;
        for _ in 0..10 {
            wait(arena, true, 1);
            let now = arena.all[PLAYER].figure.share();
            if now != share {
                place += (now * 200.0 - 200.0) / 2.0 - 30.0;
                share = now;
            }
        }
        assert!(share < 1.0);
        assert_near(capsule(arena), [30.0, 30.0, place]);
    });
}
