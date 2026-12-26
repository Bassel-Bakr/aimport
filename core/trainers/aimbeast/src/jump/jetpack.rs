//! Reads and writes the jetpack of a bot, which may only stand for its jump key.

use crate::common::events::read::{Event, take};
use crate::common::lifts::{Rhythm, SHORTEST_JUMP};
use crate::file::files::{Losses, Profile};
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number, text};
use crate::jump::read::ON_SPAWN;
use crate::jump::tries::Tries;
use contracts::scenario::profiles::{AirJumps, Held, Jetpack, Jumps, Movement, Range};

/// Reason for a jetpack that is not on and off by a single chance or in turns.
const RHYTHM: &str =
    "its jetpack is on and off for as long as in Aimbeast on average, but at other times";

/// Records of a jetpack that the neutral scenario has no place for.
const LOSSES: Losses = &[
    (
        "its jetpack always has the mean of the random forces in Aimbeast",
        &["JetpackRandomizeForce"],
    ),
    (
        "its jetpack does not start by itself close to the ground",
        &[
            "JetpackMinFloorClearance",
            "JetpackForceActivateWhenGrounded",
        ],
    ),
    (
        "its jetpack does not stop by itself close to the ceiling",
        &["JetpackMinCeilingClearance"],
    ),
    (
        "its jetpack does not stop a fall faster than its force does",
        &["JetpackFallingBrakingSpeedSpin"],
    ),
    (
        "it does not jump before its jetpack starts",
        &["JetpackJumpBeforeActivation"],
    ),
];

/// Number of jumps in the air of a bot that never runs out of them, as files have it.
const ALWAYS: u32 = 1000;

/// Highest speed that stands for none.
const NO_LIMIT: f64 = 1_000_000.0;

/// Records that are 0 if a jetpack only stands for the jump key.
const NOTHING: [&str; 6] = [
    "JetpackForceMin",
    "JetpackForceMax",
    "JetpackActivationDelayAfterJumpMin",
    "JetpackActivationDelayAfterJumpMax",
    "JetpackMinCeilingClearance",
    "JetpackFallingBrakingSpeedSpin",
];

/// Records of a jetpack for the jump key that the neutral scenario has no place for.
const KEY_LOSSES: Losses = &[(
    "it does not jump by itself close to the ground",
    &["JetpackMinFloorClearance"],
)];

/// Reads the jetpack of a bot, and returns when it uses it. The bot only jumps off the ground besides if one of its
/// movement profiles or the start of its jetpack does that.
pub(crate) fn read(
    bot: &Profile,
    tries: &[Option<Tries>],
    movement: &mut Movement,
    caveats: &mut Vec<&'static str>,
) -> Option<Jumps> {
    if !bot.text("Fly System").eq_ignore_ascii_case("JETPACK") {
        return None;
    }
    let jumps = tries.iter().any(Option::is_some) || bot.flag("JetpackJumpBeforeActivation");
    if !jumps {
        movement.jump_speed = Range::default();
    }
    let force = bot.switched_range(
        "JetpackRandomizeForce",
        "JetpackForceMin",
        "JetpackForceMax",
    );
    movement.jetpack = Some(Jetpack {
        acceleration: force.mean(),
        speed: bot.number("JetpackMaxSpeed"),
        air_control: if bot.flag("JetpackOverrideAirControl") {
            bot.number("JetpackAirControl")
        } else {
            movement.air_control
        },
        delay: 0.0,
    });
    caveats.extend(bot.losses(LOSSES));
    if bot.number("JetpackTimeToFullForce") > 0.0 {
        caveats.push("its jetpack has its full force at once");
    }
    uses(bot, caveats)
}

/// Returns when a bot uses its jetpack, at least on average.
fn uses(bot: &Profile, caveats: &mut Vec<&'static str>) -> Option<Jumps> {
    let rhythm = Rhythm::read(bot);
    rhythm.jumps().or_else(|| {
        let similar = decisions(rhythm)?;
        caveats.push(RHYTHM);
        Some(similar)
    })
}

/// Returns the decisions after which a jetpack is as long on and off on average as
/// one that waits for an interval until it starts by a chance, and burns for
/// another one until it stops by a chance.
fn decisions(
    Rhythm {
        interval,
        duration,
        starts,
        stops,
    }: Rhythm,
) -> Option<Jumps> {
    let [off, on] = [interval.mean() / starts, duration.mean() / stops];
    let chance = if on.is_infinite() {
        1.0
    } else {
        on / (on + off)
    };
    let shorter = if chance < 1.0 {
        (1.0 - chance) / stops
    } else {
        1.0
    };
    (chance > 0.0).then(|| Jumps {
        interval: duration.times(shorter),
        held: Held::ByChance(chance),
    })
}

