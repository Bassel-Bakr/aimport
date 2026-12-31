//! Writes the neutral scenario as an Aimbeast scenario, and reports what each value
//! became.
//!
//! The records are those of the newest known files, in their order
//! (docs/aimbeast-scen-format.md, section 7). Records that no rule sets have a
//! value that real files use or that turns the feature off.

pub(crate) mod bots;
pub(crate) mod map;
pub(crate) mod middles;
pub(crate) mod movement;
pub(crate) mod overhead;
pub(crate) mod player;
pub(crate) mod settled;
pub(crate) mod trials;

use std::error::Error;

use crate::AIMBEAST;
use crate::common::weapons::first_weapon;
use crate::distance::{mates, tight};
use crate::file::format::{FString, Value};
use crate::file::parts::{NamedValue, Parts, encode};
use crate::file::schema::SCENARIO;
use crate::jump::air::time_in_air;
use crate::movement::{drifts, renewals};
use crate::path::{rides, shuttles, write as tracks};
use crate::reaction::hits::Hits;
use crate::reaction::knockback::is_moved;
use crate::score::events::{going_on, letting_in};
use crate::score::write::Score;
use crate::session::write::{end_records, ends_by_kills, player_records};
use crate::spawn::seats::Seats;
use crate::spawn::{level, once, seats, sides, slots};
use crate::wall::rebounds;
use crate::wall::slopes;
use crate::write::bots::{Choosing, NewBots, life};
use crate::write::map::Helpers;
use crate::write::trials::Trials;
use crate::zone::{shoves, springs, trapdoors};
use crate::{session, spawn};
use contracts::choices::{Choice, Choices};
use contracts::report::Report;
use contracts::scenario::Scenario;
use contracts::scenario::profiles::Bot;
use contracts::{Effort, NewScenario, Options};

/// Writes a scenario with the files that it needs, and reports what each value
/// became.
pub(crate) fn write(
    scenario: &Scenario,
    options: impl Into<Options>,
    report: &mut Report,
) -> Result<NewScenario, Box<dyn Error>> {
    let written = files(scenario, (options, false), &scenario.name.value, report)?;
    Ok(written.new)
}

/// A scenario that has been written.
pub(crate) struct Written {
    /// Its files.
    pub new: NewScenario,
    /// The names of its bots in the source, each with that of its file.
    pub names: Vec<[String; 2]>,
}

