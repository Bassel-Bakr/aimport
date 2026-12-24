//! Writes how a bot moves: a `.lmp` file for each movement profile, and the
//! records of the bot that all its profiles share. It also reads them.

use std::error::Error;
use std::ptr;

use crate::file::format::Value;
pub(crate) use crate::file::parts::NamedValue;
use crate::file::parts::Parts;
pub(crate) use crate::file::parts::number;
use crate::file::parts::scenario_text;
use crate::file::parts::text;
use crate::file::presets::MOVEMENT_RECORDS;
use crate::file::schema::MOVEMENT;
pub(crate) use crate::jump::write::Rhythm;
use crate::jump::write::Way;
use crate::write::bots::Shots;
use contracts::Effort;
use contracts::model::Sourced;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Change;
use contracts::model::profiles::First;
use contracts::model::profiles::Flight;
use contracts::model::profiles::Half;
use contracts::model::profiles::Jumps;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Pattern;
use contracts::model::profiles::Range;
use contracts::model::profiles::Start;
use contracts::model::profiles::Swing;
use contracts::model::profiles::weighted_mean;
use contracts::report::Report;
use physics::heights::pushed::Lift;
use physics::walls::Room;

pub(crate) use crate::distance::write::NewDistance;
pub(crate) use crate::flight::write::losses as boost_losses;
pub(crate) use crate::movement::fading::apply as apply_fading_points;
pub(crate) use crate::movement::timers::losses as freeze_losses;
pub(crate) use crate::movement::waiting::early_moves;
pub(crate) use crate::play::play;
pub(crate) use crate::read::movement::read;
pub(crate) use crate::wall::write::ENDS;
pub(crate) use crate::wall::write::HEIGHTS;
pub(crate) use crate::wall::write::NewTurns;
pub(crate) use crate::wall::write::SHARE;
pub(crate) use crate::wall::write::SIDES;
pub(crate) use crate::wall::write::Turns;

/// Acceleration of a fall with the gravity 1.
pub(crate) const GRAVITY: f64 = 980.0;

/// How many cm/s² a flying body loses for each part of friction in the air while it presses no key.
const AIR_BRAKING: f64 = 1000.0;

/// Shortest time in seconds between two decisions to jump that a known file has.
pub(crate) const SHORTEST_JUMP: f64 = 0.05;

/// Reason for a bot whose movement profiles differ in what they share.
const ALIKE: &str = "flight, endless jumps, distance and turns at walls are the same for all its \
                     movement profiles";

/// Reason for a bot that flies up and down (docs/porting-followup.md, C-076).
const BEFORE_FLOORS: &str = "it turns around before a floor or a ceiling instead of waiting there";

/// Reason for a bot with little friction that pauses between up and down.
const DRIFTS: &str = "it goes on with its speed in its pauses between up and down, so they are a part of the times before them";

/// Reason for a bot whose speed depends on the direction.
const ONE_SPEED: &str =
    "an Aimbeast bot is equally fast in every direction, so some directions get another speed";

/// Reason for a bot that only starts its first life in the same direction each time.
const FIRST_LIFE: &str =
    "the direction in which its first life begins is random instead of always the same";

/// What happens to a bot that turns around at its start.
const AT_ONCE: &str = "it begins in the direction that it took after a short way in the other one, where it \
                       turned around because it was still slow";

/// Seconds that a run usually lasts.
const USUAL_RUN: f64 = 60.0;

/// Weight of left and right if the first direction ahead or back is known. The game divides the weights
/// of ahead and back by the sum of all four, and those of left and right only by their own.
const LIGHT: f64 = 1e-3;

/// Records of a movement profile for the stops between left and right, and between ahead and back:
/// their chance, and the ends of their time. The bot of the installed game takes them from its
/// movement profile, but no known file has them (docs/porting-followup.md, C-028).
pub(crate) const PAUSES: [[&str; 3]; 2] = [
    [
        "LR Swap Pause Chance",
        "LR Swap Pause Time",
        "LR Swap Pause Time Max",
    ],
    [
        "FB Swap Pause Chance",
        "FB Swap Pause Time",
        "FB Swap Pause Time Max",
    ],
];

