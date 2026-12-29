//! Tests for the details of weapons from KovaaKs to Aimbeast (docs/porting-followup.md, C-058).

use super::*;
use aimbeast::file::format::TagValue;
use geometry::maths::Maths;

/// Section of the only weapon.
const GUN: &str = "[Weapon Profile] Gun";

/// Name of its file.
const FILE: &str = "Box - Gun.weap";

/// Returns the points of the only weapon.
fn points(files: &Files) -> Vec<[f32; 2]> {
    let mut records = files.part(FILE).records.iter();
    let record = records.find(|record| record.name.to_string() == "RecoilPattern");
    let Some(Value::Structs(points)) = record.map(|record| &record.value) else {
        panic!("the weapon has a list of points");
    };
    let points = points.elements.iter().map(|point| match point[..] {
        [ref tag] => match tag.value {
            TagValue::Point(axes) => axes,
            _ => panic!("it is a point"),
        },
        _ => panic!("it is one point"),
    });
    points.collect()
}

/// Asserts that numbers are the same, besides rounded ones.
#[track_caller]
fn assert_points(found: &[[f32; 2]], expected: &[[f32; 2]]) {
    assert_eq!(found.len(), expected.len(), "{found:?}");
    let pairs = found.as_flattened().iter().zip(expected.as_flattened());
    for (found, expected) in pairs {
        assert!((found - expected).abs() < 1e-3, "{found} for {expected}");
    }
}

/// Bullets with places of their own become the points of a pattern, those in the middle first. Each
/// takes a round of the magazine, also in an automatic weapon.
#[test]
fn bullets_have_their_own_places() {
    let ring = "UsePerBulletSpread=true\nShotsPerClick=4\nMagazineMax=10\nDamagePerShot=3\n\
                PBS0=0.5,0.0\nPBS1=0.5,90.0\nPBS2=0.0,0.0\nPBS3=1.0,180.0\nPBS4=9.0,0.0";
    for category in ["FullyAuto", "SemiAuto"] {
        let files = convert_with("Gun", &format!("Category={category}\n{ring}"));
        let expected = [
            ("EnableRecoil?", flag(true)),
            ("RecoilType", text("PREDICTIVE (Multishot)")),
            ("BulletsPerShot", float(1.0)),
            ("BodyDamage", float(3.0)),
            ("AmmoCount", float(40.0)),
            ("MaxRecoilVerticalStrength", float(0.0)),
        ];
        files.assert_records(FILE, &expected);
        let [half, whole] = [0.5_f32, 1.0].map(|angle| 500.0 * angle.to_radians().tangent());
        let expected = [[0.0, 0.0], [half, 0.0], [0.0, half], [-whole, 0.0]];
        assert_points(&points(&files), &expected);
        files.assert_section(GUN, Outcome::Converted, "");
    }
}

/// The first bullet always flies to the crosshair, also if none does in the source.
#[test]
fn first_bullet_is_in_the_middle() {
    let ring = "UsePerBulletSpread=true\nShotsPerClick=2\nPBS0=0.5,0.0\nPBS1=0.25,0.0";
    let files = convert_with("Gun", ring);
    assert_points(&points(&files), &[[0.0, 0.0], [4.363_351, 0.0]]);
    files.assert_section(GUN, Outcome::Approximated, "always flies to the crosshair");
}

/// Places in the middle do nothing, so the bullets of an automatic weapon become one as always.
#[test]
fn places_in_the_middle_do_nothing() {
    let settings = "ShotsPerClick=2\nUsePerBulletSpread=true\nPBS0=0.0,45.0";
    let [with, without] =
        [settings, "ShotsPerClick=2"].map(|settings| convert_with("Gun", settings));
    assert_eq!(with.part(FILE), without.part(FILE));
    assert_eq!(entries(&with.report, GUN), entries(&without.report, GUN));
}

/// Three turns, of which the last two follow each other again and again.
const PATTERN: &str = "UsePerShotRecoil=true\nPSR0=1.0,0.5\nPSR1=1.0,-0.5\nPSR2=0.0,-3.0\n\
                       PSRLoopStartIndex=1\nPSRTimeToPeak=0.1\nPSRResetDegreesPerSec=30\n\
                       PSRAutoReset=true\nPSRCrouchScale=0.5\nTimeBetweenShots=0.2";

