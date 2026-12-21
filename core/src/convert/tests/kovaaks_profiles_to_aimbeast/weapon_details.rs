//! Tests for the details of weapons from KovaaKs to Aimbeast (docs/porting-followup.md, C-058).

use super::*;
use crate::games::aimbeast::format::TagValue;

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
        let [half, whole] = [0.5_f32, 1.0].map(|angle| 500.0 * angle.to_radians().tan());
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