/// Returns the records of a bot for the movement profile with a number: its name, its weight,
/// whether it has its own time until the next one, and the ends of that.
macro_rules! slot {
    ($number:literal) => {
        [
            concat!("MovementProfile", $number),
            concat!("MovementProfileWeight", $number),
            concat!("MovementProfile", $number, "OverrideSwapTime"),
            concat!("MovementProfile", $number, "SwapTimeMin"),
            concat!("MovementProfile", $number, "SwapTimeMax"),
        ]
    };
}

/// Records of a bot for each movement profile.
pub(crate) const PROFILES: [[&str; 5]; 10] = [
    slot!("01"),
    slot!("02"),
    slot!("03"),
    slot!("04"),
    slot!("05"),
    slot!("06"),
    slot!("07"),
    slot!("08"),
    slot!("09"),
    slot!("10"),
];

/// How long a bot lives.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Life {
    /// Its usual length in seconds.
    pub time: f64,
    /// Whether it can end within a run.
    pub can_end: bool,
}

/// What the player and the room have to do with the movement of a bot.
#[derive(Debug)]
pub(crate) struct Influences {
    /// How the bot turns around at walls.
    pub turns: Turns,
    /// The distance from the player that the bot keeps, if it does.
    pub distance: Option<NewDistance>,
    /// The shots that hit the bot, if it survives one.
    pub shots: Option<Shots>,
    /// Whether a single hit can leave the bot alive.
    pub can_hurt: bool,
    /// Whether hits slow the bot down for a time.
    pub is_slowed: bool,
    /// How long the bot lives.
    pub life: Life,
    /// Points that the player loses when the bot dies by itself.
    pub penalty: f64,
    /// Free height between the floor and the ceiling where the bot appears, if there are both.
    pub height: Option<f64>,
}

