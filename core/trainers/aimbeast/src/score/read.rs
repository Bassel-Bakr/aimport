//! Reads what gives points and what multiplies the score.

use crate::file::format::{Tag, TagValue, Value};
use crate::score::factor::WHOLE_POINTS;
use crate::score::write::NO_DEBT;
use contracts::report::Report;
use contracts::scenario::profiles::Player;
use contracts::scenario::{BotKind, Losses, Multipliers, Points};
use support::settings::Settings;

/// Reads what gives points, except for events.
pub(crate) fn points(settings: &Settings) -> Points {
    let per_kill = settings.sourced_number("ScorePerKill");
    let key = "DivideByLifetime(ScorePerKill)";
    let by_lifetime = per_kill.value > 0.0 && settings.flag(key);
    Points {
        per_kill,
        by_lifetime: settings.sourced(by_lifetime, &[key][..usize::from(by_lifetime)]),
        per_body_hit: settings.sourced_number("ScorePerBodyHit"),
        per_headshot: settings.sourced_number("ScorePerHeadshot"),
        only_headshots: settings.sourced(settings.flag("OnlyHeadshot?"), &["OnlyHeadshot?"]),
        others: !settings.is_default("ScoringSystem"),
        ..Points::default()
    }
}

/// Reads the points that each reload takes, which the game rounds. A value below 0 does nothing.
pub(crate) fn losses(settings: &Settings) -> Losses {
    let mut per_reload = settings.sourced_number("ScorePenaltyPerWeaponReload");
    per_reload.value = per_reload.value.max(0.0).round();
    let takes_points = per_reload.value > 0.0;
    per_reload.caveats.extend(takes_points.then_some(NO_DEBT));
    Losses {
        per_reload,
        stops_at_zero: takes_points,
        ..Losses::default()
    }
}

/// Reads both multipliers, which may be the same. The score has the square root of each
/// (docs/porting-followup.md, C-028).
pub(crate) fn multipliers(settings: &Settings, report: &mut Report) -> Multipliers {
    let mut multipliers = Multipliers::default();
    for key in ["PrimaryScoreMultiplier", "SecondaryScoreMultiplier"] {
        let sources = settings.describe(&[key]);
        let multiplier = match settings.text(key).to_ascii_uppercase().as_str() {
            "ACCURACY" => &mut multipliers.accuracy,
            "CRITICAL RATE" => &mut multipliers.critical_rate,
            "DAMAGE DONE" => &mut multipliers.damage_done,
            "KILLS/DEATHS" => &mut multipliers.kills_per_death,
            "TIME REMAINING" => &mut multipliers.time_left,
            "NONE" => continue,
            _ => {
                let reason = "Aimbeast does not know this multiplier, so it has no effect";
                report.add(&sources, None, &[reason]);
                continue;
            }
        };
        multiplier.value += 0.5;
        multiplier.sources.extend(sources);
    }
    multipliers
}

/// Reads the points that these events take for each miss, and reports all other
/// active ones. The first entries are active.
pub(crate) fn read_events(
    settings: &Settings,
    events: Option<&Value>,
    points: &mut Points,
    losses: &mut Losses,
    report: &mut Report,
) {
    let events = match events {
        Some(Value::Structs(events)) if settings.flag("Enable Events?") => events,
        _ => return,
    };
    let active = settings.number("Events Amount").unwrap_or_default() as usize;
    for (number, event) in (1..).zip(&events.elements).take(active) {
        let trigger = text_field(event, "EventTrigger");
        let always = trigger == "ON MISS" && number_field(event, "EventChance") >= 1.0;
        let effects = match field(event, "EventsTriggered") {
            Some(TagValue::Structs(effects)) => effects.elements.as_slice(),
            _ => &[],
        };
        let count = number_field(event, "EventTriggeredAmount") as usize;
        for effect in effects.iter().take(count) {
            let label = text_field(effect, "EventTriggered").to_ascii_uppercase();
            let (amount, is_penalty) = match label.as_str() {
                "POINTS PENALTY" => (number_field(effect, "PointsPenaltyAmount"), true),
                "POINTS BONUS" => (number_field(effect, "PointsBonusAmount"), false),
                _ => (0.0, false),
            };
            let source = format!("event {number}: {trigger}, {label} {amount}");
            if always && is_penalty && amount > 0.0 {
                losses.per_miss.value += amount;
                report.expect(vec![source.clone()]);
                losses.per_miss.sources.push(source);
            } else {
                points.others |= label == "POINTS BONUS";
                report.add(&[source], None, &["this event is not converted yet"]);
            }
        }
    }
    losses.stops_at_zero = true;
    if losses.per_miss.value > 0.0 {
        losses.per_miss.caveats.push(NO_DEBT);
    }
}

/// Finds a struct field by its name without the generated suffix.
pub(crate) fn field<'a>(tags: &'a [Tag], name: &str) -> Option<&'a TagValue> {
    let mut tags = tags.iter();
    tags.find(|tag| tag.name.to_string().split('_').next() == Some(name))
        .map(|tag| &tag.value)
}

/// Returns a text field, which is empty if it is missing.
pub(crate) fn text_field(tags: &[Tag], name: &str) -> String {
    match field(tags, name) {
        Some(TagValue::Str(text)) => text.to_string(),
        _ => String::new(),
    }
}

/// Returns a number field, which is 0 if it is missing.
pub(crate) fn number_field(tags: &[Tag], name: &str) -> f64 {
    match field(tags, name) {
        Some(TagValue::Int(number)) => f64::from(*number),
        Some(TagValue::Float(number)) => f64::from(*number),
        _ => 0.0,
    }
}

/// Multiplies the points by the factors of the bots for a kill, a hit on the body
/// and one on the head, if all bots have the same ones. Aimbeast rounds the result each time that it
/// adds it, but not what is divided by a life time.
pub(crate) fn multiply(points: &mut Points, factors: &[[f64; 3]]) {
    let is_even = factors.windows(2).all(|both| both[0] == both[1]);
    let shared = factors.first().filter(|_| is_even).unwrap_or(&[1.0; 3]);
    let all = [
        (&mut points.per_kill, !points.by_lifetime.value),
        (&mut points.per_body_hit, true),
        (&mut points.per_headshot, true),
    ];
    for ((points, is_whole), factor) in all.into_iter().zip(shared) {
        if is_whole && points.value.fract() != 0.0 {
            points.caveats.push(WHOLE_POINTS);
        }
        if is_whole || *factor != 1.0 {
            points.value = (points.value * factor).round();
        }
        if !is_even {
            let caveat = "the bots have different factors for points, which are not converted yet";
            points.caveats.push(caveat);
        } else if *factor != 1.0 {
            points
                .caveats
                .push("the bots' own factor for these points is included");
        }
    }
}

/// Tells whether each hit on the body kills any of these bots with a single bullet that does not have to fly. Only then
/// points for the health that is left are worth the same in every game (docs/porting-followup.md, C-069).
pub(crate) fn kills_at_once(player: &Player, kinds: &[BotKind]) -> bool {
    let mut weapons = player.weapons.iter().map(|it| &it.value);
    if weapons.any(|weapon| weapon.projectile.is_some() || weapon.bullets != 1.0) {
        return false;
    }
    let damages = player.weapons.iter().map(|it| it.value.damage.body);
    let weakest = damages.fold(f64::INFINITY, f64::min);
    let mut bots = kinds.iter().filter_map(|kind| kind.profile.as_ref());
    bots.all(|bot| !bot.value.survives(weakest))
}
