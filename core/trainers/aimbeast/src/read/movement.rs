//! Reads how a bot moves: its `.lmp` and `.tds` movement profiles, its flight and
//! its jetpack.

use crate::common::events::write::NewEvent;
use crate::crouch::write as crouching;
use crate::file::files::Files;
use crate::file::files::Losses;
use crate::file::files::Profile;
use crate::file::format::FString;
use crate::file::format::Value;
use crate::file::presets::MOVEMENT_RECORDS;
use crate::file::schema::MOVEMENT;
use crate::file::schema::RECORDING;
use crate::flight::lost;
use crate::jump::write as jumps;
use crate::jump::write::Rhythm;
use crate::jump::write::Tries;
use crate::movement::coupled;
use crate::movement::fading;
use crate::movement::restarts;
use crate::movement::speeds;
use crate::movement::stops;
use crate::movement::timers;
use crate::movement::waiting;
use crate::reaction::write as reactions;
use crate::wall::write as walls;
use crate::write::movement::PAUSES;
use crate::write::movement::PROFILES;
use crate::write::movement::speed_ahead;
use contracts::model::Sourced;
use contracts::model::profiles::Boost;
use contracts::model::profiles::Directions;
use contracts::model::profiles::First;
use contracts::model::profiles::Flight;
use contracts::model::profiles::Freeze;
use contracts::model::profiles::Half;
use contracts::model::profiles::Held;
use contracts::model::profiles::Hitbox;
use contracts::model::profiles::Jetpack;
use contracts::model::profiles::Jumps;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Pattern;
use contracts::model::profiles::Range;
use contracts::model::profiles::Start;
use contracts::model::profiles::Swing;
use physics::distances::crossing::Sweep;

/// Share of all weights from which on that of a direction makes it the first one.
const SURE: f64 = 0.99;

/// Acceleration of bots that events move up and down.
const EVENT_ACCELERATION: f64 = 4096.0;

/// Acceleration of bots that get their whole speed at once.
const AT_ONCE: f64 = 10_000.0;

/// Most events that a bot has.
const MOST_EVENTS: usize = 5;

/// Records of a movement profile that the model has no place for.
const PATTERN_LOSSES: Losses = &[("the bot does not stop by chance yet", &["CanIdle?"])];

/// Reason for bots that look for walls.
const WALLS: &str = "it turns around shortly before a wall in Aimbeast, not at the wall";

/// Version of the game from which bots have their own factor for the way back.
const TWO_FACTORS: f64 = 1.6;

/// Reason for a bot that repeats the movement of a player.
const RECORDED: &str = "the game plays short parts of the recorded movement in a random order, so it becomes a random one with similar times";

/// Reason for a bot that always turns around when its movement profile changes.
const TURNS: &str = "it always turns around when its movement profile changes in Aimbeast, but here \
                     it takes a random direction";

/// Reason for a jetpack that is not on and off by a single chance or in turns.
const RHYTHM: &str =
    "its jetpack is on and off for as long as in Aimbeast on average, but at other times";

