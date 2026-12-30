//! Reads how a bot leaps and blinks, for a scenario that is played (docs/app.md).

use crate::AIMBEAST;
use crate::file::files::Profile;
use crate::flight::wings::looks;
use constants::Numbers;
use contracts::scenario::profiles::{Hitbox, Range};
use simulation::zones::bursts::{Bursting, Bursts};

/// The rules by which bots leap and blink (docs/logic.md).
static BURSTS: Numbers<Bursting> = Numbers::new("aimbeast/bursts");

/// Reads the rules.
pub(crate) fn load() {
    BURSTS.load();
}

/// The directions of a leap or a blink, with their names in the rules and in the files.
const WAYS: [(&str, &str); 8] = [
    ("ahead", "Forward"),
    ("back", "Back"),
    ("right", "Right"),
    ("left", "Left"),
    ("left_ahead", "LeftForward"),
    ("left_back", "LeftBack"),
    ("right_back", "RightBack"),
    ("right_ahead", "RightForward"),
];

/// Returns how a bot leaps and blinks, if it does.
pub(crate) fn bursts(bot: &Profile, hitbox: &Hitbox) -> Option<Bursts> {
    if !bot.flag("EnableLeap?") && !bot.flag("EnableBlink?") {
        return None;
    }
    let numbers = &AIMBEAST.play_bursts;
    let mut settings = looks(bot, hitbox);
    settings.push((
        "keeps_own_way".into(),
        is(bot.is_from(numbers.keeps_own_way)),
    ));
    settings.push(("looks_up_and_down".into(), is(looks_up_and_down(bot))));
    settings.extend(common(bot, "leap", "Leap"));
    settings.extend(common(bot, "blink", "Blink"));
    settings.extend(leap(bot));
    settings.extend(blink(bot));
    let settings = settings.iter().map(|(name, value)| (name.as_str(), *value));
    let settings = settings.collect::<Vec<_>>();
    Some(BURSTS.bursts(&settings, bot.number("JumpVelocity")))
}

/// Tells whether a bot looks for a floor and a ceiling. The game only does that for bots with one of two flights, whose names it also knows in small letters there (AB_M_BOT
/// 52103 and 53296).
fn looks_up_and_down(bot: &Profile) -> bool {
    let system = bot.text("Fly System");
    let flies = ["V1", "V2 (LMP)"]
        .iter()
        .any(|it| system.eq_ignore_ascii_case(it));
    flies && bot.flag("EnableBotMovement?") && !bot.flag("DisableWallDetection?")
}

/// Returns 1 if something is so, and else 0.
fn is(value: bool) -> f64 {
    f64::from(u8::from(value))
}

/// Returns both ends of a range with their names in the rules.
fn ends(name: &str, range: Range) -> [(String, f64); 2] {
    [
        (format!("{name}.min"), range.min),
        (format!("{name}.max"), range.max),
    ]
}

/// Reads the settings that leaps and blinks have in common.
fn common(bot: &Profile, name: &str, key: &str) -> Vec<(String, f64)> {
    let pause = bot.switched_range(
        &format!("{key}RandomizeInterval"),
        &format!("{key}Interval"),
        &format!("{key}IntervalMax"),
    );
    let flags = [
        ("is_on", format!("Enable{key}?")),
        ("is_by_hit", format!("{key}OnHit?")),
        ("follows", format!("{key}TowardsMovDir?")),
        ("avoids_walls", format!("Enable{key}WallDetection?")),
    ];
    let mut settings = Vec::from(ends(&format!("{name}.pause"), pause));
    settings.push((
        format!("{name}.chance"),
        bot.number(&format!("{key}Chance")),
    ));
    settings.extend(flags.map(|(flag, key)| (format!("{name}.{flag}"), is(bot.flag(&key)))));
    settings.extend(WAYS.map(|(way, side)| {
        let weight = bot.number(&format!("{key}{side}Weight"));
        (format!("{name}.{way}.weight"), weight)
    }));
    settings
}

/// Reads the speed of leaps.
fn leap(bot: &Profile) -> impl Iterator<Item = (String, f64)> {
    let speed = bot.range("LeapDistanceMin", "LeapDistanceMax");
    let up = Range {
        min: bot.signed("Leap Z Boost Min"),
        max: bot.signed("Leap Z Boost Max"),
    };
    let speed = ends("leap.speed", speed).into_iter();
    speed.chain(ends("leap.up", up))
}

/// Reads the ways and the times of blinks. The game compares the whole name of how evenly they go (84043 to 84123 in `AB_M_BOT`), and only lets them lead a bot that moves by itself (13400).
fn blink(bot: &Profile) -> Vec<(String, f64)> {
    let numbers = &AIMBEAST.play_bursts;
    let tilt = Range {
        min: bot.signed("BlinkAngleMin"),
        max: bot.signed("BlinkAngleMax"),
    };
    let longest = if bot.is_from(numbers.drawn_time) {
        "BlinkDurationMax"
    } else {
        "BlinkDuration"
    };
    let kind = bot.text("BlinkInterpolationType");
    let starts_slowly = if bot.is_exact() {
        kind == "EASE IN" || kind == "EASE IN OUT"
    } else {
        kind.starts_with("EASE IN")
    };
    let can_steer = !bot.is_exact() || bot.flag("EnableBotMovement?");
    let part = |key: &str| match bot.value(key) {
        Some(_) => bot.number(key),
        None => numbers.usual_part,
    };
    let has_speed = bot.text("BlinkDurationType") == "SPEED";
    let named = [
        ("blink.has_speed", is(has_speed)),
        ("blink.starts_slowly", is(starts_slowly)),
        (
            "blink.ends_slowly",
            is(kind == "EASE OUT" || kind == "EASE IN OUT"),
        ),
        ("blink.is_open", is(bot.flag("OverrideActiveBlink?"))),
        (
            "blink.steers",
            is(bot.flag("Override Movement Dir To Blink Dir?") && can_steer),
        ),
        ("blink.ahead.part", part("BlinkForwardAngleMultiplier")),
        ("blink.back.part", part("BlinkBackAngleMultiplier")),
        ("blink.is_even", is(bot.is_from(numbers.is_even))),
        ("blink.tilts_first", is(bot.is_from(numbers.tilts_first))),
        ("blink.is_shortened", is(bot.is_from(numbers.is_shortened))),
    ];
    let mut settings = Vec::from(named.map(|(name, value)| (name.to_owned(), value)));
    settings.extend(ends(
        "blink.way",
        bot.range("BlinkDistanceMin", "BlinkDistanceMax"),
    ));
    settings.extend(ends("blink.tilt", tilt));
    settings.extend(ends("blink.time", bot.range("BlinkDuration", longest)));
    settings.extend(ends(
        "blink.speed",
        bot.range("BlinkSpeedMin", "BlinkSpeedMax"),
    ));
    settings
}

#[cfg(test)]
mod tests;