/// A recoil pattern becomes the places of the view, with Y down. The view follows all of the recoil
/// or half of it, where bullets fly by all of it.
#[test]
fn recoil_patterns_are_converted() {
    for (tracking, kind, scale, reason) in [
        (1.0, "PREDICTIVE", 40.0, ""),
        (0.8, "PREDICTIVE", 40.0, "all of the recoil or half"),
        (0.5, "PREDICTIVE (CSGO)", 20.0, ""),
        (0.45, "PREDICTIVE (CSGO)", 20.0, "all of the recoil or half"),
    ] {
        let settings = format!("{PATTERN}\nPSRViewRecoilTracking={tracking}\nCategory=SemiAuto");
        let files = convert_with("Gun", &settings);
        let expected = [
            ("EnableRecoil?", flag(true)),
            ("RecoilType", text(kind)),
            ("RecoilLoopRangeStart", Value::Int(3)),
            ("RecoilLoopRangeEnd", Value::Int(4)),
            ("RecoilSpeed", float(2.0)),
            ("RecoilScaleADS", float(1.0)),
            ("RecoilScaleCrouch", float(0.5)),
            ("RecoilScaleADSCrouch", float(0.5)),
            ("ResetRecoil?", flag(true)),
            ("RecoilResetSpeed", float(2.0)),
            ("RecoilResetDelay", float(0.0)),
        ];
        files.assert_records(FILE, &expected);
        let views = [[0.0, 0.0], [0.5, -1.0], [0.0, -2.0], [-3.0, -2.0]];
        assert_points(
            &points(&files),
            &views.map(|view| view.map(|axis| axis * scale)),
        );
        let outcome = if reason.is_empty() {
            Outcome::Converted
        } else {
            Outcome::Approximated
        };
        files.assert_section(GUN, outcome, reason);
    }
}

/// The turn of a fast weapon ends before the next shot, and its view only goes back once the player
/// has stopped to shoot, by the largest sum of all turns.
#[test]
fn fast_patterns_go_on_while_shooting() {
    let settings = "PSRTimeToPeak=0.16\nTimeBetweenShots=0.1\nCategory=FullyAuto";
    let files = convert_with("Gun", &format!("{PATTERN}\n{settings}"));
    let farthest = 13.0_f64.sqrt();
    let expected = [
        ("RecoilSpeed", float((0.2_f64 / 0.09) as f32)),
        ("RecoilResetSpeed", float((0.2 / (farthest / 30.0)) as f32)),
        ("RecoilResetDelay", float(0.02)),
    ];
    files.assert_records(FILE, &expected);
    files.assert_section(GUN, Outcome::Converted, "");
}

/// The report says what else is not the same about a pattern: the random recoil, and where the
/// pattern starts again.
#[test]
fn differences_of_patterns_are_reported() {
    let random = format!("{PATTERN}\nMaxRecoilUp=1");
    let files = convert_with("Gun", &random);
    files.assert_section(GUN, Outcome::Approximated, "has no random recoil");
    files.assert_section(
        GUN,
        Outcome::Approximated,
        "starts again whenever the view is back",
    );
    let files = convert_with("Gun", &format!("{PATTERN}\nPSRAutoReset=false"));
    files.assert_records(FILE, &[("ResetRecoil?", flag(false))]);
    files.assert_section(GUN, Outcome::Converted, "");
    let nothing = "UsePerShotRecoil=true\nPSR0=0.0,0.0";
    let files = convert_with("Gun", nothing);
    files.assert_records(FILE, &[("EnableRecoil?", flag(false))]);
}

/// The sights change the speed, the recoil and the spread of a player who can use them.
#[test]
fn sights_are_converted() {
    let settings = "ADSMoveFactor=0.5\nRecoilADSScale=0.25\nMaxRecoilUp=1\nSpreadSSH=0,0,1,1\n\
                    SpreadMSH=0,0,2,2\nSpreadSSA=0,0,0.5,0.5\nSpreadMSA=0,0,1,1\nADSShoot=Bow";
    let sections = with(PROFILES, "Me", "MaxSpeed=600\nMaxCrouchSpeed=300");
    for (can_aim, factor) in [(true, 0.5), (false, 1.0)] {
        let gun = format!("CanAimDownSight={can_aim}\n{settings}");
        let files = convert("", &with(&sections, "Gun", &gun));
        let speeds = [
            ("MovSpeed", float(600.0)),
            ("ADSMovSpeed", float(600.0 * factor)),
            ("ADSCrouchMovSpeed", float(300.0 * factor)),
        ];
        files.assert_records("Box - Me.char", &speeds);
        let expected = [
            ("SpreadADS", float(factor)),
            ("SpreadADSCrouch", float(factor)),
            ("SpreadCrouch", float(1.0)),
            ("RecoilScaleADS", float(if can_aim { 0.25 } else { 1.0 })),
        ];
        files.assert_records(FILE, &expected);
        let (outcome, reason) = if can_aim {
            (Outcome::Approximated, "the second weapon that shoots too")
        } else {
            (Outcome::Converted, "")
        };
        files.assert_section(GUN, outcome, reason);
    }
}

/// A second weapon that neither hurts nor pushes anybody only has looks.
#[test]
fn harmless_second_weapons_are_not_reported() {
    for (settings, harms) in [
        ("DamagePerShot=0", false),
        ("DamagePerShot=1", true),
        ("DamagePerShot=0\nFlatKnockbackVertical=100", true),
        ("DamagePerShot=0\nExplosive=true", true),
        ("DamagePerShot=0\nExplosive=true\nDamageAtCenter=0", false),
    ] {
        let sections = with(PROFILES, "Gun", "AlsoShoot=Bow");
        let bow = format!("[Weapon Profile]\nName=Bow\nShotsPerClick=2\n{settings}\n");
        let files = convert("", &format!("{sections}{bow}"));
        let found = reasons(&files, GUN).contains("the second weapon that shoots too");
        assert_eq!(found, harms, "{settings}");
    }
}