/// Writes the movement profiles of a bot, and returns the records of the bot for
/// its movement and its speed. One without profiles stays where it is, or only pushes itself up.
pub(crate) fn write(
    bot: &Bot,
    Influences {
        turns,
        distance,
        shots,
        can_hurt,
        is_slowed,
        life,
        penalty,
        height,
    }: Influences,
    parts: &mut Parts,
    report: &mut Report,
    reasons: &mut Vec<&'static str>,
) -> Result<Vec<NamedValue>, Box<dyn Error>> {
    let patterns = most_common(bot, report);
    let main = longest_used(bot, patterns.iter().copied());
    let movement = &bot.character.movement;
    let mut events = Vec::from_iter(crate::flight::write::event(bot));
    events.extend(crate::movement::timers::event(bot));
    events.extend(crate::movement::lives::event(&bot.character, penalty));
    let Some(main) = main.map(|pattern| &pattern.value) else {
        let mut records = crate::reaction::events::records(events, reasons);
        records.push(("MovementSpeed", number(movement.speed)));
        return Ok(records);
    };
    let speed = only_speed(&patterns, bot, life, reasons) * turns.speed();
    let mut records = shared_records(main, movement, height, reasons);
    if patterns.iter().any(|it| it.value.jumps.is_some()) {
        let jumps = crate::jump::write::bot_records(
            main.jumps,
            bot,
            turns.strength(),
            &mut events,
            reasons,
        );
        records.extend(jumps);
    }
    reasons.extend(crate::crouch::write::loss(bot));
    events.extend(crate::crouch::write::events(bot));
    let flights = crate::movement::waiting::flights(bot, can_hurt, events.len());
    let is_early = flights.is_empty();
    events.extend(crate::movement::waiting::events(bot, can_hurt, is_slowed));
    events.extend(flights);
    reasons.extend(early_moves(bot).filter(|_| is_early));
    events.extend(crate::reaction::write::events(
        &patterns, bot, shots, reasons,
    ));
    records.extend(crate::reaction::events::records(events, reasons));
    let keeping = distance.map(|distance| distance.settle(reasons));
    if let Some(keeping) = &keeping {
        records.extend(crate::distance::write::records(keeping));
    }
    let share = |pattern: &Pattern| {
        let jumps = pattern.jumps.filter(|_| Way::new(movement) != Way::Tries);
        let turns = pattern.walls.is_some();
        (pattern.upward, pattern.distance, jumps, turns)
    };
    if patterns
        .iter()
        .any(|other| share(&other.value) != share(main))
    {
        reasons.push(ALIKE);
    }
    let is_flying = movement.flight.is_some() && main.upward.is_some();
    let looks = turns.looks() || keeping.is_some() || (is_flying && bot.keeps_view);
    let is_risky = |first| speed > 0.0 && looks && crate::movement::restarts::is_known(first);
    let is_fresh = crate::movement::waiting::is_needed(bot)
        && can_hurt
        && patterns.len() == 1
        && is_risky(start(main, life.can_end));
    if is_fresh {
        let still = pattern_records(&Pattern::default(), None, First::default());
        let name = crate::movement::restarts::name(&main.name);
        let name = parts.add(&MOVEMENT, &name, &MOVEMENT_RECORDS, still)?;
        records.extend(crate::movement::restarts::records(&name));
    }
    let slots = PROFILES.into_iter().skip(usize::from(is_fresh));
    for (index, (pattern, slot)) in patterns.iter().zip(slots).enumerate() {
        let [profile, weight, has_time, min, max] = slot;
        let mut reasons = turns.losses(index, &pattern.value);
        let sideways = turns.sideways(index, &pattern.value);
        let first = turns.first(index, start(&pattern.value, life.can_end));
        if speed > 0.0 {
            reasons.extend(start_losses(&pattern.value, first));
        }
        reasons
            .extend((is_risky(first) && !is_fresh).then_some(crate::movement::restarts::OTHER_WAY));
        let mut changes = pattern_records(&pattern.value, sideways, first);
        if let Some(keeping) = keeping.filter(|_| ptr::eq(&pattern.value, main)) {
            changes.extend(crate::distance::write::pauses(&keeping));
        }
        changes.extend(crate::jump::write::pattern_records(&pattern.value, bot));
        reasons.extend(crate::jump::write::loss(&pattern.value, bot));
        changes.extend(crate::crouch::write::records(
            &pattern.value,
            bot,
            &mut reasons,
        ));
        let name = parts.add(&MOVEMENT, &pattern.value.name, &MOVEMENT_RECORDS, changes)?;
        let target = format!("{name}.{}", MOVEMENT.extension);
        reasons.extend(crate::reaction::write::loss(&pattern.value, shots));
        report.add_value(pattern, Some(target), &reasons);
        records.push((profile, scenario_text(&name)));
        records.push((weight, number(pattern.value.weight)));
        let endless = is_fresh.then(crate::movement::restarts::endless);
        if let Some(time) = endless.or(pattern.value.time) {
            records.extend([
                (has_time, Value::Bool(true)),
                (min, number(time.min)),
                (max, number(time.max)),
            ]);
        }
    }
    let several = patterns.len() > 1;
    if patterns.iter().any(|other| other.value.turns != main.turns) {
        reasons.push("it turns around at every change of its movement profile or at none");
    } else if several && main.turns && speed > 0.0 && main.has_direction() {
        reasons.push(
            "it turns around at every change of its movement profile, not back to its first \
             direction",
        );
    }
    let turns_itself = main.slope.is_some() && main.walls.is_some();
    reasons.extend((is_flying && !turns_itself).then_some(BEFORE_FLOORS));
    records.extend(turns.records(keeping.is_some() || is_flying));
    reasons.extend(turns.losses_of_speed());
    let in_order = several && bot.patterns_in_order;
    records.extend([
        ("MovementSpeed", number(speed)),
        (
            "ForwardAngleMultiplier",
            number(movement.directions.ahead_part),
        ),
        ("BackAngleMultiplier", number(movement.directions.back_part)),
        ("EnableBotMovement?", Value::Bool(true)),
        (
            "MovementProfilesCount",
            number((patterns.len() + usize::from(is_fresh)) as f64),
        ),
        ("SwapMovementProfiles?", Value::Bool(several || is_fresh)),
        ("CycleMovementProfiles?", Value::Bool(in_order || is_fresh)),
        (
            "RandomizeProfileOnSpawn?",
            Value::Bool(several && !in_order),
        ),
        (
            "FinishDodgeBeforeSwap?",
            Value::Bool(!main.turns && !is_fresh),
        ),
        ("SwapProfileTimeMin", number(bot.pattern_time.min)),
        ("SwapProfileTimeMax", number(bot.pattern_time.max)),
    ]);
    Ok(records)
}

