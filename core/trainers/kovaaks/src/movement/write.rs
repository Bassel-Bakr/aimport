//! Writes the movement of characters, and that of bots as dodge profiles (docs/kovaaks-sce-format.md,
//! sections 4.4 and 4.5).

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::common::engine::pull;
use crate::file::format::Section;
use crate::file::recordings::{Recording, Step};
use crate::file::sections::{Pair, Sections, profile_name, show};
use crate::file::templates::DODGE;
use crate::file::text::format_number;
use crate::movement::pieces::{Piece, cut, recorded, stay};
use contracts::report::Report;
use contracts::scenario::Sourced;

use contracts::scenario::profiles::{
    Bot, Change, Crouching, Drag, First, Flight, Half, Held, JumpKey, Jumps, Movement, Pattern,
    Possession, Range, Reaction, Start, Swing, WallTurn,
};

/// Reason for a bot whose times go on when its movement profile changes.
const ANEW: &str = "KovaaKs begins the time of a way anew when the movement profile changes, so the way at each change \
                    takes another time";

/// Settings of a pattern that follows the path of the spawn point, and turns to the next waypoint at
/// once.
const FOLLOWS: [(&str, &str); 2] = [
    ("WaypointLogic", "FollowAimAtWaypoint"),
    ("WaypointTurnRate", "100000.0"),
];

/// Reason for a bot that follows the movement of the player until a hit.
const NO_FOLLOWER: &str =
    "hits do not change its direction, because it does not follow the player's movement here";

/// Reason for a bot that keeps its distance instead of repeating recorded movement.
const RANDOM: &str = "it repeats short parts of recorded movement in a random order in the source, but a \
                      recording would ignore the distance that it keeps, so it moves at random with similar times";

/// Reason for a bot whose recorded movement is only repeated if somebody wants that.
const OPTIONAL: &str = "it repeats short parts of recorded movement in a random order in the source, and moves at \
                        random with similar times here. The option for recordings brings it closer";

/// Reason for a bot that ignores walls while it repeats recorded movement.
const THROUGH_WALLS: &str =
    "it does not turn around at walls while it repeats its recorded movement";

/// Reason for a bot that ignores hits while it repeats recorded movement.
const NO_REACTION: &str = "hits do not change its direction while it repeats its recorded movement";

/// Reason for a bot that goes to the other side for a short time first.
const NO_DETOUR: &str =
    "it begins in the direction that it takes after a short way to the other side";

/// Reason for a bot that goes on with other parts of recorded movement in the same way each time.
const SAME_REST: &str =
    "after the same first part of its recorded movement, it always goes on with the same ones";

/// Reason for a player who begins anywhere in a recording.
const SAME_START: &str =
    "the recorded movement of the player is random in the source, but here the same in each run";

/// Reason for a player whom walls turn around.
const NO_TURNS: &str = "walls do not turn the recorded movement of the player around";

/// Settings of a character that a recording moves for its whole life. Only the movement comes from it.
const POSSESSED: [(&str, &str); 5] = [
    ("PlaybackOptions.OverrideRotation", "false"),
    ("PlaybackOptions.OverrideAbilities", "false"),
    ("PlaybackOptions.OverrideWeapons", "false"),
    ("PlaybackOptions.OverrideMovement", "true"),
    ("PlaybackOptions.LoopUponCompletion", "true"),
];

/// Settings of a movement profile that plays a recording. Only the movement comes from it, and the profile
/// ends before it does.
const PLAYS: [(&str, &str); 5] = [
    ("PlaybackOptions.OverrideRotation", "false"),
    ("PlaybackOptions.OverrideAbilities", "false"),
    ("PlaybackOptions.OverrideWeapons", "false"),
    ("PlaybackOptions.OverrideMovement", "true"),
    ("PlaybackOptions.LoopUponCompletion", "false"),
];

/// The movement profiles of a new bot.
pub(crate) struct Dodges {
    /// Their names.
    pub(crate) names: Vec<String>,
    /// How often each is used compared to the others.
    pub(crate) weights: Vec<f64>,
    /// Whether they follow each other in their order.
    pub(crate) in_order: bool,
}