/// Records of a jetpack that the model has no place for.
const JETPACK_LOSSES: Losses = &[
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

/// Reason for bots that cross the distance that they keep.
const CROSSING: &str = "it turns around by the time of the way between the ends of its distance, not at these ends, and even before it has left its distance once";

/// Reason for a bot that events move up and down.
const BY_EVENTS: &str = "events move it up and down at random in Aimbeast, but here in turn";

/// Reason for a bot that flies up and down by its own times, but not in turns.
const RANDOM_FLIGHT: &str =
    "it chooses between up and down at random in Aimbeast, but here it takes both in turn";

/// Reason for a bot that does not stop at each change of its direction.
const SOME_PAUSES: &str = "it only stops at some changes of its direction in Aimbeast, but here it always does for less time";

/// Reason for a bot that waits with changes.
const COOLDOWN: &str =
    "in Aimbeast, it changes a direction a bit later if it has just changed another one";

/// Reason for a bot that brings changes forward.
const JOINED: &str = "in Aimbeast, it changes a direction at once with another one if that would come \
                      shortly after it";

/// Reason for directions that are chosen at random.
const RANDOM_DIRECTION: &str =
    "Aimbeast chooses the next direction at random, but here the directions alternate";

/// Speed at which a flying bot has its whole acceleration if that depends on the speed.
const SPEED_OF_WHOLE: f64 = 500.0;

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

/// What happens to a bot up and down, whatever its movement profile is.
struct Vertical {
    /// How fast it flies.
    flight: Flight,
    /// When it flies up and down.
    swing: Swing,
    /// In which of these directions it always begins, if in one.
    first: Option<Start>,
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
    let mut events = events(bot);
    let waits = waiting::read(&mut events);
    let can_hover = waits || movement.speed == 0.0;
    let hovers = can_hover && waiting::read_flight(&mut events);
    let waits = waits || hovers;
    let turns = crouching::read_turns(&mut events);
    speeds::read(&mut events, movement, caveats);
    let (mut found, tries) = profiles(bot, hitbox, movement, files, caveats);
    for pattern in &mut found.patterns {
        pattern.value.crouching = pattern.value.crouching.or(turns);
    }
    coupled::remove(&mut events, &found.patterns);
    let key = jumps::read_key(bot, &tries, &mut events, movement, caveats);
    let jets = key.or_else(|| jetpack(bot, movement, caveats));
    let patterns = (&found.patterns[..], found.time, found.in_order);
    let own_jumps = jumps::read(&tries, patterns, &mut events, movement, caveats);
    found.waits = waits;
    found.hovers = hovers;
    reactions::read(&mut events, &mut found.patterns);
    found.boost = timers::boost(&mut events, bot, movement);
    found.freeze = timers::freeze(&mut events, bot)
        .or_else(|| stops::read(&mut events, bot, (&found.patterns, found.time)));
    found.worth = fading::read(&mut events, bot);
    let vertical = vertical(bot, movement, &events, files, caveats);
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

/// Lets a bot fly up and down. In the game, only its target does, and its body stays below. A
/// body that floats has a share of its acceleration, and any other one walks with all of it and
/// takes every new direction.
fn fly(bot: &Profile, movement: &mut Movement, flight: Flight) {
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
fn flies_level(movement: &Movement) -> bool {
    movement.floats() && movement.air_control == 1.0 && !movement.keeps_direction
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

/// Tells whether a bot first finishes its way in one direction before it changes
/// its movement profile. Old files do not say it, and then it does not.
fn finishes(bot: &Profile) -> bool {
    matches!(bot.value("FinishDodgeBeforeSwap?"), Some(Value::Bool(true)))
}

/// Raises the own times of movement profiles if a bot first finishes its way in one direction,
/// and returns the time for all others.
fn finish(time: Range, patterns: &mut [Sourced<Pattern>]) -> Range {
    for pattern in patterns.iter_mut() {
        let way = Vec::from_iter(longer_way(&pattern.value));
        pattern.value.time = pattern.value.time.map(|time| at_least(time, &way));
    }
    let others = patterns.iter().filter(|it| it.value.time.is_none());
    let ways: Vec<_> = others.filter_map(|it| longer_way(&it.value)).collect();
    at_least(time, &ways)
}

/// Returns how long a bot goes in the direction for which it takes longer, with a movement
/// profile that moves it.
fn longer_way(pattern: &Pattern) -> Option<Range> {
    let swing = pattern.sideways.or(pattern.forward)?;
    let is_back = swing.back.mean() > swing.there.mean();
    Some(if is_back { swing.back } else { swing.there })
}

/// Returns a time that is raised to the mean of some others.
fn at_least(time: Range, ways: &[Range]) -> Range {
    let count = ways.len().max(1) as f64;
    let mean = |end: fn(&Range) -> f64| ways.iter().map(end).sum::<f64>() / count;
    Range::new(
        time.min.max(mean(|way| way.min)),
        time.max.max(mean(|way| way.max)),
    )
}

/// Returns the reason for a bot that changes its movement profile, but starts with another one
/// than its order says.
fn first_profile_caveat(bot: &Profile, in_order: bool) -> Option<&'static str> {
    match (in_order, bot.flag("RandomizeProfileOnSpawn?")) {
        (true, true) => Some("it starts with its first movement profile, not with a random one"),
        (false, false) => {
            Some("it starts with a random movement profile, not always with the first one")
        }
        _ => None,
    }
}

/// Tells whether a bot always turns around when it changes to a movement profile. One that takes
/// any direction by a chance does it in both games.
fn turns_around(pattern: &Sourced<Pattern>) -> bool {
    let mut caveats = pattern.caveats.iter();
    pattern.value.has_direction() && !caveats.any(|it| [RANDOM_DIRECTION, RECORDED].contains(it))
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
        (recorded(&profile), None)
    } else {
        let tries = Tries::read(&profile, movement.jump_speed);
        let found = chosen(&profile, bot, hitbox);
        (coupled::turn(found, &profile, &events(bot)), tries)
    };
    let factors = found.value.sideways.map(|_| factors(bot));
    if factors == Some([0.0; 2]) {
        found.value.forward = None;
    } else {
        found.value.distance = distance(bot);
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

/// Returns how far a bot moves ahead and back for each part of its way if it
/// moves sideways at the same time. Old bots have one number for both.
fn factors(bot: &Profile) -> [f64; 2] {
    let ahead = bot.number("ForwardAngleMultiplier");
    if bot.number("GameVersion") < TWO_FACTORS {
        [ahead; 2]
    } else {
        [ahead, bot.number("BackAngleMultiplier")]
    }
}

/// Returns the distance that a bot keeps, which it only looks at together with
/// the walls around it.
fn distance(bot: &Profile) -> Option<Range> {
    let keeps = bot.flag("KeepDistanceFromPlayer?") && !bot.flag("DisableWallDetection?");
    keeps.then(|| bot.range("DistanceFromPlayerMin", "DistanceFromPlayerMax"))
}

/// Returns how a bot moves through its distance with one of its movement profiles, and its own times ahead and
/// back, if it does that.
pub(crate) fn sweep(bot: &Profile, name: &str, files: &mut Files) -> Option<(Sweep, Swing)> {
    let is_recorded = bot.text("MovementProfilesType").eq_ignore_ascii_case("TDS");
    let ends = distance(bot).filter(|_| !is_recorded)?;
    let profile = files.load(&MOVEMENT, &MOVEMENT_RECORDS, name);
    let time = |direction: &str| {
        let [min, max] = ["Min", "Max"].map(|end| format!("{direction}{end}Time"));
        profile.range(&min, &max)
    };
    let swing = Swing {
        there: time("Forward"),
        back: time("Back"),
        pause: Range::default(),
    };
    let [chance, min, max] = PAUSES[1];
    let sweep = Sweep {
        ends,
        chance: profile.number(chance),
        pause: profile.range(min, max),
    };
    (!stops_in_its_distance(&profile)).then_some((sweep, swing))
}

/// Tells whether a bot that comes back to its distance stops there. It then
/// chooses to go nowhere, which never ends because it takes no time.
fn stops_in_its_distance(profile: &Profile) -> bool {
    let takes_time = |key| profile.number(key) > 0.0;
    avoids_repeating(profile)
        && !profile.flag("ForcedFB?")
        && !["ForwardMaxTime", "BackMaxTime"]
            .into_iter()
            .any(takes_time)
}

/// Tells whether a bot never takes the same direction twice in a row. The game has the switch for
/// that off if a file from before lacks it.
fn avoids_repeating(profile: &Profile) -> bool {
    let key = "AvoidRepeatingDodgeDirections";
    (profile.is_plain() || profile.value(key).is_some()) && profile.flag(key)
}

/// Tells whether a bot takes two directions in turns with a movement profile. Then their weights only
/// count for the first one.
fn takes_turns(profile: &Profile, bot: &Profile, directions: [&str; 2], axis: &str) -> bool {
    let times =
        directions.map(|name| profile.range(&format!("{name}MinTime"), &format!("{name}MaxTime")));
    profile.flag(&format!("Forced{axis}?"))
        && (avoids_repeating(profile) || turns_at_swaps(bot, axis, times))
}

/// Tells whether a bot takes the opposite direction after each time because its movement profile changes
/// at least once in it, and that asks for the opposite direction (docs/porting-followup.md, C-077).
fn turns_at_swaps(bot: &Profile, axis: &str, times: [Range; 2]) -> bool {
    let is_opposite = bot.flag(&format!("ChooseOppositeDirectionOnSwap{axis}?"));
    let used = times.iter().filter(|time| time.max > 0.0);
    let shortest = used.map(|time| time.min).fold(f64::INFINITY, f64::min);
    is_opposite && finishes(bot) && longest_swap(bot).is_some_and(|time| time <= shortest)
}

/// Returns the longest time after which a bot changes its movement profile, if it does.
fn longest_swap(bot: &Profile) -> Option<f64> {
    let count = bot.number("MovementProfilesCount").round() as usize;
    let swaps = count > 1 && bot.flag("SwapMovementProfiles?");
    let shared = bot.range("SwapProfileTimeMin", "SwapProfileTimeMax").max;
    let slots = PROFILES.iter().take(count);
    let times = slots.map(|&[_, _, has_time, min, max]| {
        if bot.flag(has_time) {
            bot.range(min, max).max
        } else {
            shared
        }
    });
    times.reduce(f64::max).filter(|_| swaps)
}

/// Lets a bot move from one end of its distance to the other and back, which it
/// does as soon as it left its distance once
/// (docs/porting-open-questions.md, question 6).
fn cross(
    mut found: Sourced<Pattern>,
    distance: Range,
    speed: f64,
    factors: Option<[f64; 2]>,
) -> Sourced<Pattern> {
    let way = distance.max - distance.min;
    if way == 0.0 || speed == 0.0 {
        return found;
    }
    let [there, back] = [0, 1].map(|end| {
        let speed = speed_ahead(speed, factors.map(|factors| factors[end]));
        let time = if speed > 0.0 { way / speed } else { 0.0 };
        Range::new(time, time)
    });
    found.value.forward = Some(Swing {
        there,
        back,
        pause: Range::default(),
    });
    found.caveat(CROSSING)
}

/// Reads a movement profile with which a bot with this body chooses its directions. Directions
/// without any time move the bot nowhere.
fn chosen(profile: &Profile, bot: &Profile, hitbox: &Hitbox) -> Sourced<Pattern> {
    let mut caveats = profile.losses(PATTERN_LOSSES);
    let has_weight = |direction: &str| profile.number(&format!("{direction}Weight")) > 0.0;
    let sure_sides = takes_turns(profile, bot, ["Left", "Right"], "LR");
    let sure_ends = takes_turns(profile, bot, ["Forward", "Back"], "FB");
    let mut swing = |there: &str, back: &str, is_sure: bool, pause: [&str; 3]| {
        let takes_both = is_sure && (has_weight(there) || has_weight(back));
        let time = |direction: &str| {
            let [min, max] = ["Min", "Max"].map(|end| format!("{direction}{end}Time"));
            let time = profile.range(&min, &max);
            let is_used = takes_both || has_weight(direction);
            if is_used { time } else { Range::default() }
        };
        let times = [time(there), time(back)];
        if times.iter().all(|time| time.max > 0.0) && !is_sure {
            caveats.push(RANDOM_DIRECTION);
        }
        if times.iter().all(|time| time.max == 0.0) {
            return None;
        }
        let [chance, min, max] = pause;
        let chance = profile.number(chance).min(1.0);
        let pause = profile.range(min, max).times(chance);
        if chance < 1.0 && pause.max > 0.0 {
            caveats.push(SOME_PAUSES);
        }
        Some(Swing {
            there: times[0],
            back: times[1],
            pause,
        })
    };
    let sideways = swing("Left", "Right", sure_sides, PAUSES[0]);
    let forward = swing("Forward", "Back", sure_ends, PAUSES[1]);
    let crouching = crouching::read(profile, bot, hitbox);
    caveats.extend(crouching::caveat(crouching));
    let weights = |directions: [&str; 2]| {
        directions.map(|direction| profile.number(&format!("{direction}Weight")).max(0.0))
    };
    let [sides, ends] = [["Left", "Right"], ["Forward", "Back"]].map(weights);
    let start = |[there, back]: [f64; 2], others: f64, is_sure: bool| {
        let all = there + back + others;
        let is_first = |weight: f64| weight > SURE * all;
        let half = match [there, back].map(is_first) {
            [true, _] => Half::There,
            [_, true] => Half::Back,
            _ => return None,
        };
        let returns = true;
        is_sure.then_some(Start { half, returns })
    };
    let first = First {
        sideways: start(sides, 0.0, sure_sides),
        forward: start(ends, sides[0] + sides[1], sure_ends),
        upward: None,
    };
    let pattern = Pattern {
        sideways,
        forward,
        first,
        crouching,
        ..Pattern::default()
    };
    profile.sourced(pattern, caveats)
}

/// Reads a movement profile that repeats what a person did. Only how long each
/// direction lasts is kept, unless that is no usable time.
fn recorded(profile: &Profile) -> Sourced<Pattern> {
    let actions = match profile.value("A_Idle_Actions") {
        Some(Value::Strs(actions)) => actions.iter().map(FString::to_string).collect(),
        _ => Vec::new(),
    };
    let starts = match profile.value("A_Idle_Times") {
        Some(Value::Floats(starts)) => starts.as_slice(),
        _ => &[],
    };
    let steps = starts.windows(2).map(|pair| f64::from(pair[1] - pair[0]));
    let is_usable = |time: f64| time > 0.0 && time.is_finite();
    let steps = steps.map(|time| if is_usable(time) { time } else { 0.0 });
    let steps: Vec<_> = actions.iter().map(String::as_str).zip(steps).collect();
    let pattern = Pattern {
        sideways: recorded_swing(&steps, ["Left", "Right"]),
        forward: recorded_swing(&steps, ["Forward", "Back"]),
        ..Pattern::default()
    };
    let mut caveats = vec![RECORDED];
    let happens = |key| matches!(profile.value(key), Some(Value::Float(chance)) if *chance > 0.0);
    if ["JumpChance", "CrouchChance", "IdleChance"]
        .into_iter()
        .any(happens)
    {
        caveats.push("the bot does not jump, crouch or stop by chance yet");
    }
    profile.sourced(pattern, caveats)
}

/// Returns how long a recorded movement goes in one of two opposite directions,
/// if it does. Steps in the same direction count as one, and the time in neither
/// is a pause after each change.
fn recorded_swing(steps: &[(&str, f64)], directions: [&str; 2]) -> Option<Swing> {
    let mut times = [Vec::new(), Vec::new()];
    let mut idle = 0.0;
    let mut last = None;
    for (action, time) in steps {
        let direction = directions.iter().position(|name| action.contains(name));
        match direction {
            None => idle += time,
            Some(direction) if last == Some(direction) => {
                if let Some(longest) = times[direction].last_mut() {
                    *longest += time;
                }
            }
            Some(direction) => times[direction].push(*time),
        }
        last = direction;
    }
    let changes = times[0].len() + times[1].len();
    let [there, back] = times.map(|times| similar(&times));
    (changes > 0).then(|| Swing {
        there,
        back,
        pause: Range::new(0.0, 2.0 * idle / changes as f64),
    })
}

/// Returns the range with the same mean and deviation as some times.
fn similar(times: &[f64]) -> Range {
    let count = times.len().max(1) as f64;
    let mean = times.iter().sum::<f64>() / count;
    let squares = times.iter().map(|time| (time - mean).powi(2)).sum::<f64>();
    let half = (3.0 * squares / count).sqrt().min(mean);
    Range::new(mean - half, mean + half)
}

/// Reads the jetpack of a bot, and returns when it uses it.
fn jetpack(
    bot: &Profile,
    movement: &mut Movement,
    caveats: &mut Vec<&'static str>,
) -> Option<Jumps> {
    if !bot.text("Fly System").eq_ignore_ascii_case("JETPACK") {
        return None;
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
    caveats.extend(bot.losses(JETPACK_LOSSES));
    if bot.number("JetpackTimeToFullForce") > 0.0 {
        caveats.push("its jetpack has its full force at once");
    }
    uses(bot, caveats)
}

/// Returns when a bot uses its jetpack, at least on average.
pub(crate) fn uses(bot: &Profile, caveats: &mut Vec<&'static str>) -> Option<Jumps> {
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

/// Reads the events of a bot.
fn events(bot: &Profile) -> Vec<Event> {
    let count = bot.number("EventsCount").round() as usize;
    let count = if bot.flag("EnableEvents?") { count } else { 0 };
    let numbers = 1..=count.min(MOST_EVENTS);
    numbers.map(|number| Event::read(bot, number)).collect()
}

/// Takes the first event out of a list that has some value, and returns that.
pub(crate) fn take<T>(events: &mut Vec<Event>, get: impl Fn(&Event) -> Option<T>) -> Option<T> {
    let mut values = events.iter().map(get).enumerate();
    let (index, value) = values.find_map(|(index, value)| Some((index, value?)))?;
    events.remove(index);
    Some(value)
}

/// Reads how a bot flies up and down: by its own times, or because one of some events moves
/// it. All others are reported.
fn vertical(
    bot: &Profile,
    movement: &Movement,
    events: &[Event],
    files: &mut Files,
    caveats: &mut Vec<&'static str>,
) -> Option<Vertical> {
    let has_times = bot.text("Fly System").eq_ignore_ascii_case("V2 (LMP)");
    let mut found = has_times.then(|| flown(bot, caveats));
    for event in events {
        let vertical = event.vertical(bot, movement);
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
            speed / SPEED_OF_WHOLE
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
        },
        swing: Swing {
            there: time("Up"),
            back: time("Down"),
            pause: if pause {
                bot.range("FlyPauseTimeMin", "FlyPauseTimeMax")
            } else {
                Range::default()
            },
        },
    }
}

/// Something that happens to a bot.
pub(crate) struct Event {
    /// What starts it.
    trigger: String,
    /// What it does.
    effect: String,
    /// Time between two decisions of a timer.
    interval: Range,
    /// Chance of each decision.
    pub chance: f64,
    /// Strength, which may be negative. Every value between both is equally
    /// likely.
    power: Range,
}

impl Event {
    /// Reads the event with a number.
    fn read(bot: &Profile, number: usize) -> Self {
        let key = |name: &str| format!("Event{name}_{number}");
        let power = bot.signed(&key("PowerMin"));
        let is_random = bot.flag(&format!("{}?", key("IsRandomized")));
        Self {
            trigger: bot.text(&key("Trigger")).to_ascii_uppercase(),
            effect: bot.text(&key("Triggered")).to_ascii_uppercase(),
            interval: bot.switched_range(
                &format!("{}?", key("RandomizeInterval")),
                &key("Interval"),
                &key("IntervalMax"),
            ),
            chance: bot.number(&key("Chance")).min(1.0),
            power: if is_random {
                Range::new(power, bot.signed(&key("PowerMax")))
            } else {
                Range::new(power, power)
            },
        }
    }

    /// Tells whether an event has these names for what starts it and what it does.
    pub fn is(&self, [trigger, effect]: [&str; 2]) -> bool {
        self.trigger == trigger && self.effect == effect
    }

    /// Tells whether this starts an event.
    pub fn starts_with(&self, trigger: &str) -> bool {
        self.trigger == trigger
    }

    /// Tells whether an event does this.
    pub fn does(&self, effect: &str) -> bool {
        self.effect == effect
    }

    /// Tells whether an event does exactly what a new one does.
    pub fn is_same(&self, other: &NewEvent) -> bool {
        let power = other.power.map(|power| Range::new(power, power));
        self.is(other.names) && self.chance == other.chance && power == Some(self.power)
    }

    /// Returns the strength of an event with these names, if that is upwards and always the same.
    pub fn power_of(&self, names: [&str; 2]) -> Option<f64> {
        let Range { min, max } = self.power;
        (self.is(names) && min == max && min > 0.0).then_some(min)
    }

    /// Returns the time from one event to the next and the power, if a timer brings the event with
    /// these names. The mean time takes the chance into account.
    pub fn timed(&self, names: [&str; 2]) -> Option<(Range, Range)> {
        let Range { min, .. } = self.interval;
        let pause = Range::new(min, 2.0 * self.interval.mean() / self.chance - min);
        (self.is(names) && self.chance > 0.0).then_some((pause, self.power))
    }

    /// Wraps a value that the event of a bot decides, with the event as its source.
    pub fn sourced<T>(&self, bot: &Profile, value: T) -> Sourced<T> {
        Sourced {
            value,
            sources: vec![format!("{}: {}, {}", bot.source, self.trigger, self.effect)],
            caveats: Vec::new(),
        }
    }

    /// Tells whether only a chance decides when the event comes, or which way it moves a bot.
    fn is_random(&self) -> bool {
        self.chance < 1.0 || self.power.min != self.power.max
    }

    /// Returns the longest way up and the longest way down.
    fn reach(&self) -> [f64; 2] {
        [self.power.max, -self.power.min].map(|power| power.max(0.0))
    }

    /// Returns how a timer moves the bot up and down, if it does.
    fn vertical(&self, bot: &Profile, movement: &Movement) -> Option<Vertical> {
        let moves = self.trigger == "TIMER" && self.chance > 0.0 && self.reach() != [0.0; 2];
        match self.effect.as_str() {
            "FLY UP/DOWN" if moves => self.way(bot),
            "JUMP (IN AIR)" if moves && movement.gravity == 0.0 => Some(self.push()),
            _ => None,
        }
    }

    /// Returns the movement of a bot that flies a way up or down at each event.
    /// The next event waits until it is done.
    fn way(&self, bot: &Profile) -> Option<Vertical> {
        let speed = bot.number("FlyMovementSpeed");
        let shortest = bot.number("MinimumDistanceThreshold");
        let [there, back] = self.reach().map(|reach| {
            let way = Range::new(shortest.min(reach), reach);
            way.times(1.0 / speed.max(1.0))
        });
        (speed > 0.0).then_some(Vertical {
            first: None,
            flight: Flight {
                up_speed: speed,
                down_speed: speed,
                up_acceleration: EVENT_ACCELERATION,
                down_acceleration: EVENT_ACCELERATION,
            },
            swing: Swing {
                there,
                back,
                pause: Range::new(0.0, self.interval.max / self.chance),
            },
        })
    }

    /// Returns the movement of a bot that gets a push up or down at each event.
    /// Nothing slows it down until the next one.
    fn push(&self) -> Vertical {
        let [up, down] = self.reach();
        let both = up > 0.0 && down > 0.0;
        let mean = |reach: f64| {
            if both {
                reach / 2.0
            } else {
                self.power.mean().abs().min(reach)
            }
        };
        let time = Range::new(self.interval.min, self.interval.max / self.chance);
        let used = |reach: f64| if reach > 0.0 { time } else { Range::default() };
        Vertical {
            first: None,
            flight: Flight {
                up_speed: mean(up),
                down_speed: mean(down),
                up_acceleration: AT_ONCE,
                down_acceleration: AT_ONCE,
            },
            swing: Swing {
                there: used(up),
                back: used(down),
                pause: Range::default(),
            },
        }
    }
}
