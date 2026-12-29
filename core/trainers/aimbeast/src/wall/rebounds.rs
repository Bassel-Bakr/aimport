//! Writes how a bot that walls throw back in the source gets about as high here, where they only stop it (docs/porting-followup.md, C-042).

use std::collections::BTreeMap;

use crate::common::events::write::{NewEvent, SLOTS};
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number, text};
use contracts::report::{Chapter, Note};
use contracts::scenario::Scenario;
use contracts::scenario::profiles::{Bot, Range, Rebound, Trial};

/// Names of the events that turn a bot around when it touches something, and back when that was the ground.
const TURNS: [[&str; 2]; 2] = [
    ["ON COLLISION", "SWITCH DIRECTION (L/R)"],
    ["ON LANDED", "SWITCH DIRECTION (L/R)"],
];

/// The effect of an event that lets a bot jump off the ground.
const JUMP: &str = "JUMP";

/// What is different for a bot with these events.
pub(crate) const TOUCHES: &str = "walls do not throw it back, but it turns around as soon as it touches one. Slanted ones turn it down as in the source, but less, and never up, \
     so how strong it jumps and falls is chosen to get it about as high";

/// Reason for a bot that has too few events left for that.
const NO_EVENTS: &str =
    "slanted walls do not throw it up or down, because an Aimbeast bot has at most 5 events";

/// How the bots of a scenario make up for walls that do not throw them back, by their names.
pub(crate) type Rebounds = BTreeMap<String, Rebound>;

/// Returns a scenario without all that, on which no search depends, and what it was. There is no other scenario if there is nothing of it.
pub(crate) fn apart(scenario: &Scenario) -> (Option<Scenario>, Rebounds) {
    let kinds = scenario.bots.value.kinds.iter();
    let all = kinds.filter_map(|kind| {
        Some((
            kind.name.clone(),
            kind.profile.as_ref()?.value.character.movement.rebound?,
        ))
    });
    let all: Rebounds = all.collect();
    if all.is_empty() {
        return (None, all);
    }
    let mut plain = scenario.clone();
    let kinds = plain.bots.value.kinds.iter_mut();
    for bot in kinds.filter_map(|kind| kind.profile.as_mut()) {
        bot.value.character.movement.rebound = None;
    }
    (Some(plain), all)
}

/// Lets a bot that moves to its sides turn around when it touches something, if it has enough events left, and only then. A landing is a touch too, but turns nobody
/// around in the source, so another event can turn the bot back at once. Returns what is different then.
pub(crate) fn add(rebound: Rebound, bot: &Bot, events: &mut Vec<NewEvent>) -> Option<&'static str> {
    if !bot
        .patterns
        .iter()
        .any(|pattern| pattern.value.sideways.is_some())
    {
        return None;
    }
    let turns = &TURNS[..1 + usize::from(rebound.returns)];
    if events.len() + turns.len() > SLOTS.len() {
        return Some(NO_EVENTS);
    }
    let jumps = events.iter_mut().filter(|event| event.names[1] == JUMP);
    jumps
        .filter_map(|event| event.power.as_mut())
        .for_each(|power| {
            *power = Range::new(power.min * rebound.jump, power.max * rebound.jump);
        });
    events.extend(turns.iter().map(|names| NewEvent {
        names: *names,
        chance: 1.0,
        power: None,
        interval: None,
    }));
    Some(TOUCHES)
}

/// Changes how strong the bot of some records jumps and falls.
pub(crate) fn change(rebound: Rebound, records: &mut [NamedValue]) {
    for (name, value) in records {
        let times = match *name {
            "JumpVelocity" => rebound.jump,
            "GravityScale" => rebound.fall,
            _ => continue,
        };
        if let Value::Float(speed) = value {
            *value = number(f64::from(*speed) * times);
        }
    }
}

/// Tells somebody who goes on with the new scenario how a bot turns around at walls now, if its records have the event for that.
pub(crate) fn note(name: &str, rebound: &Rebound, records: &[NamedValue]) -> Option<Note> {
    let [[touch, turn], [landing, _]] = TURNS;
    let slot = |trigger: &'static str| {
        let trigger = text(trigger);
        let place = SLOTS.iter().position(|slot| {
            records
                .iter()
                .any(|(record, value)| *record == slot[0] && *value == trigger)
        });
        place.map(|place| place + 1)
    };
    let slots = [slot(touch)?, slot(landing).unwrap_or_default()];
    Some(Note {
        key: "wall-pushes",
        chapter: Chapter::Bots,
        title: "Walls that throw bots back".to_owned(),
        summary: "No wall of Aimbeast throws a bot back, so an event of the bot turns it around when it touches one, and its jumps and its gravity make up for the height.".to_owned(),
        before: vec![
            "Walls throw the bots back like a mirror. A wall that leans turns a part of their speed into speed up or down: a bot that falls onto a lower wall falls less steeply after it, one that flies level or up \
             gets higher, and upper walls throw all of them down."
                .to_owned(),
        ],
        after: after(name, (turn, slots), rebound, records),
        differences: differences(name, rebound.trial.as_ref()),
        changes: changes(touch, slots[0]),
    })
}