/// Returns the settings for how a held jump key counts, and from when on.
fn jump_key(key: JumpKey) -> [Pair; 2] {
    let [first, later] = key.blocked;
    let animation = later - first - KOVAAKS.movement_read.settling;
    [
        ("AllowBufferedJumps", key.remembers.to_string()),
        ("RespawnAnimationDuration", format_number(animation)),
    ]
}

/// Returns what brakes a character in all directions that something else only limits while it falls. It leaves the character its
/// speed on the ground and that of its jumps (docs/porting-followup.md, C-103).
fn fall_drag(movement: &Movement) -> Option<Drag> {
    let numbers = &KOVAAKS.movement_write;
    let fall = movement.fall_speed?.max(numbers.slowest_fall);
    let [least, most] = numbers.drag;
    Some(Drag {
        speed: fall.hypot(movement.speed).max(movement.jump_speed.max),
        rate: (movement.gravity / fall).clamp(least, most),
    })
}

/// Returns the settings for how a character moves, and how far it does ahead or back for
/// each part sideways.
pub(crate) fn character(movement: &Movement, forward_part: f64) -> Vec<Pair> {
    let braking = movement.braking_deceleration;
    let numbers = [
        ("MaxSpeed", movement.speed),
        ("StrafeSpeedMult", movement.directions.sideways),
        ("BackSpeedMult", movement.directions.back),
        (
            "ForwardSpeedBias",
            forward_part.max(KOVAAKS.movement_write.smallest_part),
        ),
        ("MaxCrouchSpeed", movement.crouch_speed),
        ("Acceleration", movement.acceleration),
        ("CrouchingAcceleration", movement.acceleration),
        ("Friction", movement.friction),
        ("BrakingFrictionFactor", movement.braking_friction),
        ("BrakingDeceleration", braking),
        ("AirControl", movement.air_control),
        ("AerialFriction", movement.air_friction),
        ("Gravity", movement.gravity / pull()),
        ("JumpVelocityMin", movement.jump_speed.min),
        ("JumpVelocityMax", movement.jump_speed.max),
        ("StepUpHeight", movement.step_height),
    ];
    let mut pairs = numbers
        .map(|(key, value)| (key, format_number(value)))
        .to_vec();
    pairs.push(("CanPogoJump", movement.keeps_jumping.to_string()));
    pairs.extend(movement.jump_key.into_iter().flat_map(jump_key));
    pairs.push(("BounceOffWalls", movement.bounces.to_string()));
    if let Some(air) = movement.air_jumps {
        pairs.push(("AirJumpCount", air.count.to_string()));
        pairs.push(("AirJumpVelocity", format_number(air.speed)));
    }
    if let Some(drag) = movement.drag.or_else(|| fall_drag(movement)) {
        pairs.push(("TerminalVelocity", format_number(drag.speed)));
        pairs.push(("DragCoefficient", format_number(drag.rate)));
    }
    pairs.extend(
        movement
            .flight
            .into_iter()
            .flat_map(|it| flight(it, movement)),
    );
    if let Some(jetpack) = movement.jetpack {
        pairs.extend([
            ("HasJetpack", true.to_string()),
            ("JetpackThrust", format_number(jetpack.acceleration)),
            ("JetpackMaxZVelocity", format_number(jetpack.speed)),
            (
                "JetpackAirControlWithThrust",
                format_number(jetpack.air_control),
            ),
            (
                "JetpackActivationDelay",
                format_number(KOVAAKS.file_text.shortest_delay),
            ),
            (
                "JetpackFullFuelTime",
                format_number(KOVAAKS.movement_write.endless),
            ),
            (
                "JetpackFuelIncPerSec",
                format_number(KOVAAKS.movement_write.endless),
            ),
            ("JetpackFuelRegensInAir", true.to_string()),
        ]);
    }
    pairs
}

