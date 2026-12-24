//! Reads where the shots of a weapon go besides its random spread and recoil
//! (docs/porting-followup.md, C-058).

use crate::file::files::Profile;
use crate::file::format::TagValue;
use crate::file::format::Value;
use crate::weapon::aiming::write::HALF;
use crate::weapon::aiming::write::MULTISHOT;
use crate::weapon::aiming::write::PER_DEGREE;
use crate::weapon::aiming::write::PLACE;
use crate::weapon::aiming::write::TURN;
use contracts::model::aiming::Aiming;
use contracts::model::aiming::Pattern;
use contracts::model::aiming::Sights;
use contracts::model::aiming::Turn;

/// Reads where the shots of a weapon go. Each point has this number of bullets if every one has its
/// own place.
pub(crate) fn read(profile: &Profile, bullets: f64) -> Aiming {
    let kind = profile.text("RecoilType").to_ascii_uppercase();
    let points = points(profile);
    let is_on = profile.flag("EnableRecoil?");
    let places = if is_on && kind == MULTISHOT {
        places(&points, profile.number("RecoilScale"), bullets as usize)
    } else {
        Vec::new()
    };
    let tracking = match kind.as_str() {
        "PREDICTIVE" => Some(1.0),
        "PREDICTIVE (CSGO)" => Some(HALF),
        _ => None,
    };
    let tracking = tracking.filter(|_| is_on && points.len() > 1);
    Aiming {
        places,
        pattern: tracking.map(|tracking| pattern(profile, &points, tracking)),
        sights: Sights::default(),
    }
}

/// Returns the points of the recoil pattern.
fn points(profile: &Profile) -> Vec<[f64; 2]> {
    let Some(Value::Structs(array)) = profile.value("RecoilPattern") else {
        return Vec::new();
    };
    let points = array.elements.iter().flatten();
    let points = points.filter_map(|tag| match tag.value {
        TagValue::Point(axes) => Some(axes.map(f64::from)),
        _ => None,
    });
    points.collect()
}

/// Reads the places of the bullets of one shot, with this number of them at each point.
fn places(points: &[[f64; 2]], scale: f64, bullets: usize) -> Vec<Turn> {
    let [x, y] = points.first().copied().unwrap_or_default();
    let angle = |length: f64| (length * scale / PLACE).atan().to_degrees();
    let places = points.iter().map(|point| Turn {
        up: angle(point[1] - y),
        right: angle(point[0] - x),
    });
    places
        .flat_map(|place| std::iter::repeat_n(place, bullets))
        .collect()
}

/// Reads a recoil pattern of at least two points, of which the view follows a part.
fn pattern(profile: &Profile, points: &[[f64; 2]], tracking: f64) -> Pattern {
    let scale = profile.number("RecoilScale");
    let each = scale / PER_DEGREE / tracking;
    let mut kicks: Vec<_> = points
        .windows(2)
        .map(|ends| Turn {
            up: (ends[0][1] - ends[1][1]) * each,
            right: (ends[1][0] - ends[0][0]) * each,
        })
        .collect();
    let restart = repeat(&mut kicks, loop_range(profile));
    let speed = profile.number("RecoilResetSpeed");
    let time = |speed: f64| TURN / speed.max(f64::MIN_POSITIVE);
    let largest = kicks.iter().map(|kick| kick.size()).fold(0.0, f64::max);
    let returns = profile.flag("ResetRecoil?") && speed > 0.0;
    Pattern {
        restart,
        kicks,
        tracking,
        time: time(profile.number("RecoilSpeed")),
        recovery: returns.then(|| largest / time(speed)),
        crouched: profile.number("RecoilScaleCrouch") / scale.max(f64::MIN_POSITIVE),
    }
}

/// Returns the indices of the first turn that a pattern repeats, and of the first one after these.
fn loop_range(profile: &Profile) -> [usize; 2] {
    ["RecoilLoopRangeStart", "RecoilLoopRangeEnd"].map(|key| profile.number(key) as usize)
}

/// Adds the turns that follow on the last one of a pattern, unless they are its last ones anyway.
/// Returns where these begin. Without any, the view stays where it is.
fn repeat(kicks: &mut Vec<Turn>, [start, end]: [usize; 2]) -> usize {
    let first = start.max(2) - 2;
    let last = end.saturating_sub(1).min(kicks.len());
    if first < last && last == kicks.len() {
        return first;
    }
    let restart = kicks.len();
    let mut repeated = kicks.get(first..last).unwrap_or_default().to_vec();
    if repeated.is_empty() {
        repeated.push(Turn::default());
    }
    kicks.append(&mut repeated);
    restart
}