/// Returns the records of a jetpack.
pub(crate) fn jetpack_records(jetpack: Jetpack, jumps: Jumps, air_control: f64) -> Vec<NamedValue> {
    let Rhythm {
        interval,
        duration,
        starts,
        stops,
    } = Rhythm::new(jumps);
    let mut records = vec![
        ("Fly System", text("JETPACK")),
        ("JetpackActivationIntervalMin", number(interval.min)),
        ("JetpackActivationIntervalMax", number(interval.max)),
        ("JetpackActivationChance", number(starts)),
        ("JetpackDeactivationChance", number(stops)),
        ("JetpackForceMin", number(jetpack.acceleration)),
        ("JetpackForceMax", number(jetpack.acceleration)),
        ("JetpackTimeToFullForce", number(0.0)),
        ("JetpackForceDurationMin", number(duration.min)),
        ("JetpackForceDurationMax", number(duration.max)),
        ("JetpackMaxSpeed", number(jetpack.speed)),
        ("JetpackRandomizeForce", Value::Bool(false)),
    ];
    if jetpack.air_control != air_control {
        records.extend([
            ("JetpackOverrideAirControl", Value::Bool(true)),
            ("JetpackAirControl", number(jetpack.air_control)),
        ]);
    }
    records
}

/// Returns the records of a jetpack without force that stands for the jump key. The bot
/// jumps each time it starts, and the key is held for as long as it is on.
pub(crate) fn key_records(speed: f64, jumps: Jumps, air_control: f64) -> Vec<NamedValue> {
    let [min, max] = [jumps.interval.min, jumps.interval.max].map(|it| it.max(SHORTEST_JUMP));
    let interval = Range::new(min, max);
    let jetpack = Jetpack {
        acceleration: 0.0,
        speed: NO_LIMIT,
        air_control,
        delay: 0.0,
    };
    let mut records = jetpack_records(jetpack, Jumps { interval, ..jumps }, air_control);
    records.extend([
        ("JumpVelocity", number(speed)),
        ("JetpackJumpBeforeActivation", Value::Bool(true)),
        ("JetpackAllowJumpInAir", Value::Bool(true)),
        ("JetpackActivationDelayAfterJumpMin", number(0.0)),
        ("JetpackActivationDelayAfterJumpMax", number(0.0)),
    ]);
    records
}

/// Returns the chance of a bot to hold its key when it appears.
fn first_chance(held: Held) -> f64 {
    match held {
        Held::ByChance(chance) => chance,
        Held::InTurns { .. } => 1.0,
    }
}

/// Reads a jetpack that only stands for the jump key of a bot, adds to its movement how it
/// jumps, and returns when it holds the key. The event for its first decision is taken out of
/// the list. Such a bot may also jump by itself close to the ground, which is lost.
pub(crate) fn read_key(
    bot: &Profile,
    tries: &[Option<Tries>],
    events: &mut Vec<Event>,
    movement: &mut Movement,
    caveats: &mut Vec<&'static str>,
) -> Option<Jumps> {
    let speed = movement.jump_speed.max;
    let is_used = speed > 0.0 && tries.iter().all(Option::is_none);
    if !(is_key(bot) && is_used) {
        return None;
    }
    let jumps = uses(bot, caveats)?;
    caveats.extend(bot.losses(KEY_LOSSES));
    let count = ALWAYS;
    movement.air_jumps = Some(AirJumps { count, speed });
    let chance = first_chance(jumps.held);
    take(events, |event| {
        let is_start = event.power_of(ON_SPAWN) == Some(speed) && event.chance == chance;
        is_start.then_some(())
    });
    Some(jumps)
}

/// Tells whether a bot has a jetpack that does nothing but let it jump whenever it starts.
fn is_key(bot: &Profile) -> bool {
    let others = [
        "JetpackForceActivateWhenGrounded",
        "JetpackOverrideAirControl",
    ];
    bot.text("Fly System").eq_ignore_ascii_case("JETPACK")
        && bot.flag("JetpackJumpBeforeActivation")
        && bot.flag("JetpackAllowJumpInAir")
        && !others.iter().any(|key| bot.flag(key))
        && NOTHING.iter().all(|key| bot.number(key) == 0.0)
        && bot.number("JetpackMaxSpeed") >= NO_LIMIT
}
