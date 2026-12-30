//! Reads how a bot moves: its `.lmp` and `.tds` movement profiles, its flight and
//! its jetpack.

use crate::common::events;
use crate::common::events::read::Event;
use crate::common::profiles::PROFILES;
use crate::crouch::read::read_turns;
use crate::dash::read::mean_pause;
use crate::distance::read::{cross, passage, recorded_passage, stops_in_its_distance};
use crate::file::files::{Files, Profile, Purpose};
use crate::file::presets::MOVEMENT_RECORDS;
use crate::file::schema::{MOVEMENT, RECORDING};
use crate::flight::read::{flies_level, fly};
use crate::jump::counts::Stays;
use crate::jump::jetpack::read_key;
use crate::jump::tries::Tries;
use crate::jump::{boosts, bounces, jetpack};
use crate::movement::read::{
    TURNS, chosen, factors, finishes, first_profile_caveat, reachable, turns_around,
};
use crate::movement::recordings::RECORDED;
use crate::movement::{coupled, freezes, recordings, restarts, speeds, stops, waiting};
use crate::play::legs::goes_on;
use crate::score::health;
use crate::spawn::heights::stays_up;
use crate::wall::read::WALLS;
use crate::{crouch, distance, flight, jump, reaction, wall};
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{
    Boost, Crouching, Directions, Flight, Freeze, Hitbox, Movement, Pattern, Range,
};

/// Reason for a bot that waits with changes.
const COOLDOWN: &str =
    "in Aimbeast, it changes a direction a bit later if it has just changed another one";

/// Reason for a bot whose body jumps far below its target.
const LOW_JUMPS: &str =
    "its target floats above its body, so it does not go up and down with the jumps of the body";

/// Reason for a bot that brings changes forward.
const JOINED: &str = "in Aimbeast, it changes a direction at once with another one if that would come \
                      shortly after it";

/// How a bot moves.
pub(crate) struct Read {
    /// The movement profiles.
    pub patterns: Vec<Sourced<Pattern>>,
    /// Whether they follow each other in their order.
    pub in_order: bool,
    /// Time until the next one, for those without an own time.
    pub time: Range,
    /// Whether the bot waits for a hit before it moves.
    pub waits: bool,
    /// Whether it also does so before it flies up and down.
    pub hovers: bool,
    /// How a timer pushes the bot up again and again, if one does.
    pub boost: Option<Sourced<Boost>>,
    /// How a timer stops the bot again and again, if one does.
    pub freeze: Option<Sourced<Freeze>>,
    /// Points for each point of health that the bot has left when it dies, if it gives some.
    pub worth: Option<Sourced<f64>>,
}

/// The events of a bot without those that say how it starts and how it crouches.
pub(crate) struct Started {
    /// All others.
    pub events: Vec<Event>,
    /// Whether it does nothing before the first hit.
    waits: bool,
    /// Whether it does not fly up and down before that.
    hovers: bool,
    /// How it crouches, if a pair of events says that.
    turns: Option<Crouching>,
}

/// Reads the events of a bot with a speed.
pub(crate) fn started(bot: &Profile, speed: f64) -> Started {
    begun(events::read::events(bot), speed)
}

/// Tells how a bot with a speed starts by these events of it.
fn begun(mut events: Vec<Event>, speed: f64) -> Started {
    let waits = waiting::read(&mut events);
    let can_hover = waits || speed == 0.0;
    let hovers = can_hover && waiting::read_flight(&mut events);
    Started {
        waits: waits || hovers,
        hovers,
        turns: read_turns(&mut events),
        events,
    }
}

/// Returns the events of a bot that are not played one by one. A bot that is played does not wait for a hit: its events only set
/// its speed to 0 and back, and it still jumps, flies and blinks meanwhile (AB_M_BOT 26898).
fn unplayed(bot: &Profile) -> Vec<Event> {
    let mut events = events::read::events(bot);
    events.retain(|event| events::acts::act(event).is_none());
    events
}

