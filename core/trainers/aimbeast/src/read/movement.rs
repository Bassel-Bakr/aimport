//! Reads how a bot moves: its `.lmp` and `.tds` movement profiles, its flight and
//! its jetpack.

use crate::common::events;
use crate::common::profiles::PROFILES;
use crate::crouch;
use crate::crouch::read::read_turns;
use crate::dash::read::mean_pause;
use crate::distance;
use crate::distance::read::cross;
use crate::distance::read::stops_in_its_distance;
use crate::file::files::Files;
use crate::file::files::Profile;
use crate::file::presets::MOVEMENT_RECORDS;
use crate::file::schema::MOVEMENT;
use crate::file::schema::RECORDING;
use crate::flight;
use crate::flight::read::flies_level;
use crate::flight::read::fly;
use crate::jump;
use crate::jump::boosts;
use crate::jump::jetpack;
use crate::jump::jetpack::read_key;
use crate::jump::tries::Tries;
use crate::movement::coupled;
use crate::movement::fading;
use crate::movement::freezes;
use crate::movement::read::TURNS;
use crate::movement::read::chosen;
use crate::movement::read::factors;
use crate::movement::read::finish;
use crate::movement::read::finishes;
use crate::movement::read::first_profile_caveat;
use crate::movement::read::turns_around;
use crate::movement::recordings;
use crate::movement::recordings::RECORDED;
use crate::movement::restarts;
use crate::movement::speeds;
use crate::movement::stops;
use crate::movement::waiting;
use crate::reaction::write as reactions;
use crate::wall::write as walls;
use contracts::model::Sourced;
use contracts::model::profiles::Boost;
use contracts::model::profiles::Directions;
use contracts::model::profiles::Flight;
use contracts::model::profiles::Freeze;
use contracts::model::profiles::Hitbox;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Pattern;
use contracts::model::profiles::Range;

/// Reason for bots that look for walls.
const WALLS: &str = "it turns around shortly before a wall in Aimbeast, not at the wall";

/// Reason for a bot that waits with changes.
const COOLDOWN: &str =
    "in Aimbeast, it changes a direction a bit later if it has just changed another one";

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
    let mut events = events::read::events(bot);
    let waits = waiting::read(&mut events);
    let can_hover = waits || movement.speed == 0.0;
    let hovers = can_hover && waiting::read_flight(&mut events);
    let waits = waits || hovers;
    let turns = read_turns(&mut events);
    speeds::read(&mut events, movement, caveats);
    let (mut found, tries) = profiles(bot, hitbox, movement, files, caveats);
    for pattern in &mut found.patterns {
        pattern.value.crouching = pattern.value.crouching.or(turns);
    }
    coupled::remove(&mut events, &found.patterns);
    let key = read_key(bot, &tries, &mut events, movement, caveats);
    let jets = key.or_else(|| jetpack::read(bot, movement, caveats));
    let patterns = (&found.patterns[..], found.time, found.in_order);
    let own_jumps = jump::read::read(&tries, patterns, &mut events, movement, caveats);
    found.waits = waits;
    found.hovers = hovers;
    reactions::read(&mut events, &mut found.patterns);
    found.boost = boosts::read(&mut events, bot, movement);
    found.freeze = freezes::freeze(&mut events, bot).or_else(|| {
        stops::read(
            &mut events,
            bot,
            (&found.patterns, found.time),
            mean_pause(bot),
        )
    });
    found.worth = fading::read(&mut events, bot);
    let vertical = flight::read::read(bot, movement, &events, files, caveats);
    if let Some(vertical) = &vertical {
        fly(bot, movement, vertical.flight);
    } else if flies_level(movement) {
        movement.flight = Some(Flight {
            up_speed: movement.speed,
            down_speed: movement.speed,
            up_acceleration: movement.acceleration,
            down_acceleration: movement.acceleration,
        });
    }
    if found.patterns.is_empty() && (vertical.is_some() || jets.is_some()) {
        let pattern = Pattern {
            name: "Flight".to_owned(),
            weight: 1.0,
            ..Pattern::default()
        };
        found.patterns.push(bot.sourced(pattern, Vec::new()));
    }
    if movement.speed == 0.0 {
        let caveats = found.patterns.iter_mut().map(|found| &mut found.caveats);
        caveats.for_each(|caveats| caveats.retain(|caveat| *caveat != RECORDED));
    }
    let waits = bot.flag("EnableMovement/FlyDodgeCooldown");
    let joins = bot.flag("EnableJoinDirectionsBelowCooldown");
    let own_jumps = own_jumps.into_iter().chain([None]);
    for (found, own_jumps) in found.patterns.iter_mut().zip(own_jumps) {
        let pattern = &mut found.value;
        pattern.upward = vertical.as_ref().map(|vertical| vertical.swing);
        pattern.first.upward = vertical.as_ref().and_then(|vertical| vertical.first);
        pattern.jumps = jets.or(own_jumps);
        let swings = [pattern.sideways, pattern.forward, pattern.upward];
        if waits && swings.into_iter().flatten().count() > 1 {
            found.caveats.push(if joins { JOINED } else { COOLDOWN });
        }
    }
    found
}