/// Returns the distance from the player that a bot gets, if it keeps one. It starts in some distance
/// from a player who does not move, if that is known.
pub(crate) fn new_distance(
    bot: &Bot,
    start: Option<Range>,
    life: Life,
    effort: Effort,
) -> Option<NewDistance> {
    let patterns = most_common(bot, &mut Report::default());
    let main = longest_used(bot, patterns.iter().copied())?;
    let speed = only_speed(&patterns, bot, life, &mut Vec::new());
    let movement = &bot.character.movement;
    NewDistance::new(&main.value, movement, speed, start, effort)
}

/// Returns how a bot in its room turns around at walls that keeps this distance, if it keeps one.
pub(crate) fn new_turns(
    name: &str,
    bot: &Bot,
    room: Option<&Room>,
    distance: Option<NewDistance>,
    effort: Effort,
) -> NewTurns {
    let patterns = most_common(bot, &mut Report::default());
    let main = longest_used(bot, patterns.iter().copied());
    let mut places = patterns.iter();
    let main = places.position(|pattern| main.is_some_and(|main| ptr::eq(*pattern, main)));
    let patterns: Vec<_> = patterns.iter().map(|pattern| &pattern.value).collect();
    let mut turns = NewTurns::new(name, bot, &patterns, main.unwrap_or(0), room, effort);
    turns.keep(distance);
    turns
}

/// Returns what lifts a new bot again and again in the air and when it does, if its most common
/// movement profile uses that.
pub(crate) fn used_lift(bot: &Bot) -> Option<(Lift, Jumps)> {
    let main = longest_used(bot, &bot.patterns)?;
    let jumps = main.value.jumps?;
    match Way::new(&bot.character.movement) {
        Way::Jetpack(jetpack) if jetpack.acceleration > 0.0 => {
            Some((Lift::Jetpack(jetpack), jumps))
        }
        Way::Key(speed) if speed > 0.0 => {
            let jetpack = bot.character.movement.jetpack;
            Some((Lift::Jumps { speed, jetpack }, jumps))
        }
        _ => None,
    }
}

/// Returns how much of its time a bot is in the air, with all its movement profiles.
pub(crate) fn time_in_air(bot: &Bot) -> f64 {
    let movement = &bot.character.movement;
    if movement.floats() {
        return 1.0;
    }
    let shares = bot.patterns.iter().map(|pattern| {
        let share = crate::jump::write::time_in_air(&pattern.value, bot);
        (share, bot.share(&pattern.value))
    });
    let jumps = weighted_mean(&shares.collect::<Vec<_>>()).unwrap_or_default();
    jumps.max(crate::flight::write::time_in_air(bot))
}

/// Returns the movement profile that a bot uses for most of its time, or the first such one.
fn longest_used<'a>(
    bot: &Bot,
    patterns: impl IntoIterator<Item = &'a Sourced<Pattern>>,
) -> Option<&'a Sourced<Pattern>> {
    let longer = |one: &'a Sourced<Pattern>, other: &'a Sourced<Pattern>| {
        let is_longer = bot.share(&other.value) > bot.share(&one.value);
        if is_longer { other } else { one }
    };
    patterns.into_iter().reduce(longer)
}