/// Says which events and settings of a bot do that now, and with which values.
fn after(
    name: &str,
    (turn, [touch, landing]): (&str, [usize; 2]),
    rebound: &Rebound,
    records: &[NamedValue],
) -> Vec<String> {
    let value = |name: &str| {
        let mut all = records.iter().rev();
        all.find_map(|(record, value)| match value {
            Value::Float(number) if *record == name => Some(f64::from(*number)),
            _ => None,
        })
    };
    let [touches, lands] = TURNS.map(|[trigger, _]| trigger);
    let event = format!(
        "\"{name}\" turns around as soon as it touches something: `EventTrigger_{touch}` is `{touches}`, and `EventTriggered_{touch}` is `{turn}`. It does not look for walls at its sides."
    );
    let back = (landing > 0).then(|| format!("The ground counts as something that it touches too, so a second event turns it back when it lands: `EventTrigger_{landing}` is `{lands}`."));
    let jump = value("JumpVelocity").map(|speed| {
        let times = rebound.jump;
        format!("It jumps with {} cm/s (`JumpVelocity`), {times:.2} times as much as by a direct conversion.", whole(speed))
    });
    let fall = value("GravityScale").map(|gravity| format!("Its gravity is {gravity:.3} (`GravityScale`), {:.2} times as much as by a direct conversion.", rebound.fall));
    let rule = "A body slides along a wall of Aimbeast that leans, which slows a fall and leads it down from upper walls, but never lifts it. So its jumps and its gravity make up for the missing height. Their numbers were found by \
                playing the scenario with several of them.";
    [event]
        .into_iter()
        .chain(back)
        .chain([rule.to_owned()])
        .chain(jump)
        .chain(fall)
        .collect()
}

/// Says how close the movement of a bot is to that of the source, and what is not alike.
fn differences(name: &str, trial: Option<&Trial>) -> Vec<String> {
    let rule = format!(
        "A lower wall never throws \"{name}\" up. If it comes level or flies up, it goes on as before, and if it falls, it still falls more steeply after the wall than in the original."
    );
    let heights = trial.into_iter().flat_map(|trial| &trial.heights).map(|level| {
        let [source, without, with] = [level.source, level.new[0], level.new[1]].map(beside_eyes);
        let part = whole((1.0 - level.share) * 100.0);
        format!("For {part}% of the time, \"{name}\" is higher than {with} the eyes of the player. In the original, that is {source} them, and without all this it would be {without} them.")
    });
    let gaps = trial.map(|Trial { runs, time, gaps, .. }| {
        let [without, with] = gaps.map(whole);
        format!(
            "Overall, the heights of \"{name}\" are {with} cm away from the original on average, and {without} cm without all this. This comes from {runs} runs of {time} s in the simulation of AimPort, not from the \
             games."
        )
    });
    [rule].into_iter().chain(heights).chain(gaps).collect()
}

/// Says what belongs to the event for walls, and what changes it.
fn changes(touch: &str, slot: usize) -> Vec<String> {
    vec![
        format!("The event `{touch}` belongs together with the look for walls being off. If you switch the look on again, the bot turns before it touches a wall, and zigzags where two walls are close."),
        format!("Everything that stops the bot counts as a touch, also a level ceiling and other bots. Without `EventTrigger_{slot}`, it stays at the first wall until its own time to turn is over."),
        "The jump and the gravity only fit these walls and this speed. If you change the walls, the speed, the jumps or the gravity of the bot, try other ones, or change the original and convert it again.".to_owned(),
    ]
}

/// Says how far a height is from that of the eyes of the player.
fn beside_eyes(height: f64) -> String {
    let side = if height < 0.0 { "below" } else { "above" };
    format!("{} cm {side}", whole(height.abs()))
}

/// Shows a number without its decimals.
fn whole(number: f64) -> String {
    format!("{}", number.round() as i64)
}