/// Writes a scenario with files whose names begin with a name. For a stage on which one of its bots is tried, nothing is searched for the
/// movement of any of them.
pub(crate) fn files(
    scenario: &Scenario,
    (options, is_stage): (impl Into<Options>, bool),
    name: &str,
    report: &mut Report,
) -> Result<Written, Box<dyn Error>> {
    let Options { effort, choices } = options.into();
    let (plain, rebounds) = rebounds::apart(scenario);
    let scenario = plain.as_ref().unwrap_or(scenario);
    let source = scenario;
    let trials = Trials::new(scenario, effort).filter(|_| !is_stage);
    let movement = if is_stage { Effort::Quick } else { effort };
    let upright = level::settle(scenario);
    let scenario = upright.as_ref().unwrap_or(scenario);
    let retreating = mates::retreat(scenario);
    let scenario = retreating.as_ref().unwrap_or(scenario);
    let calm = tight::settle(scenario);
    let scenario = calm.as_ref().unwrap_or(scenario);
    let joined = slopes::join(scenario);
    let scenario = joined.as_ref().unwrap_or(scenario);
    let begun = middles::settle(scenario);
    let scenario = begun.as_ref().unwrap_or(scenario);
    let loose = drifts::settle(scenario);
    let scenario = loose.as_ref().unwrap_or(scenario);
    let player = scenario.player.as_ref();
    let down = player.and_then(|player| player.value.above);
    let lifted = overhead::lift(scenario, report);
    let down = down.filter(|_| lifted.is_some()).map(|[_, up]| up);
    let scenario = lifted.as_ref().unwrap_or(scenario);
    let spring = springs::lay(scenario, report);
    let scenario = spring.as_ref().map_or(scenario, |it| &it.scenario);
    let shoved = shoves::lay(scenario, report);
    let scenario = shoved.as_ref().map_or(scenario, |it| &it.scenario);
    let limited = settled::settle(scenario);
    let scenario = limited.as_ref().unwrap_or(scenario);
    let renewed = renewals::settle(scenario);
    let scenario = renewed.as_ref().unwrap_or(scenario);
    let can_die = |bot: &Bot| life(scenario, bot).can_end;
    let (ridden, rides) = rides::lay(scenario, can_die, report)
        .or_else(|| shuttles::lay(scenario, can_die, report))
        .unzip();
    let (tracked, gates) = ridden
        .is_none()
        .then(|| tracks::lay(scenario, report))
        .flatten()
        .unzip();
    let (rounded, rounds) = (ridden.is_none() && tracked.is_none())
        .then(|| rides::go_round(scenario, can_die, report))
        .flatten()
        .unzip();
    let scenario = ridden
        .as_ref()
        .or(tracked.as_ref())
        .or(rounded.as_ref())
        .unwrap_or(scenario);
    let rides = rides.or(rounds).unwrap_or_default();
    let gates = gates.unwrap_or_default();
    let is_plain = tracked.is_none();
    let trapped = is_plain.then(|| trapdoors::lay(scenario, report)).flatten();
    let scenario = trapped.as_ref().map_or(scenario, |it| &it.scenario);
    let is_plain = is_plain && trapped.is_none();
    let sides = is_plain
        .then(|| sides::part(scenario, |bot| is_moved(bot, scenario, time_in_air), report))
        .flatten();
    let scenario = sides.as_ref().map_or(scenario, |sides| &sides.scenario);
    let hits = first_weapon(scenario).map(|weapon| Hits::new(weapon, scenario));
    let survives = |bot: &Bot| {
        let is_survivor = hits.as_ref().is_some_and(|hits| hits.is_survivor(bot));
        is_survivor && overhead::ends_run(source, bot)
    };
    let seats = (is_plain && sides.is_none())
        .then(|| seats::seat([scenario, source], survives))
        .flatten();
    let seated = seats.as_ref().map(|seats| seats.free(scenario));
    let scenario = seated.as_ref().unwrap_or(scenario);
    let lined = (sides.is_none() && seats.is_none())
        .then(|| once::line_up(scenario))
        .flatten();
    let scenario = lined.as_ref().unwrap_or(scenario);
    let tie = (is_plain && sides.is_none() && seats.is_none() && lined.is_none())
        .then(|| slots::tie(scenario))
        .flatten();
    let tied = tie.as_ref().map(|tie| tie.free(scenario));
    let scenario = tied.as_ref().unwrap_or(scenario);
    let mut parts = Parts::new(name);
    let score = Score::new(scenario, ends_by_kills(scenario), report);
    let character = convert_character(scenario, choices, &mut parts, report)?;
    let choosing = Choosing {
        effort,
        movement,
        rebounds: &rebounds,
        trials: trials.as_ref(),
        is_tied: tie.is_some() || seats.is_some(),
    };
    let bots = bots::write([scenario, source], choosing, &mut parts, report)?;
    let map = map::write(
        scenario,
        &bots,
        Helpers {
            gates: &gates,
            rides: &rides,
            sides: sides.as_ref(),
            tie: tie.as_ref(),
            seats: seats.as_ref(),
            trapdoors: trapped.as_ref().map_or(&[], |it| it.all.as_slice()),
            shoves: shoved.as_ref(),
            spring: spring.as_ref(),
            view: down,
            digs: choices.has(Choice::Pit),
        },
        &mut parts,
        report,
    )?;
    let records = [
        session::write::records(
            scenario,
            (&character, &map.name),
            bots.only_headshots,
            seats.as_ref().map(Seats::target),
            report,
        ),
        bot_records(&bots),
        spawn::write::records(bots.delay, bots.together, bots.order, &map.blocked),
        score.records(scenario),
        score.system.movement_records(score.factor),
        player_records(scenario, report),
        end_records(
            scenario,
            (&map.groups, map.ends),
            score.system.distance_limit(scenario),
            report,
        ),
        score.event_records(tie.as_ref().map_or_else(Vec::new, |tie| {
            vec![
                going_on(AIMBEAST.spawn_slots.step),
                letting_in(tie.number(), AIMBEAST.spawn_sides.opens),
            ]
        })),
    ];
    let mut records = records.concat();
    if let Some(sides) = &sides {
        replace(&mut records, sides::records(sides));
    }
    if let Some(seats) = &seats {
        replace(&mut records, seats.records(&bots.names));
        report.note(seats.note());
    }
    if let Some(tie) = &tie {
        replace(&mut records, tie.records(&bots.names));
        report.note(tie.note());
    }
    let kinds = bots.kinds.iter().zip(&bots.names);
    Ok(Written {
        names: kinds
            .map(|(kind, name)| [kind.name.clone(), name.clone()])
            .collect(),
        new: NewScenario {
            content: encode(&SCENARIO, records)?,
            parts: parts.into_files(),
        },
    })
}

/// Replaces the values of some records.
fn replace(records: &mut [NamedValue], changes: Vec<NamedValue>) {
    for (name, value) in changes {
        if let Some(record) = records.iter_mut().find(|(found, _)| *found == name) {
            record.1 = value;
        }
    }
}

/// Writes the player, if there is more than a name, and returns the name of the
/// character.
fn convert_character(
    scenario: &Scenario,
    choices: Choices,
    parts: &mut Parts,
    report: &mut Report,
) -> Result<String, Box<dyn Error>> {
    let (name, reasons) = match &scenario.player {
        Some(player) => (
            player::write(scenario, player, choices, parts, report)?,
            [].as_slice(),
        ),
        None => (
            scenario.character.value.clone(),
            ["characters are not converted yet, so Aimbeast needs one with this name"].as_slice(),
        ),
    };
    let target = format!("CharacterProfile = {name}");
    report.add_value(&scenario.character, Some(target), reasons);
    Ok(name)
}

/// Builds the records that name the bots.
fn bot_records(bots: &NewBots) -> Vec<NamedValue> {
    let names = bots.names.iter().map(|name| FString::new(name));
    vec![
        ("Bots", Value::Strs(names.collect())),
        ("BotsWeight", Value::Floats(bots.weights.clone())),
        ("BotNumber", Value::Int(bots.count)),
    ]
}