/// Returns the settings for how a character flies. Without its own friction up and down, each way begins from rest,
/// and with it, gravity counts too (docs/porting-followup.md, C-100).
fn flight(flight: Flight, movement: &Movement) -> [Pair; 8] {
    let pull = if flight.restarts {
        0.0
    } else {
        movement.gravity
    };
    let stopping = flight.stopping.unwrap_or_else(|| {
        let speed = flight.up_speed.max(KOVAAKS.movement_write.slowest);
        Flight::friction_like(flight.up_acceleration, speed)
    });
    let number = format_number;
    [
        ("IsFlyer", true.to_string()),
        ("FlightVelocityUp", number(flight.up_speed)),
        ("FlightVelocityDown", number(flight.down_speed)),
        ("FlightAccelUp", number(flight.up_acceleration + pull)),
        ("FlightAccelDown", number(flight.down_acceleration - pull)),
        ("UseAerialVerticalFriction", (!flight.restarts).to_string()),
        ("AerialVerticalTurningFriction", number(flight.turning)),
        ("AerialVerticalBreakingFriction", number(stopping)),
    ]
}

/// Adds the recording that moves the player, and returns the settings of its character for that
/// (docs/porting-followup.md, C-094).
pub(crate) fn possess(
    possession: &Sourced<Possession>,
    recordings: &mut Vec<Recording>,
    report: &mut Report,
) -> Vec<Pair> {
    let Possession {
        name,
        recording,
        turns,
    } = &possession.value;
    let is_random = recording.places() > 1;
    let steps = if is_random {
        stay(recording)
    } else {
        recording.steps.clone()
    };
    let name = add_recording(recordings, name, recorded(&steps, 0.0));
    let reasons = [(is_random, SAME_START), (*turns, NO_TURNS)].into_iter();
    let reasons = reasons.filter_map(|(is_so, reason)| is_so.then_some(reason));
    let target = format!("PlaybackOnSpawn = {name}");
    report.add_value(possession, Some(target), &Vec::from_iter(reasons));
    let mut pairs = Vec::from(POSSESSED.map(|(key, value)| (key, value.to_owned())));
    pairs.push(("PlaybackOnSpawn", name));
    pairs
}

/// Writes the patterns of a bot, which follows the path of its spawn point if it has one. Those with recorded
/// movement also add recordings if there may be some.
pub(crate) fn write(
    bot: &Bot,
    follows: bool,
    sections: &mut Sections,
    recordings: Option<&mut Vec<Recording>>,
    report: &mut Report,
) -> Dodges {
    let pieces = cut(bot).filter(|_| !follows);
    let reason = if pieces.is_some() { OPTIONAL } else { RANDOM };
    match pieces.zip(recordings) {
        Some((pieces, recordings)) => write_pieces(bot, &pieces, sections, recordings, report),
        None => Dodges {
            names: write_all(&bot.patterns, follows, reason, sections, report),
            weights: bot.patterns.iter().map(|it| it.value.weight).collect(),
            in_order: bot.patterns_in_order,
        },
    }
}

/// Returns what is different about a bot whose times go on when its movement profile changes.
pub(crate) fn renewal_loss(bot: &Bot) -> Option<&'static str> {
    let goes_on = |pattern: &Pattern| pattern.has_direction() && !pattern.turns;
    let mut patterns = bot.patterns.iter().map(|it| &it.value);
    let is_lost = patterns.len() > 1 && patterns.any(|it| goes_on(it) && it.renewal.is_none());
    is_lost.then_some(ANEW)
}

/// Writes the pieces of recorded movement that start in each pattern of a bot. A pattern without any is a part of
/// those of the first one.
fn write_pieces(
    bot: &Bot,
    pieces: &[Vec<Piece>],
    sections: &mut Sections,
    recordings: &mut Vec<Recording>,
    report: &mut Report,
) -> Dodges {
    let mut dodges = Dodges {
        names: Vec::new(),
        weights: Vec::new(),
        in_order: false,
    };
    let mut target = None;
    for (index, pattern) in bot.patterns.iter().enumerate() {
        let mut reasons = losses(&pattern.value, bot.patterns.len() > 1);
        let own = pieces.get(index).into_iter().flatten().enumerate();
        let names = own.map(|(number, piece)| {
            let name = format!("{} {:03}", pattern.value.name, number + 1);
            let name = add_recording(recordings, &name, piece.recorded());
            let pairs = plays(&pattern.value, piece, &name, &mut reasons);
            dodges.weights.push(piece.weight);
            sections.add(&DODGE, &name, pairs)
        });
        let names: Vec<_> = names.collect();
        if let [first, .., last] = names.as_slice() {
            target = Some(format!("{} to {last}", show(&DODGE, first)));
        } else if let [only] = names.as_slice() {
            target = Some(show(&DODGE, only));
        }
        report.add_value(pattern, target.clone(), &reasons);
        dodges.names.extend(names);
    }
    dodges
}

