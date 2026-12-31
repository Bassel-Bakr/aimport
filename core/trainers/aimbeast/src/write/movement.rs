//! Writes how a bot moves: a `.lmp` file for each movement profile, and the
//! records of the bot that all its profiles share.

use std::error::Error;
use std::ptr;
use std::sync::Arc;

use crate::common::events;
use crate::common::events::write::{NewEvent, must_wait};
use crate::common::lifts::Way;
use crate::common::profiles::{PROFILES, longest_used};
use crate::crouch::write::lasting_speed;
use crate::distance::write::NewDistance;
use crate::file::format::Value;
use crate::file::parts::{NamedValue, Parts, number, scenario_text};
use crate::file::presets::MOVEMENT_RECORDS;
use crate::file::schema::{MOVEMENT, RECORDING};
use crate::flight::write::BEFORE_FLOORS;
use crate::jump::boosts;
use crate::jump::counts::Timers;
use crate::jump::write::{bot_records, pattern_records};
use crate::movement::restarts::{OTHER_WAY, is_known};
use crate::movement::waiting::{early_moves, flights};
use crate::movement::write::{Life, speeds_in_use, start_losses};
use crate::movement::{freezes, restarts, takes, waiting};
use crate::reaction::hits::Shots;
use crate::score::penalties;
use crate::wall::rebounds;
use crate::wall::search::Keeping;
use crate::wall::slopes::{Lead, Part};
use crate::wall::turns::NewTurns;
use crate::wall::write::Turns;
use crate::{crouch, distance, flight, jump, movement, reaction};
use contracts::Effort;
use contracts::report::Report;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{
    Bot, First, Movement, Pattern, Range, Rebound, Start, Swing, weighted_mean,
};
use physics::distances::crossing::Sweep;
use physics::walls::Room;
use simulation::judge::Judge;

/// Reason for a bot whose movement profiles differ in what they share.
const ALIKE: &str = "flight, endless jumps, distance and turns at walls are the same for all its \
                     movement profiles";

/// Reason for a bot that only finds the player once it is hurt.
const EARLY: &str =
    "it keeps its distance to the player from the start, and not only once a hit has hurt it";

/// Reason for a bot that keeps its distance to another one of its team until it finds the player.
const NO_MATE: &str =
    "it does not keep its distance to another bot of its team while it has not found the player";

/// Reason for a bot whose speed depends on the direction.
const ONE_SPEED: &str =
    "an Aimbeast bot is equally fast in every direction, so some directions get another speed";

/// The event of a bot that ends the run at the first hit.
const OVER: NewEvent = NewEvent {
    names: ["ON HIT", "END MATCH"],
    chance: 1.0,
    power: None,
    interval: None,
};

/// What the player and the room have to do with the movement of a bot.
#[derive(Debug)]
pub(crate) struct Influences {
    /// How the bot turns around at walls.
    pub turns: Turns,
    /// The distance from the player that the bot keeps, if it does.
    pub distance: Option<Arc<NewDistance>>,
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
    /// Whether the bot never touches anything on its way to and fro.
    pub is_free: bool,
    /// How it keeps both parts of its movement along a slope together, if it does.
    pub lead: Option<Lead>,
    /// How it makes up for walls that do not throw it back, if it does.
    pub rebound: Option<Rebound>,
    /// Whether a hit on it ends the run.
    pub ends: bool,
    /// Whether launch pads send it at the player, so that it does not grow in its place.
    pub is_thrown: bool,
}

/// Takes the acceleration away from the records of a bot that never moves by itself. The game would use it to walk back to where the bot just was,
/// also in the air (docs/porting-followup.md, C-012). One that floats and has friction there keeps it in its stead.
fn rest(movement: &Movement, body: &mut [NamedValue]) {
    let is_slowed = movement.floats() && movement.air_friction > 0.0;
    let force = body
        .iter_mut()
        .find(|(name, _)| *name == "MovementAcceleration" && !is_slowed);
    if let Some((_, value)) = force {
        *value = number(0.0);
    }
}

