//! Reads the movement patterns of bots from their dodge profiles.

#[cfg(test)]
mod tests;

use crate::common::times::{counted, is_mixed, times};
use crate::common::turns::turns;
use crate::file::kinds::DODGE;
use crate::file::profiles::Profiles;
use crate::movement::keys::{alone, crossed};
use contracts::SCENARIO;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{
    First, Flight, Half, Heading, Held, Jumps, Movement, Pattern, Range, Reaction, Renewal, Start,
    Swing, WallTurn,
};
use support::settings::Settings;

/// Reads a movement pattern for a bot that moves in some way. It jumps and uses
/// a jetpack with the same input, and flies up and down with the inputs for
/// jumping and crouching. Its reaction to hits only counts if it moves.
pub(crate) fn pattern(
    name: &str,
    weight: f64,
    profile: &Settings,
    movement: &Movement,
    reaction: Option<Reaction>,
) -> Pattern {
    let swing = |toggle, keys: [&str; 2], factors: [&str; 2]| {
        let time = profile.range(keys[0], keys[1]);
        let factor = |key| profile.number(key).unwrap_or(1.0);
        profile.flag(toggle).then(|| Swing {
            there: counted(time.times(factor(factors[0]))),
            back: counted(time.times(factor(factors[1]))),
            ..Swing::default()
        })
    };
    let sideways = swing(
        "ToggleLeftRight",
        ["MinLRTimeChange", "MaxLRTimeChange"],
        ["LeftStrafeTimeMult", "RightStrafeTimeMult"],
    );
    let forward = swing(
        "ToggleForwardBack",
        ["MinFBTimeChange", "MaxFBTimeChange"],
        ["ForwardTimeMult", "BackTimeMult"],
    );
    let [min, max] = ["MinTargetDistance", "MaxTargetDistance"].map(|key| profile.signed(key));
    let distance = Range::new(min, max.max(min));
    let keeps_distance = distance.min > 0.0 || distance.max < SCENARIO.profiles.farthest;
    let can_jump = movement.jetpack.is_some() || movement.jump_speed.max > 0.0;
    Pattern {
        name: name.to_owned(),
        weight,
        time: own_time(profile),
        draws: [None; 2],
        sideways: sideways.map(|swing| Swing {
            pause: times(profile, "StrafeSwapMinPause", "StrafeSwapMaxPause"),
            ..swing
        }),
        forward: forward.map(|swing| Swing {
            first: first_time(profile, &swing),
            ..swing
        }),
        upward: movement
            .flight
            .and_then(|flight| upward(profile).or_else(|| falling(profile, flight))),
        lifts: movement.flight.map_or([None; 2], |_| lifts(profile)),
        slope: None,
        line: None,
        first: First {
            upward: movement.flight.and_then(|_| first_height(profile)),
            ..first(profile)
        },
        detour: None,
        jumps: jumps(profile).filter(|_| movement.flight.is_none() && can_jump),
        crouching: None,
        distance: keeps_distance.then_some(distance),
        arrives: false,
        mate_distance: None,
        crossing: None,
        turns: false,
        renewal: Some(Renewal {
            returns: [true, false].map(|sideways| returns(profile, sideways)),
            at_spawn: false,
        }),
        walls: at_walls(profile),
        reaction: reaction.filter(|_| movement.speed > 0.0),
        trail: None,
        observed: None,
        recording: None,
    }
}

/// Returns the time of the first way ahead or back, which has no factor, if a later one has (docs/porting-followup.md, C-038).
fn first_time(profile: &Settings, swing: &Swing) -> Option<Range> {
    let time = times(profile, "MinFBTimeChange", "MaxFBTimeChange");
    (swing.there != time || swing.back != time).then_some(time)
}

/// Returns how long a bot takes a pattern that has its own time for that. Only its longest time
/// decides whether it does (docs/porting-followup.md, C-013).
fn own_time(profile: &Settings) -> Option<Range> {
    let [min, max] = ["MinProfileChangeTime", "MaxProfileChangeTime"];
    let counts = profile.number(max).is_some_and(|max| max > 0.0);
    counts.then(|| times(profile, min, max))
}