/// Returns what a bot no longer does while it repeats recorded movement.
fn losses(pattern: &Pattern, several: bool) -> Vec<&'static str> {
    let flies = pattern.upward.is_some();
    let found = [
        (pattern.walls.is_some(), THROUGH_WALLS),
        (pattern.reaction.is_some(), NO_REACTION),
        (several || flies, SAME_REST),
    ];
    let found = found.into_iter();
    found
        .filter_map(|(is_so, reason)| is_so.then_some(reason))
        .collect()
}

/// Adds some steps to the recordings and returns their name, which no other one has. An equal one with the same name
/// is only added once.
fn add_recording(recordings: &mut Vec<Recording>, name: &str, steps: Vec<Step>) -> String {
    let first = profile_name(name);
    let mut new = Recording {
        name: first.clone(),
        steps,
    };
    let mut number = 1;
    while let Some(other) = recordings
        .iter()
        .find(|other| other.name.eq_ignore_ascii_case(&new.name))
    {
        if other.steps == new.steps {
            return other.name.clone();
        }
        number += 1;
        new.name = format!("{first} ({number})");
    }
    recordings.push(new);
    recordings[recordings.len() - 1].name.clone()
}

/// Returns the settings of a movement profile that plays a piece of a pattern.
fn plays(
    pattern: &Pattern,
    piece: &Piece,
    name: &str,
    reasons: &mut Vec<&'static str>,
) -> Vec<Pair> {
    let time = piece.time();
    let own = Pattern {
        time: Some(Range::new(time, time)),
        upward: pattern.upward,
        jumps: pattern.jumps,
        crouching: pattern.crouching,
        ..Pattern::default()
    };
    let mut pairs = dodge(&own, reasons);
    pairs.push(("PlaybackProfile", name.to_owned()));
    pairs.extend(PLAYS.map(|(key, value)| (key, value.to_owned())));
    pairs
}

/// Writes patterns without recordings, and returns their names. The reason is for those that have some in the source.
fn write_all(
    patterns: &[Sourced<Pattern>],
    follows: bool,
    reason: &'static str,
    sections: &mut Sections,
    report: &mut Report,
) -> Vec<String> {
    let names = patterns.iter().map(|pattern| {
        let is_random = pattern.value.recording.is_some();
        let mut reasons = Vec::from_iter(is_random.then_some(reason));
        let mut pairs = dodge(&pattern.value, &mut reasons);
        if follows {
            pairs.extend(FOLLOWS.map(|(key, value)| (key, value.to_owned())));
        }
        let name = sections.add(&DODGE, &pattern.value.name, pairs);
        report.add_value(pattern, Some(show(&DODGE, &name)), &reasons);
        name
    });
    names.collect()
}

/// Returns a pattern with this name that only follows the path of the spawn point.
pub(crate) fn follower(name: &str) -> Vec<Section<'static>> {
    let mut sections = Sections::default();
    let mut pairs = dodge(&Pattern::default(), &mut Vec::new());
    pairs.extend(FOLLOWS.map(|(key, value)| (key, value.to_owned())));
    sections.add(&DODGE, name, pairs);
    sections.into_sections()
}