/// Returns the movement profiles that a bot uses for most of its time in their order, as many
/// as a bot can have.
fn most_common<'a>(bot: &'a Bot, report: &mut Report) -> Vec<&'a Sourced<Pattern>> {
    let share = |pattern: &Sourced<Pattern>| bot.share(&pattern.value);
    let mut patterns: Vec<_> = bot.patterns.iter().enumerate().collect();
    patterns.sort_by(|(_, one), (_, other)| share(other).total_cmp(&share(one)));
    let left_out = patterns.split_off(patterns.len().min(PROFILES.len()));
    for (_, pattern) in left_out {
        let reason = "an Aimbeast bot has at most 10 movement profiles";
        report.add_value(pattern, None, &[reason]);
    }
    patterns.sort_by_key(|(index, _)| *index);
    patterns.into_iter().map(|(_, pattern)| pattern).collect()
}

/// Returns the only speed that a bot has in the game unless it crouches: the mean of those in the
/// directions that it takes, by how long it does in its life (docs/porting-followup.md, C-085).
fn only_speed(
    patterns: &[&Sourced<Pattern>],
    bot: &Bot,
    life: Life,
    reasons: &mut Vec<&'static str>,
) -> f64 {
    let movement = &bot.character.movement;
    let speeds = patterns.iter().map(|pattern| &pattern.value);
    let speeds: Vec<_> = speeds
        .flat_map(|pattern| {
            let part = crate::crouch::write::lasting_speed(pattern, bot);
            let speeds = speeds_in_use(pattern, bot.share(pattern), life, movement);
            speeds.map(move |(speed, share)| (speed, part, share))
        })
        .collect();
    if speeds.iter().any(|(speed, ..)| *speed != speeds[0].0) {
        reasons.push(ONE_SPEED);
    }
    let speeds = speeds.iter();
    let speeds = speeds.map(|(speed, part, share)| (speed * part, *share));
    weighted_mean(&speeds.collect::<Vec<_>>()).unwrap_or(movement.speed)
}

/// Returns the speed in each direction that a bot takes with a movement profile, with how long
/// it does, if the profile has this share of its time.
fn speeds_in_use(
    pattern: &Pattern,
    pattern_share: f64,
    life: Life,
    movement: &Movement,
) -> impl Iterator<Item = (f64, f64)> + use<> {
    let is_diagonal = pattern.sideways.is_some();
    let first = start(pattern, life.can_end).forward;
    let [level, ahead, back] = first.map_or_else(
        || pattern.shares(),
        |first| pattern.shares_in_life(first.half, life.time),
    );
    let speed = movement.speed;
    [
        (
            speed * movement.directions.sideways,
            level.filter(|_| is_diagonal),
        ),
        (speed, ahead),
        (speed * back_factor(movement, is_diagonal), back),
    ]
    .into_iter()
    .filter_map(move |(speed, share)| Some((speed, pattern_share * share?)))
}

/// Returns the factor of the speed of a bot that moves back, and may move sideways at
/// the same time.
pub(crate) fn back_factor(movement: &Movement, is_diagonal: bool) -> f64 {
    if is_diagonal {
        movement.directions.back_sideways
    } else {
        movement.directions.back
    }
}

/// Tells whether a flying bot can turn around with the acceleration of its next direction.
fn turns(flight: Flight) -> bool {
    flight.up_acceleration > 0.0 && flight.down_acceleration > 0.0
}

/// Tells whether a flying bot goes on with most of its speed in its pauses between up and down, because only friction
/// in the air slows it down.
fn drifts(swing: &Swing, movement: &Movement, flight: Flight) -> bool {
    let lost = AIR_BRAKING * movement.air_friction * swing.pause.mean();
    let speed = f64::midpoint(flight.up_speed, flight.down_speed);
    swing.pause.max > 0.0 && turns(flight) && lost < speed / 2.0
}