/// Returns when a bot turns around because of a wall. It reacts either to each touch, or to its own low
/// speed.
fn at_walls(profile: &Settings) -> Option<WallTurn> {
    let is_touch = profile.flag("CounterStrafeOnCollision");
    let speed = profile.number("BlockedMovementPercent");
    let speed = speed.filter(|speed| !is_touch && *speed > 0.0);
    (is_touch || speed.is_some()).then(|| WallTurn {
        delay: times(
            profile,
            "BlockedMovementReactionMin",
            "BlockedMovementReactionMax",
        ),
        speed,
        gap: 0.0,
        ahead: false,
    })
}

/// Returns the first directions of a bot, which a missing setting means too.
fn first(profile: &Settings) -> First {
    let start = |toggle, key, there, back, usual| {
        let half = match profile.text(key) {
            _ if never_begins(profile, toggle == "ToggleLeftRight") => usual,
            "Random" => return None,
            text if text == there => Half::There,
            text if text == back => Half::Back,
            _ => usual,
        };
        let returns = returns(profile, toggle == "ToggleLeftRight");
        profile.flag(toggle).then_some(Start { half, returns })
    };
    let sideways = "InitialRightMovementState";
    let forward = "InitialForwardMovementState";
    First {
        sideways: start("ToggleLeftRight", sideways, "Left", "Right", Half::Back),
        forward: start("ToggleForwardBack", forward, "Forward", "Back", Half::There),
        upward: None,
    }
}

/// Returns the first direction of a bot that flies up and down with its keys in turns, which is up. It goes on with the other
/// key in its next life.
fn first_height(profile: &Settings) -> Option<Start> {
    turns(profile).map(|_| Start {
        half: Half::There,
        returns: false,
    })
}

/// Tells whether a bot never takes the first direction of its settings to the sides, or ahead and back.
fn never_begins(profile: &Settings, sideways: bool) -> bool {
    !returns(profile, sideways) && !matches!(profile.text(resets(sideways)), "" | "InitialSpawn")
}

/// Returns the name of the setting for when a bot takes its first direction to the sides, or ahead and back.
fn resets(sideways: bool) -> &'static str {
    if sideways {
        "InitialLeftRightStrafeResetBehavior"
    } else {
        "InitialForwardBackStrafeResetBehavior"
    }
}

/// Tells whether a bot takes its first direction to the sides, or ahead and back, again in each life
/// and with each change of its profile.
fn returns(profile: &Settings, sideways: bool) -> bool {
    profile.text(resets(sideways)) == "EverySpawn"
}

/// Reads how a bot that does not fly uses its jump key, if it does. If it takes turns with the
/// key for crouching, its chances do not matter (docs/porting-followup.md).
fn jumps(profile: &Settings) -> Option<Jumps> {
    in_turns(profile).or_else(|| rising(profile))
}

/// Reads when a bot holds one of its keys for jumping and crouching, or for flying up and down, if it takes turns with them.
fn in_turns(profile: &Settings) -> Option<Jumps> {
    turns(profile).map(|Swing { there, pause, .. }| Jumps {
        interval: there,
        held: Held::InTurns { pause },
    })
}

/// Reads when a bot holds its key for jumping or flying up by chance, if it does.
fn rising(profile: &Settings) -> Option<Jumps> {
    let interval = times(profile, "MinJumpTime", "MaxJumpTime");
    by_chance(profile.number("JumpFrequency")?, interval)
}

/// Returns when a bot holds a key with this chance in each interval, if it ever does.
fn by_chance(chance: f64, interval: Range) -> Option<Jumps> {
    let held = Held::ByChance(chance.min(1.0));
    (chance > 0.0).then_some(Jumps { interval, held })
}