/// Returns the settings of a pattern that differ from the template.
fn dodge(pattern: &Pattern, reasons: &mut Vec<&'static str>) -> Vec<Pair> {
    reasons.extend(pattern.detour.map(|_| NO_DETOUR));
    let mut pairs = vec![
        ("ToggleLeftRight", pattern.sideways.is_some().to_string()),
        ("ToggleForwardBack", pattern.forward.is_some().to_string()),
    ];
    if let Some(swing) = &pattern.sideways {
        let times = ["MinLRTimeChange", "MaxLRTimeChange"];
        let factors = ["LeftStrafeTimeMult", "RightStrafeTimeMult"];
        pairs.extend(changes(swing, None, times, factors, reasons));
        let pauses = ["StrafeSwapMinPause", "StrafeSwapMaxPause"];
        pairs.extend(range(pauses, swing.pause));
    }
    if let Some(swing) = &pattern.forward {
        let times = ["MinFBTimeChange", "MaxFBTimeChange"];
        let factors = ["ForwardTimeMult", "BackTimeMult"];
        let first = swing.first.or(first_time(swing, pattern.first.forward));
        pairs.extend(changes(swing, first, times, factors, reasons));
        if swing.pause.max > 0.0 {
            reasons.push("KovaaKs has no pause between the movement ahead and back");
        }
    }
    let jumps = pattern.jumps.map(|it| (it.interval, it.held));
    let keys = jumps.or(pattern.crouching.map(|it| (it.interval, it.held)));
    let is_by_chance = |key: &Jumps| matches!(key.held, Held::ByChance(_));
    let [up, down] = pattern.lifts.map(|key| key.filter(is_by_chance));
    let upward_turns = pattern.upward.filter(|_| up.or(down).is_none());
    if let Some(swing) = upward_turns.or(keys.and_then(turns)) {
        pairs.extend(upward(&swing, reasons));
    }
    if let Some(Crouching {
        interval,
        held: Held::ByChance(chance),
        ..
    }) = pattern.crouching
    {
        let keys = ["CrouchOnGroundFrequency", "CrouchInAirFrequency"];
        pairs.extend(keys.map(|key| (key, format_number(chance))));
        pairs.extend(range(["MinCrouchTime", "MaxCrouchTime"], interval));
    }
    if let Some(Jumps {
        interval,
        held: Held::ByChance(chance),
    }) = down.filter(|_| pattern.crouching.is_none())
    {
        pairs.push(("CrouchInAirFrequency", format_number(chance)));
        pairs.extend(range(["MinCrouchTime", "MaxCrouchTime"], interval));
    }
    if let Some(Jumps {
        interval,
        held: Held::ByChance(chance),
    }) = pattern.jumps.or(up)
    {
        pairs.push(("JumpFrequency", format_number(chance)));
        pairs.extend(range(["MinJumpTime", "MaxJumpTime"], interval));
    }
    if let Some(distance) = pattern.distance {
        pairs.extend(range(["MinTargetDistance", "MaxTargetDistance"], distance));
    }
    if let Some(time) = pattern.time {
        pairs.extend(range(
            ["MinProfileChangeTime", "MaxProfileChangeTime"],
            time,
        ));
    }
    pairs.extend(at_walls(pattern.walls));
    if let Some(reaction) = pattern.reaction {
        pairs.extend(at_hits(reaction, reasons));
    }
    let First {
        sideways, forward, ..
    } = pattern.first;
    let starts = [
        (
            sideways,
            ["Left", "Right"],
            "InitialRightMovementState",
            "InitialLeftRightStrafeResetBehavior",
        ),
        (
            forward,
            ["Forward", "Back"],
            "InitialForwardMovementState",
            "InitialForwardBackStrafeResetBehavior",
        ),
    ];
    for (start, [there, back], direction, reset) in starts {
        if let Some(start) = start {
            let name = match start.half {
                Half::There => there,
                Half::Back => back,
            };
            pairs.push((direction, name.to_owned()));
        }
        if pattern.turns || start.is_some_and(|start| start.returns) {
            pairs.push((reset, "EverySpawn".to_owned()));
        }
    }
    pairs
}

/// Returns the settings for what a bot does at a wall. One that turns around before the wall does it at
/// once when it touches the wall, because it is already late then.
fn at_walls(walls: Option<WallTurn>) -> Vec<Pair> {
    let speed = walls.and_then(|walls| walls.speed);
    let is_touch = walls.is_some() && speed.is_none();
    let late = walls.filter(|walls| walls.gap == 0.0);
    let delay = late.map(|walls| walls.delay).unwrap_or_default();
    let mut pairs = vec![
        (
            "BlockedMovementPercent",
            format_number(speed.unwrap_or(0.0)),
        ),
        ("CounterStrafeOnCollision", is_touch.to_string()),
    ];
    let times = ["BlockedMovementReactionMin", "BlockedMovementReactionMax"];
    pairs.extend(range(times, delay));
    pairs
}

