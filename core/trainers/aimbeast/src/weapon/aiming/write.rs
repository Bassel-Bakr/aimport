//! Writes the recoil pattern of a weapon and the places of its bullets.

use crate::AIMBEAST;
use crate::file::format::{StructArray, Tag, Value};
use crate::file::parts::{NamedValue, number, text};
use contracts::scenario::aiming::{Aiming, Pattern, Turn};
use contracts::scenario::profiles::{Spread, Weapon};
use geometry::maths::Maths;

/// Kind of recoil with a point for each bullet of one shot.
pub(crate) const MULTISHOT: &str = "PREDICTIVE (MULTISHOT)";

/// Returns the records for where the shots of a weapon go, and adds the reasons for what is not the
/// same.
pub(crate) fn records(weapon: &Weapon, reasons: &mut Vec<&'static str>) -> Vec<NamedValue> {
    let Aiming {
        places,
        pattern,
        sights,
    } = &weapon.aiming;
    let mut records = Vec::new();
    if weapon.spread != Spread::default() {
        records.push(("SpreadADS", number(sights.spread)));
        records.push(("SpreadADSCrouch", number(sights.spread)));
    }
    if !places.is_empty() {
        records.extend(place_records(places, reasons));
        return records;
    }
    let mut crouched = 1.0;
    if let Some(pattern) = pattern {
        crouched = pattern.crouched;
        records.extend(pattern_records(pattern, weapon.shot_interval));
        records.extend(return_records(pattern, weapon.shot_interval));
        reasons.extend(pattern_reasons(pattern, weapon));
    }
    records.extend([
        ("RecoilScaleADS", number(sights.recoil)),
        ("RecoilScaleCrouch", number(crouched)),
        ("RecoilScaleADSCrouch", number(sights.recoil * crouched)),
    ]);
    records
}

/// Returns the part of a recoil pattern that the view follows: all of it or half.
fn followed(pattern: &Pattern) -> f64 {
    if pattern.tracking >= AIMBEAST.weapon_aiming_write.most {
        1.0
    } else {
        AIMBEAST.weapon_aiming_write.half
    }
}

/// Tells whether the view goes back before the next shot of a player who holds the button.
fn is_back(pattern: &Pattern, interval: f64) -> bool {
    pattern.recovery.is_some() && pattern.time < interval
}

/// Lists what is not the same about a weapon with a recoil pattern.
fn pattern_reasons(pattern: &Pattern, weapon: &Weapon) -> impl Iterator<Item = &'static str> {
    let starts_again = weapon.is_automatic && is_back(pattern, weapon.shot_interval);
    let reasons = [
        (
            pattern.tracking != followed(pattern),
            "the view follows all of the recoil or half of it in Aimbeast",
        ),
        (
            weapon.recoil.is_some(),
            "a weapon with a recoil pattern has no random recoil in Aimbeast",
        ),
        (
            starts_again,
            "the recoil pattern starts again whenever the view is back, also between two shots",
        ),
    ];
    let reasons = reasons.into_iter();
    reasons.filter_map(|(is_lost, reason)| is_lost.then_some(reason))
}

/// Returns the time of a turn that ends before the next shot.
fn turn_time(pattern: &Pattern, interval: f64) -> f64 {
    let longest = AIMBEAST.weapon_aiming_write.part_of_interval
        * interval.max(AIMBEAST.common_weapons.shortest_interval);
    pattern
        .time
        .min(longest)
        .max(AIMBEAST.weapon_aiming_write.shortest_turn)
}

/// Returns the records for the turns of a recoil pattern.
fn pattern_records(pattern: &Pattern, interval: f64) -> Vec<NamedValue> {
    let share = followed(pattern);
    let kind = if share == 1.0 {
        "PREDICTIVE"
    } else {
        "PREDICTIVE (CSGO)"
    };
    let speed = AIMBEAST.weapon_aiming_write.turn / turn_time(pattern, interval);
    let end = pattern.kicks.len() as i32 + 1;
    vec![
        ("EnableRecoil?", Value::Bool(true)),
        ("RecoilType", text(kind)),
        ("RecoilPattern", points(views(&pattern.kicks, share))),
        (
            "RecoilLoopRangeStart",
            Value::Int(pattern.restart as i32 + 2),
        ),
        ("RecoilLoopRangeEnd", Value::Int(end)),
        ("RecoilSpeed", number(speed)),
        ("ResetRecoil?", Value::Bool(pattern.recovery.is_some())),
    ]
}

/// Returns the records for the way back of the view, if it has any.
fn return_records(pattern: &Pattern, interval: f64) -> Vec<NamedValue> {
    let Some(speed) = pattern.recovery else {
        return Vec::new();
    };
    let (angle, delay) = if is_back(pattern, interval) {
        (largest(pattern.kicks.iter().copied()), 0.0)
    } else {
        let end = AIMBEAST.weapon_aiming_write.after_interval
            * interval.max(AIMBEAST.common_weapons.shortest_interval);
        (
            largest(sums(&pattern.kicks)),
            (end - turn_time(pattern, interval)).max(0.0),
        )
    };
    let time = (angle / speed).max(AIMBEAST.weapon_aiming_write.shortest_turn);
    vec![
        (
            "RecoilResetSpeed",
            number(AIMBEAST.weapon_aiming_write.turn / time),
        ),
        ("RecoilResetDelay", number(delay)),
    ]
}

/// Returns the largest of some angles.
fn largest(turns: impl Iterator<Item = Turn>) -> f64 {
    turns.map(Turn::size).fold(0.0, f64::max)
}

/// Returns the sum of the turns after each shot, with none before the first one.
fn sums(kicks: &[Turn]) -> impl Iterator<Item = Turn> {
    let sums = kicks.iter().scan(Turn::default(), |sum, kick| {
        sum.up += kick.up;
        sum.right += kick.right;
        Some(*sum)
    });
    std::iter::once(Turn::default()).chain(sums)
}

/// Returns the points for the view after each shot, which follows a share of the turns. Y goes down.
fn views(kicks: &[Turn], share: f64) -> impl Iterator<Item = [f64; 2]> {
    let scale = AIMBEAST.weapon_aiming_write.per_degree * share;
    sums(kicks).map(move |sum| [scale * sum.right, -scale * sum.up])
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
    let place = |angle: f64| {
        AIMBEAST.weapon_aiming_write.place
            * angle
                .clamp(
                    -AIMBEAST.weapon_aiming_write.widest,
                    AIMBEAST.weapon_aiming_write.widest,
                )
                .to_radians()
                .tangent()
    };
    let places = places
        .iter()
        .map(|turn| [place(turn.right), place(turn.up)]);
    vec![
        ("EnableRecoil?", Value::Bool(true)),
        ("RecoilType", text("PREDICTIVE (Multishot)")),
        ("RecoilPattern", points(places)),
        ("RecoilScaleADS", number(1.0)),
        ("RecoilScaleCrouch", number(1.0)),
        ("RecoilScaleADSCrouch", number(1.0)),
    ]
}

/// Builds a list of points, each with X and Y.
fn points(points: impl Iterator<Item = [f64; 2]>) -> Value {
    let points = points.map(|axes| vec![Tag::point(axes.map(|axis| axis as f32))]);
    Value::Structs(StructArray {
        name: "RecoilPattern".into(),
        array_index: 0,
        struct_name: "Vector2D".into(),
        guid: [0; 16],
        elements: points.collect(),
    })
}