/// Reads the movement of a bot with this body, and adds its directions, its flight, its jumps and
/// its jetpack to what it can do.
pub(crate) fn read(
    bot: &Profile,
    hitbox: &Hitbox,
    movement: &mut Movement,
    files: &mut Files,
    caveats: &mut Vec<&'static str>,
) -> Read {
    let [ahead_part, back_part] = factors(bot);
    movement.directions = Directions {
        ahead_part,
        back_part,
        ..Directions::default()
    };
    let Started {
        mut events,
        waits,
        hovers,
        turns,
    } = match files.purpose {
        Purpose::Conversion => started(bot, movement.speed),
        Purpose::Trial | Purpose::Play => begun(unplayed(bot), movement.speed),
    };
    speeds::read(&mut events, movement, caveats);
    let (mut found, tries, in_game) = profiles(bot, hitbox, movement, files, caveats);
    for pattern in &mut found.patterns {
        pattern.value.crouching = pattern.value.crouching.or(turns);
    }
    coupled::remove(&mut events, &found.patterns);
    let key = read_key(bot, &tries, &mut events, movement, caveats);
    let jets = key.or_else(|| jetpack::read(bot, &tries, movement, caveats));
    let patterns = (&found.patterns[..], found.time, found.in_order);
    let boost = boosts::read(&mut events, bot, movement);
    let push = boost.as_ref().map(|boost| &boost.value);
    let tries = (&tries[..], &in_game);
    let own_jumps = jump::read::read(tries, patterns, push, &mut events, movement, caveats);
    let jumps_itself = own_jumps.iter().any(Option::is_some);
    let bounces = jets
        .is_none()
        .then(|| bounces::read(&mut events, movement, push, jumps_itself))
        .flatten();
    found.waits = waits;
    found.hovers = hovers;
    reaction::read::read(&mut events, &mut found.patterns);
    found.boost = boost;
    found.freeze = freezes::freeze(&mut events, bot).or_else(|| {
        stops::read(
            &mut events,
            bot,
            (&found.patterns, found.time),
            mean_pause(bot),
        )
    });
    found.worth = health::read(&mut events, bot);
    let vertical = flight::read::read(bot, movement, &events, files, caveats);
    if let Some(vertical) = &vertical {
        fly(bot, movement, vertical.flight);
    } else if flies_level(movement) {
        movement.flight = Some(Flight {
            up_speed: movement.speed,
            down_speed: movement.speed,
            up_acceleration: movement.acceleration,
            down_acceleration: movement.acceleration,
            ..Flight::default()
        });
    }
    let is_lifted = vertical.is_some() || jets.is_some() || bounces.is_some();
    if found.patterns.is_empty() && is_lifted {
        let pattern = Pattern {
            name: "Flight".to_owned(),
            weight: 1.0,
            ..Pattern::default()
        };
        found.patterns.push(bot.sourced(pattern, Vec::new()));
    }
    if movement.speed == 0.0 {
        for pattern in &mut found.patterns {
            pattern.value.recording = None;
            pattern.caveats.retain(|caveat| *caveat != RECORDED);
        }
    }
    let waits = bot.flag("EnableMovement/FlyDodgeCooldown");
    let joins = bot.flag("EnableJoinDirectionsBelowCooldown");
    let floats = movement.gravity == 0.0 && vertical.is_none();
    let is_raised = stays_up(bot);
    let own_jumps = own_jumps.into_iter().chain([None]);
    for (found, own_jumps) in found.patterns.iter_mut().zip(own_jumps) {
        let pattern = &mut found.value;
        pattern.upward = vertical.as_ref().map(|vertical| vertical.swing);
        pattern.first.upward = vertical.as_ref().and_then(|vertical| vertical.first);
        pattern.jumps = jets.or(bounces).or(own_jumps.filter(|_| !floats));
        if floats && is_raised && own_jumps.is_some() {
            found.caveats.push(LOW_JUMPS);
        }
        let swings = [pattern.sideways, pattern.forward, pattern.upward];
        if waits && swings.into_iter().flatten().count() > 1 {
            found.caveats.push(if joins { JOINED } else { COOLDOWN });
        }
    }
    found
}