/// Writes the movement profiles of a bot, and returns the records of the bot for
/// its movement and its speed. One without profiles stays where it is, or only pushes itself up. The records of its body may change.
pub(crate) fn write(
    bot: &Bot,
    Influences {
        mut turns,
        distance,
        shots,
        can_hurt,
        is_slowed,
        life,
        penalty,
        height,
        is_free,
        lead,
        rebound,
        ends,
        ..
    }: Influences,
    body: &mut [NamedValue],
    parts: &mut Parts,
    report: &mut Report,
    reasons: &mut Vec<&'static str>,
) -> Result<Vec<NamedValue>, Box<dyn Error>> {
    let patterns = most_common(bot, report);
    let main = longest_used(bot, patterns.iter().copied());
    let movement = &bot.character.movement;
    let mut events = Vec::from_iter(boosts::event(bot));
    events.extend(freezes::event(bot));
    events.extend(penalties::event(&bot.character, penalty));
    events.extend(ends.then_some(OVER));
    let Some(main) = main.map(|pattern| &pattern.value) else {
        let mut records = events::write::records(events, reasons);
        rest(movement, body);
        records.push(("MovementSpeed", number(movement.speed)));
        return Ok(records);
    };
    let resting = movement.flight.and_then(|flight| flight.resting);
    let speed = only_speed(&patterns, bot, life, reasons) * turns.speed() * resting.unwrap_or(1.0);
    let leads = |part| lead.is_some_and(|lead| lead.part == part);
    let [is_led, leads_flight] = [Part::Upright, Part::Level].map(leads);
    let flown = leads_flight.then(|| following(main));
    let flown = flown.as_ref().unwrap_or(main);
    let is_begun = is_led && flight::write::begins_shorter(main);
    let is_loose = is_free || lead.is_some();
    let start = movement::write::start(main, life.can_end);
    let climbs = if lead.is_some() {
        main.first.upward
    } else {
        start.upward
    };
    let mut records = flight::write::records(
        flown,
        movement,
        climbs,
        (height, is_loose),
        &mut events,
        reasons,
    );
    events.extend(lead.map(|lead| lead.event()));
    if patterns.iter().any(|it| it.value.jumps.is_some()) {
        let jumps = bot_records(main.jumps, bot, turns.strength(), &mut events, reasons);
        records.extend(jumps);
    }
    reasons.extend(crouch::write::loss(bot));
    events.extend(crouch::write::events(bot));
    let flights = flights(bot, can_hurt, events.len());
    let is_early = flights.is_empty();
    events.extend(waiting::events(bot, can_hurt, is_slowed));
    events.extend(flights);
    reasons.extend(early_moves(bot).filter(|_| is_early));
    let has_mate = patterns.iter().any(|it| it.value.mate_distance.is_some());
    reasons.extend(has_mate.then_some(NO_MATE));
    events.extend(reaction::write::events(&patterns, bot, shots, reasons));
    let touches = rebound.and_then(|rebound| rebounds::add(rebound, bot, &mut events));
    if let Some(rebound) = rebound.filter(|_| touches == Some(rebounds::TOUCHES)) {
        turns.touch();
        rebounds::change(rebound, body);
        rebounds::change(rebound, &mut records);
    }
    reasons.extend(touches);
    records.extend(events::write::records(events, reasons));
    let is_forced = |pattern: &&Sourced<Pattern>| movement::write::is_forced(&pattern.value);
    let can_stop = !patterns.iter().any(is_forced);
    let stop = distance.as_ref().filter(|_| can_stop);
    let stop = stop.map(|distance| distance.stop());
    let keeping = distance.map(|distance| distance.settle(reasons));
    if let Some(keeping) = &keeping {
        records.extend(distance::write::records(keeping));
        reasons.extend(bot.finds_late.then_some(EARLY));
    }
    if let [pattern] = patterns[..]
        && let Some(recording) = &pattern.value.recording
    {
        let (steps, mixed) = takes::profile(recording);
        let name = parts.add_records(&RECORDING, &pattern.value.name, steps)?;
        let target = format!("{name}.{}", RECORDING.extension);
        report.add_value(pattern, Some(target), mixed.as_slice());
        records.extend([
            ("MovementProfilesType", scenario_text("TDS")),
            (PROFILES[0][0], scenario_text(&name)),
            ("MovementSpeed", number(speed)),
            ("EnableBotMovement?", Value::Bool(true)),
            ("MovementProfilesCount", number(1.0)),
        ]);
        return Ok(records);
    }
    let share = |pattern: &Pattern| {
        let jumps = pattern.jumps.filter(|_| Way::new(bot) != Way::Tries);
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
    let is_risky = |first| speed > 0.0 && looks && is_known(first);
    let waits = must_wait(bot) && can_hurt;
    let is_alone = patterns.len() == 1 && speed > 0.0;
    let timers = Timers::new(bot);
    let detour = turns.detour(0, main).filter(|_| is_alone && !waits);
    let short = if waits && is_alone && is_risky(start) {
        let still = movement::write::records(&Pattern::default(), None, First::default());
        Some((still, restarts::SHORT))
    } else {
        detour.map(|time| {
            let (pattern, first) = before_turn(main, start);
            let sideways = turns.sideways(0, main);
            let changes = changes(
                &pattern,
                sideways,
                first,
                keeping.as_ref(),
                (bot, &timers),
                &mut Vec::new(),
            );
            (changes, time)
        })
    };
    let is_fresh = short.is_some();
    if let Some((changes, time)) = short {
        let name = restarts::name(&main.name);
        let name = parts.add(&MOVEMENT, &name, &MOVEMENT_RECORDS, changes)?;
        records.extend(restarts::records(&name, time));
    }
    let slots = PROFILES.into_iter().skip(usize::from(is_fresh));
    for (index, (pattern, slot)) in patterns.iter().zip(slots).enumerate() {
        let [profile, weight, has_time, min, max] = slot;
        let mut reasons = turns.losses(index, &pattern.value);
        let sideways = turns.sideways(index, &pattern.value);
        let sideways = if is_led {
            sideways.map(without_end)
        } else {
            sideways
        };
        let led = is_led.then(|| led(&pattern.value));
        let first = turns.first(index, movement::write::start(&pattern.value, life.can_end));
        let first = if is_begun { mirrored(first) } else { first };
        if speed > 0.0 {
            let is_late = detour.is_none() && turns.detour(index, &pattern.value).is_some();
            reasons.extend(start_losses(&pattern.value, first, is_late));
        }
        let looks_first = is_fresh && detour.is_none();
        reasons.extend((is_risky(first) && !looks_first).then_some(OTHER_WAY));
        reasons.extend(jump::write::loss(&pattern.value, &timers));
        let keeping = keeping.as_ref().filter(|_| ptr::eq(&pattern.value, main));
        let mut changes = changes(
            led.as_ref().unwrap_or(&pattern.value),
            sideways,
            first,
            keeping,
            (bot, &timers),
            &mut reasons,
        );
        if !main.turns {
            changes.extend(movement::write::rests(&pattern.value, &patterns));
        }
        let stop = stop.iter().flatten().filter(|_| first.forward.is_none());
        changes.extend(stop.cloned());
        let name = parts.add(&MOVEMENT, &pattern.value.name, &MOVEMENT_RECORDS, changes)?;
        let target = format!("{name}.{}", MOVEMENT.extension);
        reasons.extend(reaction::write::loss(&pattern.value, shots));
        report.add_value(pattern, Some(target), &reasons);
        records.push((profile, scenario_text(&name)));
        records.push((weight, number(pattern.value.weight)));
        let endless = is_fresh.then(restarts::endless);
        if let Some(time) = endless.or(pattern.value.time) {
            records.extend([
                (has_time, Value::Bool(true)),
                (min, number(time.min)),
                (max, number(time.max)),
            ]);
        }
    }
    let several = patterns.len() > 1;
    let turns_itself = main.slope.is_some() && main.walls.is_some();
    reasons.extend((is_flying && !turns_itself && !is_loose).then_some(BEFORE_FLOORS));
    records.extend(match lead {
        Some(lead) => lead.records(),
        None => turns.records(keeping.is_some() || is_flying),
    });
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

/// Returns a movement profile and its first directions for the short way of a bot before it turns around. Its end also
/// turns the bot around between ahead and back, so it only moves there if any direction is right.
fn before_turn(main: &Pattern, start: First) -> (Pattern, First) {
    let pattern = Pattern {
        forward: main.forward.filter(|_| start.forward.is_none()),
        ..main.clone()
    };
    let first = First {
        forward: None,
        ..start
    };
    (pattern, first)
}

/// Returns the first directions with the other side. Each new life, the first direction of a flight that begins with an event already counts as a change, after the bot has chosen its side (`AB_M_BOT` 23664 and 23781), so
/// the event of a flight that leads turns that around at once.
fn mirrored(first: First) -> First {
    let turned = |start: Start| Start {
        half: start.half.opposite(),
        ..start
    };
    First {
        sideways: first.sideways.map(turned),
        forward: first.forward.map(turned),
        ..first
    }
}

/// Returns a pattern whose flight only turns around with its level movement.
fn following(pattern: &Pattern) -> Pattern {
    let upward = pattern.upward.map(|swing| Swing {
        first: None,
        ..without_end(swing)
    });
    Pattern {
        upward,
        ..pattern.clone()
    }
}

/// Returns a pattern whose level movement only turns around with its flight.
fn led(pattern: &Pattern) -> Pattern {
    Pattern {
        sideways: pattern.sideways.map(without_end),
        forward: pattern.forward.map(without_end),
        ..pattern.clone()
    }
}

/// Returns a movement to and fro whose ways do not end by themselves.
fn without_end(swing: Swing) -> Swing {
    Swing {
        there: restarts::endless(),
        back: restarts::endless(),
        ..swing
    }
}

/// Returns the records of a movement profile, with some times to the sides and a distance if the bot keeps one.
fn changes(
    pattern: &Pattern,
    sideways: Option<Swing>,
    first: First,
    keeping: Option<&Sweep>,
    (bot, timers): (&Bot, &Timers),
    reasons: &mut Vec<&'static str>,
) -> Vec<NamedValue> {
    let mut changes = movement::write::records(pattern, sideways, first);
    changes.extend(keeping.into_iter().flat_map(distance::write::pauses));
    changes.extend(pattern_records(pattern, bot, timers));
    changes.extend(crouch::write::records(pattern, bot, reasons));
    changes
}

/// Returns the distance from the player that a bot gets, if it keeps one. It starts in some distance
/// from a player who does not move, and in a room, if these are known.
pub(crate) fn new_distance(
    name: &str,
    bot: &Bot,
    room: Option<&Room>,
    start: Option<Range>,
    life: Life,
    effort: Effort,
) -> Option<NewDistance> {
    let patterns = most_common(bot, &mut Report::default());
    let main = longest_used(bot, patterns.iter().copied())?;
    let speed = only_speed(&patterns, bot, life, &mut Vec::new());
    let movement = &bot.character.movement;
    let pattern = Pattern {
        distance: main
            .value
            .distance
            .and_then(|it| shared_distance(bot, &patterns, it)),
        ..main.value.clone()
    };
    let judge = || Judge::all(name, bot, &[&pattern], room?).pop();
    NewDistance::new(&pattern, movement, speed, start, effort, judge)
}

/// Returns the mean of the distances that a bot keeps with its patterns, by how long it uses them. Only those count that
/// share a part with the main one, because a mean of others would fit none of them.
fn shared_distance(bot: &Bot, patterns: &[&Sourced<Pattern>], main: Range) -> Option<Range> {
    let patterns = patterns.iter().map(|pattern| &pattern.value);
    let kept = patterns.filter_map(|it| it.distance.map(|distance| (distance, bot.share(it))));
    let near = kept.filter(|(it, _)| it.min <= main.max && it.max >= main.min);
    let near: Vec<_> = near.collect();
    let mean = |end: fn(&Range) -> f64| {
        let ends = near.iter().map(|(distance, share)| (end(distance), *share));
        weighted_mean(&ends.collect::<Vec<_>>())
    };
    Some(Range::new(mean(|it| it.min)?, mean(|it| it.max)?))
}

/// Returns how a bot in its room turns around at walls.
pub(crate) fn new_turns(name: &str, bot: &Bot, room: Option<&Room>, effort: Effort) -> NewTurns {
    let patterns = most_common(bot, &mut Report::default());
    let patterns: Vec<_> = patterns.iter().map(|pattern| &pattern.value).collect();
    NewTurns::new(name, bot, &patterns, main(bot), room, effort)
}

/// Returns the number of the movement profile that a bot uses most.
pub(crate) fn main(bot: &Bot) -> usize {
    let patterns = most_common(bot, &mut Report::default());
    let main = longest_used(bot, patterns.iter().copied());
    let mut places = patterns.iter();
    let main = places.position(|pattern| main.is_some_and(|main| ptr::eq(*pattern, main)));
    main.unwrap_or(0)
}

/// Returns how a bot keeps this distance while it is judged.
pub(crate) fn keeping(distance: Arc<NewDistance>) -> Keeping {
    Keeping {
        key: format!("{distance:?}"),
        sweep: Box::new(move || distance.settle(&mut Vec::new())),
    }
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
            let part = lasting_speed(pattern, bot);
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