/// Two weapons that shoot straight at the same time become one with the damage of both, also if the second one has
/// a longer pause (KovaaKs, 0x141091260). Others stay two.
#[test]
fn weapons_that_shoot_together_become_one() {
    let sections = with(
        PROFILES,
        "Gun",
        "AlsoShoot=Bow\nDamagePerShot=2\nType=Hitscan",
    );
    for (settings, is_one) in [
        ("", true),
        ("HeadshotCapable=true\nHeadshotMultiplier=3", true),
        ("TimeBetweenShots=0.2", true),
        ("ShotsPerClick=2", false),
        ("Type=Projectile", false),
        ("Explosive=true", false),
        ("SpreadSSH=0,0,1,1\nSpreadMSH=0,0,1,1", false),
    ] {
        let bow =
            format!("[Weapon Profile]\nName=Bow\nType=Hitscan\nDamagePerShot=3\n{settings}\n");
        let files = convert("", &format!("{sections}{bow}"));
        let head = if settings.contains("Headshot") {
            11.0
        } else {
            5.0
        };
        let [body, head] = if is_one { [5.0, head] } else { [2.0; 2] };
        let expected = [("BodyDamage", float(body)), ("HeadDamage", float(head))];
        files.assert_records(FILE, &expected);
        let found = reasons(&files, GUN).contains("the second weapon that shoots too");
        assert_eq!(found, !is_one, "{settings}");
    }
}

/// A weapon whose projectiles vanish at once gives way to that for the sights.
#[test]
fn weapons_only_for_the_sights_are_used() {
    let bow = "[Weapon Profile]\nName=Bow\nType=Hitscan\nDamagePerShot=30\n";
    let gun = "Type=Projectile\nMuzzleVelocityMin=X=300 Y=0 Z=0\nMuzzleVelocityMax=X=300 Y=0 Z=0\nADSShoot=Bow";
    for (can_aim, time, name) in [
        (true, "0.001", "Bow"),
        (false, "0.001", "Gun"),
        (true, "5", "Gun"),
    ] {
        let gun = format!("{gun}\nCanAimDownSight={can_aim}\nMaxTravelTime={time}");
        let files = convert("", &format!("{}{bow}", with(PROFILES, "Gun", &gun)));
        let damage = if name == "Bow" { 30.0 } else { 1.0 };
        let expected = [("BodyDamage", float(damage))];
        files.assert_records(&format!("Box - {name}.weap"), &expected);
        let found = reasons(&files, GUN).contains("without aiming down the sights");
        assert_eq!(found, name == "Bow", "{can_aim}, {time}");
    }
}

/// A weapon for the sights that does the same as the other one is no loss.
#[test]
fn equal_weapons_for_the_sights_are_not_reported() {
    let sections = with(
        PROFILES,
        "Gun",
        "CanAimDownSight=true\nADSShoot=Bow\nType=Hitscan",
    );
    for (settings, is_lost) in [
        ("TimeBetweenShots=0.045", false),
        ("TimeBetweenShots=0.1", true),
        ("DamagePerShot=0", true),
        ("DamagePerShot=2", true),
        ("ShotsPerClick=3", true),
        ("AlsoShoot=Gun", true),
        ("FlatKnockbackVertical=100", true),
    ] {
        let bow = "[Weapon Profile]\nName=Bow\nType=Hitscan\n";
        let files = convert("", &format!("{sections}{}", with(bow, "Bow", settings)));
        let found = reasons(&files, GUN).contains("the second weapon that shoots too");
        assert_eq!(found, is_lost, "{settings}");
    }
}

/// The report has no line for sights that change nothing and for aim assistance that shooting does
/// not start, but for others.
#[test]
fn only_what_does_something_is_reported() {
    let assistance =
        "AAAlpha=1\nAAMaxSpeed=10\nAAFOV=10\nTrackHorizontal=true\nTrackVertical=false";
    for (settings, reason) in [
        ("CanAimDownSight=true\nADSMoveFactor=1.0", ""),
        (
            "CanAimDownSight=true\nSpreadSSA=1,1,2,2",
            "spread in the sights",
        ),
        (
            "AAMode=2\nTriggerBotEnabled=true\nStickyLock=true\nHeadLock=true",
            "",
        ),
        ("AAMode=1", "aim assistance"),
        ("AAMode=1\nAAAlpha=0", ""),
        ("AAMode=1\nTrackHorizontal=false", ""),
        ("AlsoShoot=Bow", "the second weapon that shoots too"),
    ] {
        let files = convert_with("Gun", &format!("{assistance}\n{settings}"));
        let outcome = if reason.is_empty() {
            Outcome::Converted
        } else {
            Outcome::Approximated
        };
        files.assert_section(GUN, outcome, reason);
    }
}
