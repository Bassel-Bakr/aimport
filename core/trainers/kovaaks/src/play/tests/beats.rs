//! Tests of how many frames something takes, against numbers that were worked out with the steps of the game: its clock adds up the length of each frame (32 bits) with 64
//! bits, a timer ends once that is beyond its end (0x143051140), and weapons and time lines count with 32 bits (0x141097c80 and 0x143051fe0).

use super::*;
use simulation::SIMULATION;

/// What a player holds who shoots.
const SHOOTS: Grips = Grips {
    shoots: true,
    reloads: false,
    peers: false,
    weapon: None,
    helps: false,
    skills: 0,
};

/// Plays some frames in which a player holds some keys, and returns what somebody notes of each.
fn notes<T>(more: String, grips: Grips, frames: usize, note: impl Fn(&Arena) -> T) -> Vec<T> {
    let case = Case {
        bots: 1,
        has_place: true,
        more: ["", "", more.leak()],
        ..Case::default()
    };
    case.run(|arena| {
        let wish = Wish {
            grips,
            ..Wish::default()
        };
        let mut notes = Vec::new();
        for _ in 0..frames {
            arena.frame(&wish);
            notes.push(note(arena));
        }
        notes
    })
}

/// An automatic weapon shoots in the frames in which its rest is used up, and that rest has 32 bits (0x141085900).
#[test]
fn weapons_shoot_in_the_frames_of_the_game() {
    for (time, expected) in [
        ("0.1", [0, 23, 47, 71]),
        ("0.125", [0, 29, 59, 89]),
        ("0.2", [0, 48, 96, 144]),
    ] {
        let gun = format!(
            "[Weapon Profile]\nName=Gun\nType=Projectile\nCategory=FullyAuto\nTimeBetweenShots={time}\nMagazineMax=1000\nGravityScale=0\n\
             MuzzleVelocityMin=X=10.000 Y=0.000 Z=0.000\nMuzzleVelocityMax=X=10.000 Y=0.000 Z=0.000\nExpirationTime=100\n"
        );
        let counts = notes(gun, SHOOTS, 200, |arena| arena.darts.len());
        let begins = counts.iter().scan(0, |last, count| {
            let is_new = *count > *last;
            *last = *count;
            Some(is_new)
        });
        let shots: Vec<_> = begins.enumerate().filter(|(_, is_new)| *is_new).collect();
        let first = shots[0].0;
        let found = [0, 1, 2, 3].map(|shot| shots[shot].0 - first);
        assert_eq!(found, expected, "{time}");
    }
}

/// A dash ends in the frame in which its time line gets above 1 (0x14103eea0 and 0x143051fe0). Its character has the speed of it from the frame of its begin until the one
/// before that.
#[test]
fn dashes_last_as_long_as_in_the_game() {
    for (time, expected) in [
        ("0.1", 24),
        ("0.15", 36),
        ("0.2", 49),
        ("0.3", 72),
        ("0.4", 96),
    ] {
        let dash = format!(
            "Gravity=0\nAbilityProfileNames=D.abilmov\n[Movement Ability Profile]\nName=D\nMaxCharges=1\nChargesOnSpawn=1\nChargeTimer=1000\n\
             AbilityDuration={time}\nMainVelocity=3000\nEndVelocityFactor=0\nNegateGravityForDuration=true\n"
        );
        let grips = Grips {
            skills: 1,
            ..Grips::default()
        };
        let speeds = notes(dash, grips, 200, |arena| {
            let speed = arena.all[PLAYER].figure.speed();
            speed.x.hypotenuse(speed.y)
        });
        let found = speeds.iter().filter(|speed| **speed > 1000.0).count();
        assert_eq!(found + 1, expected, "{time}");
    }
}

/// A player whom an ability takes back does not get faster on the way, although nothing holds him in the air (0x141137f80). He only ever has the speed of one frame of gravity.
#[test]
fn nobody_falls_on_the_way_back() {
    let recall = "Gravity=1\nAbilityProfileNames=R.abilrecall\n[Recall Ability Profile]\nName=R\nMaxCharges=1\nChargesOnSpawn=1\nChargeTimer=1000\nAbilityDuration=1\n";
    let grips = Grips {
        skills: 1,
        ..Grips::default()
    };
    let falls = notes(recall.to_owned(), grips, 260, |arena| {
        let figure = &arena.all[PLAYER].figure;
        (figure.is_recalled(), figure.speed().z)
    });
    let back = falls.iter().filter(|(is_recalled, _)| *is_recalled);
    let speeds: Vec<_> = back.skip(1).map(|(_, up)| up.abs()).collect();
    let most = speeds.iter().copied().fold(0.0, f64::max);
    let fall = 980.0 * SIMULATION.play.beat;
    assert!(
        speeds.len() > 200 && most <= fall * 1.001,
        "{} {most}",
        speeds.len()
    );
}
