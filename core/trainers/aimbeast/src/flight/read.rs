//! Reads how a bot flies: by its own times for up and down, or because events move it.

use crate::AIMBEAST;
use crate::common::events::acts::{has_times, only_turns};
use crate::common::events::read::Event;
use crate::file::files::{Files, Profile};
use crate::flight::lost;
use contracts::scenario::profiles::{Flight, Half, Movement, Range, Start, Swing};

/// Reason for a bot that events move up and down.
const BY_EVENTS: &str = "events move it up and down at random in Aimbeast, but here in turn";

/// Reason for a bot that flies up and down by its own times, but not in turns.
const RANDOM_FLIGHT: &str =
    "it chooses between up and down at random in Aimbeast, but here it takes both in turn";

/// What happens to a bot up and down, whatever its movement profile is.
pub(crate) struct Vertical {
    /// How fast it flies.
    pub(crate) flight: Flight,
    /// When it flies up and down.
    pub(crate) swing: Swing,
    /// In which of these directions it always begins, if in one.
    pub(crate) first: Option<Start>,
}

/// Lets a bot fly up and down. In the game, only its target does, and its body stays below. A
/// body that floats has a share of its acceleration, and any other one walks with all of it and
/// takes every new direction.
pub(crate) fn fly(bot: &Profile, movement: &mut Movement, flight: Flight) {
    if movement.gravity == 0.0 && bot.flag("SpawnInAir?") {
        movement.acceleration *= movement.air_control;
    } else {
        movement.keeps_direction = false;
    }
    movement.air_control = 1.0;
    movement.gravity = 0.0;
    movement.flight = Some(flight);
}

/// Tells whether a bot that stays at its height moves there like one that flies: with all of its
/// acceleration and in every new direction.
pub(crate) fn flies_level(movement: &Movement) -> bool {
    movement.floats() && movement.air_control == 1.0 && !movement.keeps_direction
}

/// Reads how a bot flies up and down: by its own times, or because one of some events moves
/// it. All others are reported.
pub(crate) fn read(
    bot: &Profile,
    movement: &Movement,
    events: &[Event],
    files: &mut Files,
    caveats: &mut Vec<&'static str>,
) -> Option<Vertical> {
    let mut found = has_times(bot).then(|| flown(bot, caveats));
    for event in events {
        let vertical = moved(event, bot, movement);
        if found.is_none() && vertical.is_some() {
            caveats.extend(event.is_random().then_some(BY_EVENTS));
            found = vertical;
        } else {
            let Event {
                trigger, effect, ..
            } = event;
            let source = format!("{}: {trigger}, {effect}", bot.source);
            files
                .report
                .add(&[source], None, &[lost::reason(event, bot)]);
        }
    }
    found
}

/// Reads the flight of a bot that has its own times for it. Its accelerations may depend on its
/// speeds. If it takes up and down in turns, the weights only count for the first direction
/// (docs/porting-followup.md, C-077).
fn flown(bot: &Profile, caveats: &mut Vec<&'static str>) -> Vertical {
    let in_turns = bot.flag("FlyAvoidRepeatingDodgeDirections") && bot.flag("FlyForcedUD?");
    let has_weight = ["FlyUpWeight", "FlyDownWeight"].map(|key| bot.number(key) > 0.0);
    let is_random = !in_turns && has_weight == [true; 2];
    caveats.extend(is_random.then_some(RANDOM_FLIGHT));
    let time = |direction: &str| {
        let is_used = in_turns || bot.number(&format!("Fly{direction}Weight")) > 0.0;
        let [min, max] = ["Min", "Max"].map(|end| format!("Fly{direction}{end}Time"));
        if is_used {
            bot.range(&min, &max)
        } else {
            Range::default()
        }
    };
    let speed = |direction: &str| {
        let [switch, min, max] =
            ["SpeedRandomize?", "Speed", "MaxSpeed"].map(|end| format!("Fly{direction}{end}"));
        bot.switched_range(&switch, &min, &max).mean()
    };
    let is_fixed = bot.flag("FlySpeedScaledAccelerationDeceleration");
    let [up_speed, down_speed] = ["Up", "Down"].map(speed);
    let part = |speed: f64| {
        if is_fixed {
            1.0
        } else {
            speed / AIMBEAST.flight_read.speed_of_whole
        }
    };
    let pause = bot.flag("FlyPauseSwap");
    let half = match has_weight {
        [true, false] => Some(Half::There),
        [false, true] => Some(Half::Back),
        _ => None,
    };
    Vertical {
        first: half.map(|half| Start {
            half,
            returns: true,
        }),
        flight: Flight {
            up_speed,
            down_speed,
            up_acceleration: bot.number("FlyUpAcceleration") * part(up_speed),
            down_acceleration: bot.number("FlyDownAcceleration") * part(down_speed),
            ..Flight::default()
        },
        swing: Swing {
            there: time("Up"),
            back: time("Down"),
            pause: if pause {
                bot.range("FlyPauseTimeMin", "FlyPauseTimeMax")
            } else {
                Range::default()
            },
            ..Swing::default()
        },
    }
}