/// Returns a movement up and down whose pauses are a part of the times before them.
fn joined(swing: &Swing) -> Swing {
    let with_pause = |time: Range| Range {
        min: time.min + swing.pause.min,
        max: time.max + swing.pause.max,
    };
    Swing {
        there: with_pause(swing.there),
        back: with_pause(swing.back),
        pause: Range::default(),
    }
}

/// Returns the records of a bot for its flight, which count for all its movement profiles. It takes up
/// and down in turns (docs/porting-followup.md, C-075). Before it turns around, a flying bot of the
/// game first slows down. One that makes no pause does so with the acceleration of its next
/// direction, as in the source. It turns around in time before the floor and the ceiling of its room.
fn shared_records(
    pattern: &Pattern,
    movement: &Movement,
    height: Option<f64>,
    reasons: &mut Vec<&'static str>,
) -> Vec<NamedValue> {
    let (Some(flight), Some(swing)) = (movement.flight, pattern.upward) else {
        return Vec::new();
    };
    let drifts = drifts(&swing, movement, flight);
    reasons.extend(drifts.then_some(DRIFTS));
    let swing = if drifts { joined(&swing) } else { swing };
    let stops = swing.pause.max > 0.0;
    let slows = if stops {
        let friction = AIR_BRAKING * movement.air_friction;
        let usual = movement.braking_deceleration;
        [if turns(flight) { friction } else { usual }; 2]
    } else {
        [flight.down_acceleration, flight.up_acceleration]
    };
    let ways = [
        crate::movement::floors::Way {
            speed: flight.up_speed,
            acceleration: flight.up_acceleration,
            deceleration: slows[0],
        },
        crate::movement::floors::Way {
            speed: flight.down_speed,
            acceleration: flight.down_acceleration,
            deceleration: slows[1],
        },
    ];
    let own = crate::movement::floors::fit(ways, height);
    reasons.extend((own != ways).then_some(crate::movement::floors::SLOWER));
    let [up, down] = weights(pattern.upward, pattern.first.upward);
    let mut records = vec![
        ("Fly System", text("V2 (LMP)")),
        ("FlyAvoidRepeatingDodgeDirections", Value::Bool(true)),
        ("FlyUpWeight", number(up)),
        ("FlyDownWeight", number(down)),
        ("FlyUpMinTime", number(swing.there.min)),
        ("FlyUpMaxTime", number(swing.there.max)),
        ("FlyDownMinTime", number(swing.back.min)),
        ("FlyDownMaxTime", number(swing.back.max)),
        ("FlyUpSpeed", number(own[0].speed)),
        ("FlyDownSpeed", number(own[1].speed)),
        ("FlyUpAcceleration", number(flight.up_acceleration)),
        ("FlyDownAcceleration", number(flight.down_acceleration)),
        ("FlyUpDeceleration", number(slows[0])),
        ("FlyDownDeceleration", number(slows[1])),
        ("FlySpeedScaledAccelerationDeceleration", Value::Bool(true)),
    ];
    records.extend(crate::movement::floors::records(own, height));
    if stops {
        records.extend([
            ("FlyPauseSwap", Value::Bool(true)),
            ("FlyPauseTimeMin", number(swing.pause.min)),
            ("FlyPauseTimeMax", number(swing.pause.max)),
        ]);
    }
    records
}

/// Returns how fast a bot moves ahead or back. If it moves sideways at the same
/// time, the factor is how far it moves ahead for each part of that.
pub(crate) fn speed_ahead(speed: f64, factor: Option<f64>) -> f64 {
    factor.map_or(speed, |factor| speed * factor / factor.hypot(1.0))
}

/// Tells whether a bot moves ahead and back without a pause when it left its
/// distance: by its own pattern, or because it never reaches a single distance.
fn is_forced(pattern: &Pattern) -> bool {
    let is_single = |distance: Range| distance.min == distance.max;
    pattern.forward.is_some() || pattern.distance.is_some_and(is_single)
}

