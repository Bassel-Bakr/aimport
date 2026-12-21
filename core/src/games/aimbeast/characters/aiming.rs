//! Writes where the shots of a weapon go besides its random spread and recoil
//! (docs/porting-followup.md, C-058).

use crate::games::aimbeast::format::{StructArray, Tag, Value};
use crate::games::aimbeast::parts::{NamedValue, number, text};
use crate::model::aiming::{Aiming, Turn};
use crate::model::profiles::Weapon;

/// Number of a point for a place whose angle has a tangent of 1.
const PLACE: f64 = 500.0;

/// Largest angle of a bullet off the crosshair, which keeps its tangent small.
const WIDEST: f64 = 80.0;

/// Returns the records for where the shots of a weapon go, and adds the reasons for what is not the
/// same.
pub(super) fn records(weapon: &Weapon, reasons: &mut Vec<&'static str>) -> Vec<NamedValue> {
    let Aiming { places } = &weapon.aiming;
    if places.is_empty() {
        Vec::new()
    } else {
        place_records(places, reasons)
    }
}

/// Returns the records for the places of the bullets of one shot. The first one always flies to the
/// crosshair.
fn place_records(places: &[Turn], reasons: &mut Vec<&'static str>) -> Vec<NamedValue> {
    let mut places = places.to_vec();
    places.sort_by(|a, b| a.size().total_cmp(&b.size()));
    if places[0].size() > 0.0 {
        reasons.push("the first bullet of an Aimbeast shot always flies to the crosshair");
        places[0] = Turn::default();
    }
    let place = |angle: f64| PLACE * angle.clamp(-WIDEST, WIDEST).to_radians().tan();
    let points = places
        .iter()
        .map(|turn| [place(turn.right), place(turn.up)]);
    vec![
        ("EnableRecoil?", Value::Bool(true)),
        ("RecoilType", text("PREDICTIVE (Multishot)")),
        ("RecoilPattern", pattern(points)),
        ("RecoilScaleADS", number(1.0)),
        ("RecoilScaleCrouch", number(1.0)),
        ("RecoilScaleADSCrouch", number(1.0)),
    ]
}

/// Builds a list of points, each with X and Y.
fn pattern(points: impl Iterator<Item = [f64; 2]>) -> Value {
    let points = points.map(|axes| vec![Tag::point(axes.map(|axis| axis as f32))]);
    Value::Structs(StructArray {
        name: "RecoilPattern".into(),
        array_index: 0,
        struct_name: "Vector2D".into(),
        guid: [0; 16],
        elements: points.collect(),
    })
}
