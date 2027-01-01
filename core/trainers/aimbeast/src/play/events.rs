//! Reads the events of a scenario that is played (`AI_Spawner_Manager` 7878, `Execute Event`).

use crate::AIMBEAST;
use crate::file::format::{SaveObject, Tag, TagValue, Value};
use crate::score::read::{field, number_field, text_field};
use crate::spawn::read::knows_system;
use contracts::scenario::profiles::Range;
use simulation::stage::events::{Cue, Event, Events, Feat};
use support::settings::Settings;

/// The name of an event that gives the player another weapon.
const SWITCH_WEAPON: &str = "SWITCH WEAPON";

/// Reads the events of a scenario. Only they choose the next bot if the scenario says so.
pub(crate) fn events(scenario: &SaveObject, settings: &Settings) -> Events {
    if !settings.flag("Enable Events?") || !knows_system(settings) {
        return Events::default();
    }
    let arms: Vec<_> = arms(scenario, settings).collect();
    let bots = match value(scenario, "Bots") {
        Some(Value::Strs(names)) => names.iter().map(ToString::to_string).collect(),
        _ => Vec::new(),
    };
    let has_rounds = settings.flag("CycleBotProfiles?");
    let least = if settings.is_exact() { i64::MIN } else { 0 };
    let all = active(scenario, settings).iter();
    Events {
        all: all
            .zip(1..)
            .filter_map(|(event, number)| {
                read((event, number), [&bots, &arms], (has_rounds, least))
            })
            .collect(),
        is_ruling: settings.flag("Cycle Bot Profiles Only with Events?"),
        begins_in_order: settings.flag("SpawnInOrderBots?"),
    }
}

/// Returns the events of a scenario that can happen, or none if it does not enable them.
fn active<'a>(scenario: &'a SaveObject, settings: &Settings) -> &'a [Vec<Tag>] {
    let count = settings.number("Events Amount").unwrap_or_default() as usize;
    match value(scenario, "Events") {
        Some(Value::Structs(events)) if settings.flag("Enable Events?") => {
            &events.elements[..count.min(events.elements.len())]
        }
        _ => &[],
    }
}

/// Returns what an event does, one after the other.
fn effects(event: &[Tag]) -> impl Iterator<Item = &[Tag]> {
    let effects = match field(event, "EventsTriggered") {
        Some(TagValue::Structs(effects)) => effects.elements.as_slice(),
        _ => &[],
    };
    effects
        .iter()
        .take(number_field(event, "EventTriggeredAmount") as usize)
        .map(Vec::as_slice)
}

/// Returns the names of all weapons that the player can have: first that of the character, which has no name here, and then those that
/// events give the player. The game only loads them for events whose name is written like here (`Aimbeast_Functions_Lib` 5418 to 6821).
pub(crate) fn arms(scenario: &SaveObject, settings: &Settings) -> impl Iterator<Item = String> {
    let events = active(scenario, settings).iter();
    let switches = events.flat_map(|event| effects(event));
    let switches = switches.filter(|tags| text_field(tags, "EventTriggered") == SWITCH_WEAPON);
    let mut names = vec![String::new()];
    for name in switches.map(|tags| text_field(tags, "Weapon")) {
        if !names[1..]
            .iter()
            .any(|other| other.eq_ignore_ascii_case(&name))
        {
            names.push(name);
        }
    }
    names.into_iter()
}

/// Returns a record of a scenario.
pub(crate) fn value<'a>(scenario: &'a SaveObject, name: &str) -> Option<&'a Value> {
    let mut records = scenario.records.iter();
    records
        .find(|record| record.name.to_string() == name)
        .map(|record| &record.value)
}

/// Reads the event with a number, unless nothing starts it. The game knows the texts of a begin and of a timer in any case, but the others
/// only as they are written here. Only the first ten events have a timer, whose time is any between both numbers, whichever is larger
/// (`Event_Timer_1` 8110 to `Event_Timer_10` 9343, `Get Event Timer Duration`).
fn read(
    (event, place): (&[Tag], usize),
    names: [&[String]; 2],
    rules: (bool, i64),
) -> Option<Event> {
    let number = |name: &str| number_field(event, name);
    let trigger = text_field(event, "EventTrigger");
    let cue = match trigger.as_str() {
        "SESSION TIME" => Cue::Left(number("SessionTime")),
        "KILL COUNT" => Cue::Kills(number("KillsRequired")),
        "ON KILL" => Cue::Kill,
        "BOT COUNT" => Cue::Bots(number("BotsCount")),
        "ON MISS" => Cue::Miss,
        _ if trigger.eq_ignore_ascii_case("ON START") => Cue::Start,
        _ if trigger.eq_ignore_ascii_case("TIMER") && place <= AIMBEAST.play_events.timers => {
            Cue::Timer(Range {
                min: number("IntervalMin"),
                max: number("IntervalMax"),
            })
        }
        _ => return None,
    };
    Some(Event {
        cue,
        chance: number("EventChance"),
        feats: effects(event)
            .filter_map(|tags| feat(tags, names, rules))
            .collect(),
    })
}

/// Reads what an event does, whose name the game knows in any case. The bots may come in rounds, and an event asks for so many of them at least.
fn feat(
    tags: &[Tag],
    [bots, arms]: [&[String]; 2],
    (has_rounds, least): (bool, i64),
) -> Option<Feat> {
    let number = |name: &str| number_field(tags, name);
    let text = |name: &str| text_field(tags, name).to_ascii_uppercase();
    match text("EventTriggered").as_str() {
        "DESTROY BOTS" => Some(Feat::Destroy(spared(
            &text_field(tags, "WhitelistedBots"),
            bots,
        ))),
        "CYCLE BOTS" if !has_rounds => match text("BotsCycleBehaviour").as_str() {
            "FORWARD" => Some(Feat::Forward),
            "BACK" => Some(Feat::Back),
            "RANDOM" => Some(Feat::Random),
            "INDEX" => Some(Feat::Choose(number("BotsCycleIndex") as i64 - 1)),
            _ => None,
        },
        SWITCH_WEAPON => {
            let name = text_field(tags, "Weapon");
            let mut others = arms.iter().skip(1);
            let place = others.position(|other| other.eq_ignore_ascii_case(&name));
            place.map(|place| Feat::Arm(place + 1))
        }
        "UPDATE BOT AMOUNT" => Some(Feat::Count((number("NewBotAmount") as i64).max(least))),
        "POINTS BONUS" => Some(Feat::Points(number("PointsBonusAmount").round())),
        "POINTS PENALTY" => Some(Feat::Fine(number("PointsPenaltyAmount").round())),
        _ => None,
    }
}

/// Returns the bots that stay. The list has their numbers from 1 on, with commas in between, and a bot counts as the first
/// one with its name.
fn spared(numbers: &str, bots: &[String]) -> Vec<usize> {
    let numbers: Vec<_> = numbers.split(',').collect();
    let first = |name: &String| {
        bots.iter()
            .position(|other| other.eq_ignore_ascii_case(name))
    };
    let is_spared = |name: &String| {
        first(name).is_some_and(|index| numbers.contains(&(index + 1).to_string().as_str()))
    };
    let names = bots.iter().enumerate();
    names
        .filter(|(_, name)| is_spared(name))
        .map(|(index, _)| index)
        .collect()
}