/// Reads the movement profiles that a bot uses, and how it tries to jump with each. They only
/// change if the bot swaps them: each in turn, or at random.
fn profiles(
    bot: &Profile,
    hitbox: &Hitbox,
    movement: &Movement,
    files: &mut Files,
    caveats: &mut Vec<&'static str>,
) -> (Read, Vec<Option<Tries>>) {
    let count = bot.number("MovementProfilesCount").round() as usize;
    let is_fresh = restarts::is_short_first(bot);
    let swaps = count > 1 && bot.flag("SwapMovementProfiles?") && !is_fresh;
    let in_order = swaps && bot.flag("CycleMovementProfiles?");
    let turns = swaps && !finishes(bot);
    let walls = walls::read(bot);
    let is_recorded = bot.text("MovementProfilesType").eq_ignore_ascii_case("TDS");
    let mut patterns = Vec::new();
    let mut tries = Vec::new();
    if bot.flag("EnableBotMovement?") {
        let slots = PROFILES.iter().skip(usize::from(is_fresh));
        let slots = slots.take(if swaps { count } else { 1 });
        for [profile, weight, has_time, min, max] in slots {
            let weight = if swaps && !in_order {
                bot.number(weight)
            } else {
                1.0
            };
            if weight > 0.0 {
                let name = bot.text(profile);
                let (mut found, own_tries) =
                    pattern(&name, weight, is_recorded, bot, hitbox, movement, files);
                let has_time = swaps && bot.flag(has_time);
                found.value.time = has_time.then(|| bot.range(min, max));
                found.value.turns = turns;
                found.value.walls = walls;
                patterns.push(found);
                tries.push(own_tries);
            }
        }
        caveats.extend(walls.map(|_| WALLS));
        if swaps {
            caveats.extend(first_profile_caveat(bot, in_order));
            caveats.extend((turns && patterns.iter().any(turns_around)).then_some(TURNS));
        }
    }
    let time = bot.range("SwapProfileTimeMin", "SwapProfileTimeMax");
    for (tries, pattern) in tries.iter_mut().zip(&patterns) {
        if let Some(tries) = tries.as_mut().filter(|_| swaps) {
            tries.swap_time = Some(pattern.value.time.unwrap_or(time));
        }
    }
    let found = Read {
        time: if turns {
            time
        } else {
            finish(time, &mut patterns)
        },
        patterns,
        in_order,
        waits: false,
        hovers: false,
        boost: None,
        freeze: None,
        worth: None,
    };
    (found, tries)
}

/// Reads one movement profile, and how a bot tries to jump with it. The times ahead and back
/// only count if the bot moves in these directions at all.
fn pattern(
    name: &str,
    weight: f64,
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
        let tries = Tries::read(&profile, movement.jump_speed);
        let crouching = crouch::read::read(&profile, bot, hitbox);
        let caveat = crouch::read::caveat(crouching);
        let found = chosen(&profile, bot, (crouching, caveat));
        (
            coupled::turn(found, &profile, &events::read::events(bot)),
            tries,
        )
    };
    let factors = found.value.sideways.map(|_| factors(bot));
    if factors == Some([0.0; 2]) {
        found.value.forward = None;
    } else {
        found.value.distance = distance::read::distance(bot);
        let stops = !is_recorded && stops_in_its_distance(&profile);
        if let Some(distance) = found.value.distance.filter(|_| !stops) {
            let speed = movement.speed * found.value.mean_speed();
            found = cross(found, distance, speed, factors);
        }
    }
    found.value.name = name.to_owned();
    found.value.weight = weight;
    (found, tries)
}