/// Returns how a timer moves the bot up and down, if it does.
fn moved(event: &Event, bot: &Profile, movement: &Movement) -> Option<Vertical> {
    let moves = event.trigger == "TIMER" && event.chance > 0.0 && event.reach() != [0.0; 2];
    match event.effect.as_str() {
        "FLY UP/DOWN" if moves && !only_turns(bot) => way(event, bot, movement),
        "JUMP (IN AIR)" if moves && movement.gravity == 0.0 => Some(push(event)),
        _ => None,
    }
}

/// Returns how far an event lets a bot fly in the direction of its positive powers. A power below the shortest way leads as far as that
/// (`FlyUp/Down` in `AB_M_BOT`, 74059 to 74329), so that way comes more often than all others. The range has the mean of all ways.
fn flown_way(power: Range, shortest: f64) -> Range {
    let Range {
        min: least,
        max: most,
    } = Range::new(power.min.max(0.0), power.max.max(0.0));
    if most == 0.0 || least >= shortest {
        return Range::new(least, most);
    }
    if most <= shortest {
        return Range::new(shortest, shortest);
    }
    let short = shortest * (shortest - least);
    let long = (most * most - shortest * shortest) / 2.0;
    let mean = (short + long) / (most - least);
    Range::new(shortest, 2.0 * mean - shortest)
}

/// Returns the movement of a bot that flies a way up or down at each event.
/// The next event waits until it is done. The speed may be that at which the bot walks.
fn way(event: &Event, bot: &Profile, movement: &Movement) -> Option<Vertical> {
    let speed = if bot.flag("FlyIndipendedSpeed?") {
        movement.speed
    } else {
        bot.number("FlyMovementSpeed")
    };
    let shortest = bot.number("MinimumDistanceThreshold");
    let Range { min, max } = event.power;
    let powers = [Range::new(min, max), Range::new(-max, -min)];
    let [there, back] = powers.map(|power| flown_way(power, shortest).times(1.0 / speed.max(1.0)));
    (speed > 0.0).then_some(Vertical {
        first: None,
        flight: Flight {
            up_speed: speed,
            down_speed: speed,
            up_acceleration: AIMBEAST.flight_read.event_acceleration,
            down_acceleration: AIMBEAST.flight_read.event_acceleration,
            ..Flight::default()
        },
        swing: Swing {
            there,
            back,
            pause: Range::new(0.0, event.interval.max / event.chance),
            ..Swing::default()
        },
    })
}

/// Returns the movement of a bot that gets a push up or down at each event.
/// Nothing slows it down until the next one.
fn push(event: &Event) -> Vertical {
    let [up, down] = event.reach();
    let both = up > 0.0 && down > 0.0;
    let mean = |reach: f64| {
        if both {
            reach / 2.0
        } else {
            event.power.mean().abs().min(reach)
        }
    };
    let time = Range::new(event.interval.min, event.interval.max / event.chance);
    let used = |reach: f64| if reach > 0.0 { time } else { Range::default() };
    Vertical {
        first: None,
        flight: Flight {
            up_speed: mean(up),
            down_speed: mean(down),
            up_acceleration: AIMBEAST.flight_read.at_once,
            down_acceleration: AIMBEAST.flight_read.at_once,
            ..Flight::default()
        },
        swing: Swing {
            there: used(up),
            back: used(down),
            ..Swing::default()
        },
    }
}