/// Returns the first directions that a bot gets. It takes them in each life, so one that can die only
/// gets those that it does so in the source, and those in which it stays.
fn start(pattern: &Pattern, can_die: bool) -> First {
    let is_kept = |start: &Start| start.returns || !can_die;
    let turns_by_hits = |other: Change| {
        let change = pattern.reaction.map(|reaction| reaction.change);
        change.is_some_and(|change| change != other)
    };
    let stays_ahead = !pattern.turns && !turns_by_hits(Change::Sideways);
    let stays_aside = !pattern.turns && !turns_by_hits(Change::Forward) && pattern.walls.is_none();
    First {
        sideways: pattern
            .first
            .sideways
            .filter(|start| is_kept(start) || stays_aside && lasts(pattern.sideways, start.half)),
        forward: pattern
            .first
            .forward
            .filter(|start| is_kept(start) || stays_ahead && lasts(pattern.forward, start.half)),
        upward: pattern.first.upward.filter(is_kept),
    }
}

/// Tells whether a bot does not end one of the directions of a movement by its own times in a usual run.
fn lasts(swing: Option<Swing>, half: Half) -> bool {
    let time = swing.map(|swing| match half {
        Half::There => swing.there.min,
        Half::Back => swing.back.min,
    });
    time.is_some_and(|time| time >= USUAL_RUN)
}

/// Returns what is different about the first directions of a bot, if it gets some.
fn start_losses(pattern: &Pattern, first: First) -> Vec<&'static str> {
    let old = pattern.first;
    let is_lost = [
        (old.sideways, first.sideways),
        (old.forward, first.forward),
        (old.upward, first.upward),
    ]
    .iter()
    .any(|(old, new)| old.is_some() && new.is_none());
    let is_turned = first.sideways.is_some() && first.sideways != old.sideways;
    let found = [(is_lost, FIRST_LIFE), (is_turned, AT_ONCE)];
    let found = found.into_iter();
    found
        .filter_map(|(is_so, reason)| is_so.then_some(reason))
        .collect()
}

/// Returns the weights of the two directions of a movement, if there is one. They only count for the
/// first direction, because the bot then takes both in turns (docs/porting-followup.md, C-040).
fn weights(movement: Option<Swing>, first: Option<Start>) -> [f64; 2] {
    match first.map(|start| start.half) {
        _ if movement.is_none() => [0.0, 0.0],
        Some(Half::There) => [1.0, 0.0],
        Some(Half::Back) => [0.0, 1.0],
        None => [1.0, 1.0],
    }
}

/// Returns the records of a movement profile for its directions, with some times to the sides.
fn pattern_records(pattern: &Pattern, sideways: Option<Swing>, first: First) -> Vec<NamedValue> {
    let [left, right] = weights(pattern.sideways, first.sideways);
    let [ahead, back] = weights(pattern.forward, first.forward);
    let scale = if first.forward.is_some() { LIGHT } else { 1.0 };
    let sideways = sideways.unwrap_or_default();
    let forward = pattern.forward.unwrap_or_default();
    let mut records = vec![
        ("LeftWeight", number(scale * left)),
        ("RightWeight", number(scale * right)),
        ("ForwardWeight", number(ahead)),
        ("BackWeight", number(back)),
        ("LeftMinTime", number(sideways.there.min)),
        ("LeftMaxTime", number(sideways.there.max)),
        ("RightMinTime", number(sideways.back.min)),
        ("RightMaxTime", number(sideways.back.max)),
        ("ForwardMinTime", number(forward.there.min)),
        ("ForwardMaxTime", number(forward.there.max)),
        ("BackMinTime", number(forward.back.min)),
        ("BackMaxTime", number(forward.back.max)),
        ("ForcedLR?", Value::Bool(pattern.sideways.is_some())),
        ("ForcedFB?", Value::Bool(is_forced(pattern))),
    ];
    for (swing, [chance, min, max]) in [sideways, forward].into_iter().zip(PAUSES) {
        if swing.pause.max > 0.0 {
            records.extend([
                (chance, number(1.0)),
                (min, number(swing.pause.min)),
                (max, number(swing.pause.max)),
            ]);
        }
    }
    records
}