/// Reads when a flying bot holds its keys for up and for down.
fn lifts(profile: &Settings) -> [Option<Jumps>; 2] {
    if let Some(in_turns) = in_turns(profile) {
        return [Some(in_turns); 2];
    }
    let interval = times(profile, "MinCrouchTime", "MaxCrouchTime");
    let sinking = profile.number("CrouchInAirFrequency");
    [
        rising(profile),
        sinking.and_then(|chance| by_chance(chance, interval)),
    ]
}

/// Reads how a flying bot moves up and down, if it does both.
fn upward(profile: &Settings) -> Option<Swing> {
    let inputs = ["JumpFrequency", "CrouchInAirFrequency"];
    let does_both = inputs.iter().all(|key| profile.signed(key) > 0.0);
    let by_chance = || {
        let [up, down] = lifts(profile);
        crossed([up?, down?])
    };
    turns(profile).or_else(|| does_both.then(by_chance).flatten())
}

/// Reads how a flying bot moves up and down that only holds its key for up. Without it, gravity pulls it down, or it stays where it is if there is none.
fn falling(profile: &Settings, flight: Flight) -> Option<Swing> {
    let rises = flight.up_speed > 0.0 && flight.up_acceleration > 0.0;
    let is_free = flight.whole.is_none();
    let [up, None] = lifts(profile) else {
        return None;
    };
    up.filter(|_| rises && is_free).and_then(alone)
}

/// Tells whether a bot stops turning, jumping or crouching at some time, because its next time to do that never comes (0x1410359f0, 0x14102c920 and
/// 0x141030280).
pub(crate) fn stops(profile: &Settings) -> bool {
    let used = [
        (
            profile.flag("ToggleLeftRight"),
            ["MinLRTimeChange", "MaxLRTimeChange"],
        ),
        (
            profile.flag("ToggleForwardBack"),
            ["MinFBTimeChange", "MaxFBTimeChange"],
        ),
        (
            profile.signed("JumpFrequency") > 0.0,
            ["MinJumpTime", "MaxJumpTime"],
        ),
        (
            profile.signed("CrouchOnGroundFrequency") > 0.0,
            ["MinCrouchTime", "MaxCrouchTime"],
        ),
        (
            profile.flag("AlterateJumpCrouchInput"),
            ["ToggleUpDownMinTime", "ToggleUpDownMaxTime"],
        ),
    ];
    used.into_iter()
        .any(|(is_used, keys)| is_used && is_mixed(profile, keys))
}

/// Says what is lost of how a bot flies up and down, if it flies.
pub(crate) fn vertical_caveat(profile: &Settings, body: &Settings) -> Option<&'static str> {
    let is_used = |key| profile.signed(key) > 0.0;
    let in_turns = profile.flag("AlterateJumpCrouchInput");
    match (is_used("JumpFrequency"), is_used("CrouchInAirFrequency")) {
        _ if in_turns || !body.flag("IsFlyer") => None,
        (true, true) => Some("it flies up and down in turn instead of by chance"),
        (true, false) if body.signed("Gravity") > 0.0 => {
            Some("it flies up and falls in turn instead of by chance")
        }
        (true, false) if !body.flag("FlightObeysPitch") => {
            Some("it flies up and rests in turn instead of by chance")
        }
        (false, false) => None,
        _ => Some("a bot that only flies down, or only up along its view, stays at its height"),
    }
}

/// Returns the side to which a bot moves for a whole run, if its only movement pattern always
/// starts with the same one and keeps it for that long.
pub(crate) fn only_side(
    profiles: &Profiles,
    patterns: &[Sourced<Pattern>],
    named_by: &[String],
    run: f64,
) -> Option<Heading> {
    let [pattern] = patterns else {
        return None;
    };
    let pattern = &pattern.value;
    let turns = pattern.forward.is_some() || pattern.distance.is_some();
    let swing = pattern.sideways.filter(|_| !turns)?;
    let profile = profiles.find(&DODGE, &pattern.name, named_by).value;
    let (side, time) = match profile.text("InitialRightMovementState") {
        "Random" => return None,
        "Left" => (Heading::Left, swing.there),
        _ => (Heading::Right, swing.back),
    };
    (time.min >= run).then_some(side)
}