/// Reads the movement profiles that a bot uses, how it tries to jump with each, and how long it keeps each in the game. They
/// only change if the bot swaps them: each in turn, or at random.
fn profiles(
    bot: &Profile,
    hitbox: &Hitbox,
    movement: &Movement,
    files: &mut Files,
    caveats: &mut Vec<&'static str>,
) -> (Read, Vec<Option<Tries>>, Stays) {
    let count = bot.number("MovementProfilesCount").round() as usize;
    let is_recorded = bot.text("MovementProfilesType").eq_ignore_ascii_case("TDS");
    let is_played = files.purpose.runs();
    let mut read = |index: usize| {
        let name = bot.text(PROFILES[index][0]);
        pattern(&name, None, is_recorded, bot, hitbox, movement, files).0
    };
    let beginning = if is_played {
        None
    } else {
        restarts::beginning(bot, &mut read)
    };
    let is_fresh = beginning.is_some();
    let is_random = bot.flag("SwapMovementProfiles?") && !bot.flag("CycleMovementProfiles?");
    let (mut places, caveat) = if is_random && !is_fresh && !is_played {
        reachable(bot, count)
    } else {
        ((0..count.min(PROFILES.len())).collect(), None)
    };
    caveats.extend(caveat);
    let swaps = places.len() > 1 && bot.flag("SwapMovementProfiles?") && !is_fresh;
    let in_order = swaps && bot.flag("CycleMovementProfiles?");
    let turns = swaps && !finishes(bot);
    if !swaps {
        places.truncate(1);
        places = vec![places.pop().unwrap_or_default().max(usize::from(is_fresh))];
    }
    let walls = wall::read::read(bot);
    let time = bot.range("SwapProfileTimeMin", "SwapProfileTimeMax");
    let mut patterns = Vec::new();
    let mut tries = Vec::new();
    if bot.flag("EnableBotMovement?") {
        for [profile, weight, has_time, min, max] in places.into_iter().map(|place| PROFILES[place])
        {
            let weight = if swaps && !in_order {
                bot.number(weight)
            } else {
                1.0
            };
            let own_time = (swaps && bot.flag(has_time)).then(|| bot.range(min, max));
            let stay = swaps.then(|| own_time.unwrap_or(time));
            let name = bot.text(profile);
            let (mut found, own_tries) =
                pattern(&name, stay, is_recorded, bot, hitbox, movement, files);
            found.value.weight = weight;
            found.value.time = own_time;
            found.value.turns = turns;
            if let Some(beginning) = &beginning {
                found.value.detour = beginning.detour;
                found.sources.extend_from_slice(&beginning.sources);
            }
            found.value.walls = walls;
            patterns.push(found);
            tries.push(own_tries);
        }
        caveats.extend(walls.map(|_| WALLS));
        if swaps {
            caveats.extend(first_profile_caveat(bot, in_order));
            caveats.extend((turns && patterns.iter().any(turns_around)).then_some(TURNS));
        }
    }
    for (tries, pattern) in tries.iter_mut().zip(&patterns) {
        if let Some(tries) = tries.as_mut().filter(|_| swaps) {
            tries.swap_time = Some(pattern.value.time.unwrap_or(time));
        }
    }
    let in_game = Stays::new(&patterns, time, in_order);
    let found = Read {
        time,
        patterns,
        in_order,
        waits: false,
        hovers: false,
        boost: None,
        freeze: None,
        worth: None,
    };
    (found, tries, in_game)
}

/// Reads one movement profile, which a bot may only keep for some time, and how it tries to jump with it. The times ahead and back
/// only count if the bot moves in these directions at all.
fn pattern(
    name: &str,
    stay: Option<Range>,
    is_recorded: bool,
    bot: &Profile,
    hitbox: &Hitbox,
    movement: &Movement,
    files: &mut Files,
) -> (Sourced<Pattern>, Option<Tries>) {
    let class = if is_recorded { &RECORDING } else { &MOVEMENT };
    let profile = files.load(class, &MOVEMENT_RECORDS, name);
    let (mut found, tries) = if is_recorded && !profile.is_plain() {
        (recordings::read(&profile), None)
    } else {
        let tries = Tries::read(&profile, movement.jump_speed.max);
        let crouching = crouch::read::read(&profile, bot, hitbox);
        let caveat = crouch::read::caveat(crouching);
        let found = chosen(&profile, bot, stay, (crouching, caveat));
        let found = match files.purpose {
            Purpose::Trial | Purpose::Play => found,
            Purpose::Conversion => coupled::turn(found, &profile, &events::read::events(bot)),
        };
        (found, tries)
    };
    let factors = found.value.sideways.map(|_| factors(bot));
    if factors == Some([0.0; 2]) {
        found.value.forward = None;
    } else {
        found.value.distance = distance::read::distance(bot);
        let stops = !is_recorded && stops_in_its_distance(&profile);
        if let Some(distance) = found.value.distance.filter(|_| !stops) {
            let passage = if is_recorded {
                recorded_passage(&found.value)
            } else {
                passage(&profile, goes_on(), wall::read::delay(bot))
            };
            let speed = movement.speed * found.value.mean_speed();
            cross(&mut found.value, passage, distance, speed, factors);
        }
    }
    found.value.name = name.to_owned();
    found.value.weight = 1.0;
    (found, tries)
}