/// Returns the settings for how a bot reacts to hits. A change of the profile is a kind of change
/// of the direction.
fn at_hits(reaction: Reaction, reasons: &mut Vec<&'static str>) -> Vec<Pair> {
    let switches: &[&str] = match reaction.change {
        Change::Sideways => &["DamageReactionChangesDirection"],
        Change::Forward => &["DamageReactionChangesFB"],
        Change::Pattern => &[
            "DamageReactionChangesDirection",
            "DamageReactionTriggersProfileChange",
        ],
        Change::Unfollow => {
            reasons.push(NO_FOLLOWER);
            return Vec::new();
        }
    };
    let mut pairs: Vec<_> = switches
        .iter()
        .map(|key| (*key, true.to_string()))
        .collect();
    let cooldown = reaction
        .cooldown
        .max(KOVAAKS.movement_write.shortest_cooldown);
    let numbers = [
        ("DamageReactionChanceToIgnore", 1.0 - reaction.chance),
        ("DamageReactionCooldown", cooldown),
        ("DamageReactionThreshold", reaction.damage),
        ("DamageReactionResetTimer", reaction.memory),
    ];
    pairs.extend(numbers.map(|(key, number)| (key, format_number(number))));
    let delays = ["DamageReactionMinimumDelay", "DamageReactionMaximumDelay"];
    pairs.extend(range(delays, reaction.delay));
    pairs
}

/// Returns the times of a bot that holds its keys for jumping and crouching in turns.
fn turns((interval, held): (Range, Held)) -> Option<Swing> {
    match held {
        Held::ByChance(_) => None,
        Held::InTurns { pause } => Some(Swing {
            there: interval,
            back: interval,
            pause,
            ..Swing::default()
        }),
    }
}

/// Returns the settings for flying up and down in turn, or for jumping and crouching.
fn upward(swing: &Swing, reasons: &mut Vec<&'static str>) -> Vec<Pair> {
    if swing.there != swing.back {
        reasons.push("it flies up as long as down, because KovaaKs has one time for both");
    }
    let time = Range::new(
        f64::midpoint(swing.there.min, swing.back.min),
        f64::midpoint(swing.there.max, swing.back.max),
    );
    let mut pairs = vec![("AlterateJumpCrouchInput", true.to_string())];
    pairs.extend(range(["ToggleUpDownMinTime", "ToggleUpDownMaxTime"], time));
    let pauses = ["UpDownSwapPauseMinTime", "UpDownSwapPauseMaxTime"];
    pairs.extend(range(pauses, swing.pause));
    pairs
}

/// Returns the settings for the ends of a range.
fn range([min, max]: [&'static str; 2], range: Range) -> [Pair; 2] {
    [
        (min, format_number(range.min)),
        (max, format_number(range.max)),
    ]
}

/// Returns how long the first way lasts, if its direction is known and it lasts at all.
fn first_time(swing: &Swing, first: Option<Start>) -> Option<Range> {
    let time = first.map(|first| match first.half {
        Half::There => swing.there,
        Half::Back => swing.back,
    });
    time.filter(|time| time.mean() > 0.0)
}

/// Returns the settings for the times in two directions: those of the first way or else of the longer one, and a factor for
/// each.
fn changes(
    swing: &Swing,
    first: Option<Range>,
    times: [&'static str; 2],
    factors: [&'static str; 2],
    reasons: &mut Vec<&'static str>,
) -> Vec<Pair> {
    let both = [swing.there, swing.back];
    let longest = both[usize::from(both[0].mean() < both[1].mean())];
    let base = first.unwrap_or(longest);
    let mut pairs = range(times, base).to_vec();
    for (key, time) in factors.into_iter().zip(both) {
        let factor = if base.mean() > 0.0 {
            time.mean() / base.mean()
        } else {
            1.0
        };
        let kept = base.times(factor);
        let step = (kept.min - time.min).abs().max((kept.max - time.max).abs());
        if step > KOVAAKS.movement_write.near * longest.max {
            reasons.push("KovaaKs has the same spread of times for both directions");
        }
        pairs.push((key, format_number(factor)));
    }
    pairs
}
