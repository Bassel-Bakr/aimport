//! Writes and reads how a bot jumps.
//!
//! A bot in the model holds its jump key for whole intervals of the mean length m. In the game,
//! it tries to jump after each time by a chance. These lead to as many jumps:
//!
//! | The key is held | Time | Chance |
//! |---|---|---|
//! | by a chance p, and must be released before the next jump | 3m | 3p(1 - p) |
//! | by a chance p, and the bot jumps at each landing meanwhile | m(1 - p) | p |
//! | in turns with another key | 2m, with two pauses | 1 |
//!
//! That is for a bot that keeps its movement profile. If it changes it, the model decides about the
//! key at once, or after the running interval if the profiles come in order. In the game, the bot
//! first waits for the whole time after a change, and never jumps if the next one comes before. So
//! [`tries_in`] fits the time into that of the profile, and [`keys_in`] does the opposite.
//!
//! If the jumps also stand for pushes up, [`boosts`] says when they come.

use crate::common::events::read::Event;
use crate::common::events::read::take;
use crate::common::events::write::NewEvent;
use crate::common::steering::Steering;
use crate::file::files::Losses;
use crate::file::files::Profile;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::number;
use crate::file::parts::text;
use crate::jump::boosts;
use crate::read::movement::uses;
use crate::write::movement::GRAVITY;
use crate::write::movement::SHORTEST_JUMP;
use contracts::model::Sourced;
use contracts::model::profiles::AirJumps;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Held;
use contracts::model::profiles::Jetpack;
use contracts::model::profiles::Jumps;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Pattern;
use contracts::model::profiles::Range;
use contracts::model::profiles::Stay;
use contracts::model::profiles::stay;

/// Number of jumps in the air from which on a bot never runs out of them. No known file has
/// a number between 10 and 1000.
const ENDLESS: u32 = 100;

/// Number of jumps in the air of a bot that never runs out of them, as files have it.
const ALWAYS: u32 = 1000;

/// Highest speed that stands for none.
const NO_LIMIT: f64 = 1_000_000.0;

/// Intervals of the model that one try to jump stands for if the key must be released.
const INTERVALS: f64 = 3.0;

/// Highest chance of a try to jump if the key must be released.
const MOST: f64 = 0.75;

/// Share of its time that a bot with a jetpack is taken to be in the air, because it only
/// comes down to the ground now and then.
const WITH_JETPACK: f64 = 0.95;

/// Largest difference between equal chances or times.
const ROUNDING: f64 = 1e-4;

/// How often the intervals and the chances to hold the key are found anew, because each movement
/// profile needs those of the others. They hardly change any more after a few times.
const ROUNDS: usize = 30;

/// Highest chance of several tries in one. Only a key that is never up has the chance 1.
const ALMOST_SURE: f64 = 1.0 - ROUNDING;

/// Names of an event that makes a new bot jump, wherever it is.
const ON_SPAWN: [&str; 2] = ["ON SPAWN", "JUMP (IN AIR)"];

/// Names of an event that gives a jump off the ground another speed.
const ON_JUMP: [&str; 2] = ["ON JUMP", "JUMP"];

/// Records that are 0 if a jetpack only stands for the jump key.
const NOTHING: [&str; 6] = [
    "JetpackForceMin",
    "JetpackForceMax",
    "JetpackActivationDelayAfterJumpMin",
    "JetpackActivationDelayAfterJumpMax",
    "JetpackMinCeilingClearance",
    "JetpackFallingBrakingSpeedSpin",
];

/// Records of a jetpack for the jump key that the model has no place for.
const KEY_LOSSES: Losses = &[(
    "it does not jump by itself close to the ground",
    &["JetpackMinFloorClearance"],
)];

/// Reason for a bot that still holds its jump key when it lands after a jump in the air.
const LANDING: &str = "it does not jump at once when it lands with its jump key held";

/// Reason for a bot whose jetpack has to make its jumps in the air.
const NO_JETPACK: &str =
    "it loses its jetpack, because Aimbeast needs one for this many jumps in the air";

/// Reason for a bot whose key is never up, so that only one that stands on the ground at once can
/// jump.
const NEVER: &str = "it never jumps, not even once if it stands on the ground where it appears";

/// Reason for a bot whose jetpack has to make its jumps in the air, also while it falls for the first
/// time.
const BEFORE_LANDING: &str = "it can already jump in the air before it has landed once";

/// Reason for a bot whose jetpack makes all its jumps equally fast.
const ONE_JUMP: &str = "its jumps off the ground are as fast as those in the air";

/// Reason for a bot that keeps its jetpack and loses its jumps in the air.
const NO_AIR_JUMPS: &str =
    "it does not jump in the air, because an Aimbeast bot either jumps in the air or has a jetpack";

/// Reason for a bot whose jetpack is on and off in turns, and on first.
const LATE: &str = "it waits before it uses its jetpack for the first time";

/// Reason for a bot that only jumps with the help of its jetpack.
const NO_JUMP: &str = "it does not jump off the ground before its jetpack starts";

/// Reason for a bot that does not jump equally often in the air with all its profiles.
const MOST_JUMPS: &str = "it has as many jumps in the air with each movement profile";

/// Reason for a bot that has to wait after its landing, but jumps again soon in the model.
const RARER: &str = "it jumps less often, because it only tries again some time after it lands";

/// Part of the time between two tries from which on a landing comes long before the next one.
const LONG_BEFORE: f64 = 1.0 / 3.0;

/// Times between two tries from which on a flight is so long that the wait after it hardly matters.
const LONG_FLIGHT: f64 = 3.0;

/// Reason for a bot that has a jetpack and also jumps by itself.
const ONLY_JETPACK: &str = "it only uses its jetpack and does not also jump by itself";

/// What lets a bot jump in the game.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Way {
    /// Its movement profile does, as often as there are jumps until it lands.
    Tries,
    /// A jetpack without force does, and all jumps have this speed.
    Key(f64),
    /// Its own jetpack lifts it instead.
    Jetpack(Jetpack),
}

impl Way {
    /// Returns the way for a bot that jumps.
    pub fn new(movement: &Movement) -> Self {
        let endless = movement.air_jumps.filter(|air| air.count >= ENDLESS);
        match (endless, movement.jetpack) {
            (Some(air), _) => Self::Key(air.speed),
            (None, Some(jetpack)) => Self::Jetpack(jetpack),
            (None, None) => Self::Tries,
        }
    }
}

/// Returns the records of a bot that jumps with any of its movement profiles, and adds the events
/// that it needs for that. The jumps are those of its most common one, if that has some. Its control in
/// the air is stronger by a factor.
pub(crate) fn bot_records(
    jumps: Option<Jumps>,
    bot: &Bot,
    strength: f64,
    events: &mut Vec<NewEvent>,
    reasons: &mut Vec<&'static str>,
) -> Vec<NamedValue> {
    let movement = &bot.character.movement;
    let way = Way::new(movement);
    let air_control = Steering::of_bot(bot, strength).air_control;
    let records = match (way, jumps) {
        (Way::Tries, _) => try_records(bot, events),
        (Way::Key(speed), Some(jumps)) => key_records(speed, jumps, air_control),
        (Way::Jetpack(it), Some(jumps)) => jetpack_records(it, jumps, air_control),
        (_, None) => return Vec::new(),
    };
    reasons.extend(losses(way, jumps, movement));
    records
}

/// Returns what a bot loses of its jumps or of its jetpack.
fn losses(
    way: Way,
    jumps: Option<Jumps>,
    movement: &Movement,
) -> impl Iterator<Item = &'static str> + use<> {
    let is_key = matches!(way, Way::Key(_));
    let is_jetpack = matches!(way, Way::Jetpack(_));
    let has_air_jumps = movement.air_jumps.is_some();
    let in_turns = jumps.is_some_and(|jumps| matches!(jumps.held, Held::InTurns { .. }));
    let never_up = jumps.is_some_and(|jumps| jumps.held == Held::ByChance(1.0));
    let falls = !movement.floats();
    let found = [
        (is_key && movement.jetpack.is_some(), NO_JETPACK),
        (is_key && way != Way::Key(movement.jump_speed), ONE_JUMP),
        (is_key && falls, BEFORE_LANDING),
        (
            way == Way::Tries && never_up && falls && !movement.keeps_jumping,
            NEVER,
        ),
        (
            !is_jetpack && (has_air_jumps || in_turns) && movement.keeps_jumping,
            LANDING,
        ),
        (is_jetpack && in_turns, LATE),
        (is_jetpack && has_air_jumps, NO_AIR_JUMPS),
        (is_jetpack && movement.jump_speed > 0.0, NO_JUMP),
    ];
    let found = found.into_iter();
    found.filter_map(|(is_lost, reason)| is_lost.then_some(reason))
}

/// Returns the records of a bot that jumps with its movement profile. That one first waits,
/// and only knows jumps of a single speed, so an event gives those off the ground another one. If they
/// stand for pushes up, the faster of both decides.
fn try_records(bot: &Bot, events: &mut Vec<NewEvent>) -> Vec<NamedValue> {
    let movement = &bot.character.movement;
    let boost = boosts::jumped(bot).map_or(0.0, |boost| boost.speed);
    let start = movement.jump_speed.max(boost);
    let air = movement.air_jumps;
    let speed = air.map_or(movement.jump_speed, |air| air.speed);
    if speed != start {
        events.push(jump(ON_JUMP, 1.0, start));
    }
    vec![("JumpVelocity", number(speed))]
}

/// Builds an event that makes a bot jump by this chance and with this speed.
fn jump(names: [&'static str; 2], chance: f64, speed: f64) -> NewEvent {
    NewEvent {
        names,
        chance,
        power: Some(speed),
        interval: None,
    }
}

/// Returns the chance of a bot to hold its key when it appears.
fn first_chance(held: Held) -> f64 {
    match held {
        Held::ByChance(chance) => chance,
        Held::InTurns { .. } => 1.0,
    }
}

/// Returns the records of a movement profile of a bot for its jumps.
pub(crate) fn pattern_records(pattern: &Pattern, bot: &Bot) -> Vec<NamedValue> {
    let movement = &bot.character.movement;
    let tries = tries(pattern, bot).filter(|_| Way::new(movement) == Way::Tries);
    let Some([timer, chance]) = tries else {
        return Vec::new();
    };
    let count = movement.air_jumps.map_or(0, |air| air.count);
    let timers = boosts::jumped(bot).map_or_else(
        || vec![("JumpTimer", number(timer))],
        |boost| boosts::timers(boost, timer, chance),
    );
    let mut records = vec![
        ("CanJump?", Value::Bool(true)),
        ("JumpChance", number(chance)),
        ("JumpMaxCount", Value::Int(count as i32 + 1)),
    ];
    records.extend(timers);
    records
}

/// Tells whether a bot must let go of its jump key before it can jump again.
fn must_release(movement: &Movement) -> bool {
    movement.air_jumps.is_some_and(|air| air.count > 0) || !movement.keeps_jumping
}

/// Returns how much of its time a bot that falls is in the air with a movement profile. Without
/// a jetpack, a try to jump only counts after it has landed. Jumps in the air would make that
/// time a bit longer.
pub(crate) fn time_in_air(pattern: &Pattern, bot: &Bot) -> f64 {
    let movement = &bot.character.movement;
    let Some([timer, chance]) = tries(pattern, bot) else {
        return 0.0;
    };
    if movement.jetpack.is_some() {
        return WITH_JETPACK;
    }
    let time = flight_time(movement);
    let missed = (time / timer).ceil().max(1.0) - 1.0;
    time / (timer * (missed + chance.recip()))
}

/// Returns the time from a jump off the ground to the landing.
fn flight_time(movement: &Movement) -> f64 {
    2.0 * movement.jump_speed / (movement.gravity * GRAVITY)
}

/// Says whether a bot jumps less often with a movement profile than in the model, because it lands long
/// before its next try. If it already lands before the first one, the time between them is right.
pub(crate) fn loss(pattern: &Pattern, bot: &Bot) -> Option<&'static str> {
    let movement = &bot.character.movement;
    let [timer, _] = tries(pattern, bot).filter(|_| Way::new(movement) == Way::Tries)?;
    let flight = flight_time(movement) / timer;
    let is_long_before = flight.ceil() - flight > LONG_BEFORE;
    ((1.0..LONG_FLIGHT).contains(&flight) && is_long_before).then_some(RARER)
}

/// Returns the time between two tries of a bot to jump with a movement profile, and the chance of
/// each. One that jumps at each landing does so however long it keeps the profile.
fn tries(pattern: &Pattern, bot: &Bot) -> Option<[f64; 2]> {
    let jumps = pattern.jumps?;
    let must_release = must_release(&bot.character.movement);
    let is_always = jumps.held == Held::ByChance(1.0) && !must_release;
    let stay = stay(
        &bot.patterns,
        bot.pattern_time,
        bot.patterns_in_order,
        pattern,
    );
    Some(match stay.filter(|_| !is_always) {
        Some(stay) => tries_in(stay, jumps, must_release),
        None => endless_tries(jumps, must_release),
    })
}

/// Returns the time between two tries of a bot to jump, and the chance of each, if it only keeps
/// its movement profile for some time. That is a number of whole times and a half one, so on
/// average as many tries happen until the next profile, whether that comes early or late. There
/// are at least as many as [`endless_tries`] would have, and more if the chance would be too high.
///
/// The model decides about the key after the first decision with the profile, and then after each
/// interval. Since the next profile cuts an interval short, the first one adds half a decision. It
/// only leads to a jump if the key was up with the profile before.
fn tries_in(stay: Stay, jumps: Jumps, must_release: bool) -> [f64; 2] {
    let Stay { changes, left, .. } = stay;
    let time = stay.time.mean();
    let decisions = (left / jumps.round().max(ROUNDING) + changes / 2.0).max(changes);
    let [tries, jumps] = match jumps.held {
        Held::InTurns { .. } => {
            return [(time / (decisions + 0.5)).max(SHORTEST_JUMP), 1.0];
        }
        Held::ByChance(chance) if must_release => {
            let is_up = changes * (1.0 - stay.held) + (decisions - changes) * (1.0 - chance);
            [
                (decisions / INTERVALS).max(chance * is_up / MOST),
                chance * is_up,
            ]
        }
        Held::ByChance(chance) => {
            let tries = decisions / (1.0 - chance);
            [tries, tries * chance]
        }
    };
    let most = time / SHORTEST_JUMP - 0.5;
    let tries = (tries - ROUNDING).ceil().min(most).max(1.0);
    [time / (tries + 0.5), (jumps / tries).min(ALMOST_SURE)]
}

/// Returns the time between two tries to jump, and the chance of each, for a bot that keeps its
/// movement profile. If that time would be too short for the game, a longer one has the chance of
/// all tries in it.
fn endless_tries(Jumps { interval, held }: Jumps, must_release: bool) -> [f64; 2] {
    let time = interval.mean();
    let [time, chance] = match held {
        Held::InTurns { pause } => [2.0 * (time + pause.mean()), 1.0],
        Held::ByChance(chance) if must_release => {
            [INTERVALS * time, INTERVALS * chance * (1.0 - chance)]
        }
        Held::ByChance(chance) => [time * (1.0 - chance), chance],
    };
    if time >= SHORTEST_JUMP || chance == 1.0 {
        return [time.max(SHORTEST_JUMP), chance];
    }
    let all = 1.0 - (1.0 - chance).powf(SHORTEST_JUMP / time);
    [SHORTEST_JUMP, all.min(ALMOST_SURE)]
}

/// Returns the records of a jetpack.
fn jetpack_records(jetpack: Jetpack, jumps: Jumps, air_control: f64) -> Vec<NamedValue> {
    let Rhythm {
        interval,
        duration,
        starts,
        stops,
    } = Rhythm::new(jumps);
    let mut records = vec![
        ("Fly System", text("JETPACK")),
        ("JetpackActivationIntervalMin", number(interval.min)),
        ("JetpackActivationIntervalMax", number(interval.max)),
        ("JetpackActivationChance", number(starts)),
        ("JetpackDeactivationChance", number(stops)),
        ("JetpackForceMin", number(jetpack.acceleration)),
        ("JetpackForceMax", number(jetpack.acceleration)),
        ("JetpackTimeToFullForce", number(0.0)),
        ("JetpackForceDurationMin", number(duration.min)),
        ("JetpackForceDurationMax", number(duration.max)),
        ("JetpackMaxSpeed", number(jetpack.speed)),
        ("JetpackRandomizeForce", Value::Bool(false)),
    ];
    if jetpack.air_control != air_control {
        records.extend([
            ("JetpackOverrideAirControl", Value::Bool(true)),
            ("JetpackAirControl", number(jetpack.air_control)),
        ]);
    }
    records
}

/// Returns the records of a jetpack without force that stands for the jump key. The bot
/// jumps each time it starts, and the key is held for as long as it is on.
fn key_records(speed: f64, jumps: Jumps, air_control: f64) -> Vec<NamedValue> {
    let [min, max] = [jumps.interval.min, jumps.interval.max].map(|it| it.max(SHORTEST_JUMP));
    let interval = Range::new(min, max);
    let jetpack = Jetpack {
        acceleration: 0.0,
        speed: NO_LIMIT,
        air_control,
        delay: 0.0,
    };
    let mut records = jetpack_records(jetpack, Jumps { interval, ..jumps }, air_control);
    records.extend([
        ("JumpVelocity", number(speed)),
        ("JetpackJumpBeforeActivation", Value::Bool(true)),
        ("JetpackAllowJumpInAir", Value::Bool(true)),
        ("JetpackActivationDelayAfterJumpMin", number(0.0)),
        ("JetpackActivationDelayAfterJumpMax", number(0.0)),
    ]);
    records
}

/// How a movement profile lets a bot try to jump.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Tries {
    /// Time between two tries.
    timer: f64,
    /// Chance of each.
    chance: f64,
    /// How many jumps the bot has in the air until it lands.
    air_jumps: u32,
    /// Time until the bot swaps its movement profile, if it does. Then the first try needs the
    /// whole time again.
    pub swap_time: Option<Range>,
}

impl Tries {
    /// Reads the tries of a movement profile for a bot whose jumps have some speed. If it has another
    /// time for those in the air, that one counts for a bot that has some.
    pub fn read(profile: &Profile, speed: f64) -> Option<Self> {
        let air_jumps = (profile.number("JumpMaxCount") as u32).saturating_sub(1);
        let has_two = profile.number("GameVersion") >= boosts::TWO_TIMERS - ROUNDING;
        let timer = if has_two && air_jumps > 0 {
            profile.range("InAirJumpTimer", "InAirJumpTimerMax").mean()
        } else {
            profile.number("JumpTimer")
        };
        (profile.flag("CanJump?") && speed > 0.0).then(|| Self {
            timer,
            chance: profile.number("JumpChance").min(1.0),
            air_jumps,
            swap_time: None,
        })
    }

    /// Tells whether there is no shorter time between two tries.
    fn is_shortest(self) -> bool {
        self.timer <= SHORTEST_JUMP + ROUNDING
    }

    /// Tells whether only a bot that jumps at each landing can have this chance. In the
    /// shortest time, only a key that is never up is sure to make it jump, and in a longer one
    /// only a key that is held in turns.
    fn keeps_jumping(self) -> bool {
        self.air_jumps == 0 && self.chance > MOST && self.is_shortest() == (self.chance == 1.0)
    }

    /// Returns when a bot that jumps as often holds its key, if it keeps its movement profile like
    /// this or for good.
    fn jumps(self, keeps_jumping: bool, stay: Option<Stay>) -> Jumps {
        let is_always = self.chance == 1.0 && self.keeps_jumping();
        let [time, chance] = if self.chance == 1.0 {
            [self.timer, 1.0]
        } else if keeps_jumping {
            [self.timer / (1.0 - self.chance), self.chance]
        } else {
            self.presses()
        };
        let stay = stay.zip(self.swap_time).filter(|_| !is_always);
        let [time, chance] = stay.map_or([time, chance], |(stay, swap_time)| {
            let part = whole_times(swap_time, self.timer) * self.timer / swap_time.mean();
            keys_in(stay, time / part, chance, keeps_jumping)
        });
        let (time, held) = if chance == 1.0 && !is_always {
            let pause = Range::default();
            (time / 2.0, Held::InTurns { pause })
        } else {
            (time, Held::ByChance(chance))
        };
        Jumps {
            interval: Range::new(time, time),
            held,
        }
    }

    /// Returns the interval and the chance of a bot that must release its key before it jumps
    /// again. A chance and its opposite lead to the same jumps, and this is the lower one.
    fn presses(self) -> [f64; 2] {
        if self.chance <= MOST {
            let root = (1.0 - self.chance / MOST).sqrt();
            [self.timer / INTERVALS, 0.5 * (1.0 - root)]
        } else if self.is_shortest() {
            let tries = (1.0 - self.chance).ln() / (1.0 - MOST).ln();
            [self.timer / tries / INTERVALS, 0.5]
        } else {
            [self.timer / (4.0 * self.chance), 0.5]
        }
    }
}

/// Returns the interval and the chance to hold the key of a bot that only keeps its movement profile
/// for some time, from those that lead to as many jumps if it keeps it for good. This is the way
/// back of [`tries_in`]. Each change of the profile has a decision, even if that is too many.
fn keys_in(stay: Stay, endless: f64, chance: f64, keeps_jumping: bool) -> [f64; 2] {
    let time = stay.time.mean();
    let decisions = time / endless;
    if !decisions.is_normal() {
        return [0.0; 2];
    }
    let most = decisions.max(stay.changes);
    let chance = if chance == 1.0 {
        1.0
    } else if keeps_jumping {
        let jumps = decisions * chance / (1.0 - chance);
        jumps / (jumps + most)
    } else {
        chance_in(stay, most, decisions * chance * (1.0 - chance))
    };
    [stay.left / (most - stay.changes / 2.0), chance]
}

/// Returns the chance to hold the key by which a bot that must release it jumps this often with this
/// many decisions, while it keeps its movement profile. Before the first one, its key is up unless the
/// profile before holds it, and later by the opposite of the chance. Of two chances that lead to the
/// same jumps, this is the lower one.
fn chance_in(Stay { changes, held, .. }: Stay, decisions: f64, jumps: f64) -> f64 {
    let later = decisions - changes;
    let most = changes * (1.0 - held) + later;
    let root = (most * most - 4.0 * later * jumps).max(0.0).sqrt();
    2.0 * jumps / (most + root)
}

/// Returns how many whole times fit into one from a range on average.
fn whole_times(range: Range, time: f64) -> f64 {
    let sum = |end: f64| {
        let count = (end / time).floor();
        count * (end - time * (count + 1.0) / 2.0)
    };
    if range.max - range.min > ROUNDING {
        (sum(range.max) - sum(range.min)) / (range.max - range.min)
    } else {
        (range.max / time).floor()
    }
}

/// Returns when a bot holds its jump key with each of its movement profiles, of which those without
/// an own time have the usual one. It takes them in their order or at random.
fn held_keys(
    tries: &[Option<Tries>],
    (patterns, usual, in_order): (&[Sourced<Pattern>], Range, bool),
    keeps_jumping: bool,
) -> Vec<Option<Jumps>> {
    let mut patterns = patterns.to_vec();
    for _ in 0..ROUNDS {
        let jumps = tries.iter().zip(&patterns).map(|(tries, pattern)| {
            let stay = stay(&patterns, usual, in_order, &pattern.value);
            let jumps = (*tries)?.jumps(keeps_jumping, stay);
            Some(damped(jumps, pattern.value.jumps))
        });
        let jumps: Vec<_> = jumps.collect();
        for (pattern, jumps) in patterns.iter_mut().zip(jumps) {
            pattern.value.jumps = jumps;
        }
    }
    let jumps = patterns.into_iter().map(|pattern| pattern.value.jumps);
    jumps.collect()
}

/// Returns how a bot jumps with an interval between the new and the last one. Without that, the
/// intervals of profiles in order would swing, because a longer one shortens the next one.
fn damped(jumps: Jumps, last: Option<Jumps>) -> Jumps {
    let last = last.map_or(jumps.interval, |last| last.interval);
    let time = (jumps.interval.mean() + last.mean()) / 2.0;
    Jumps {
        interval: Range::new(time, time),
        ..jumps
    }
}

/// Reads when a bot holds its jump key with each movement profile, and adds to its movement
/// how it jumps. The events that belong to that are taken out of the list. The movement profiles
/// come with the time of those without an own one, and whether they follow each other in their order.
pub(crate) fn read(
    tries: &[Option<Tries>],
    patterns: (&[Sourced<Pattern>], Range, bool),
    events: &mut Vec<Event>,
    movement: &mut Movement,
    caveats: &mut Vec<&'static str>,
) -> Vec<Option<Jumps>> {
    let used = || tries.iter().flatten();
    let Some(most) = used().map(|tries| tries.air_jumps).max() else {
        return vec![None; tries.len()];
    };
    if movement.jetpack.is_some() {
        caveats.push(ONLY_JETPACK);
        return vec![None; tries.len()];
    }
    if used().any(|tries| tries.air_jumps != most) {
        caveats.push(MOST_JUMPS);
    }
    let speed = movement.jump_speed;
    movement.air_jumps = (most > 0).then_some(AirJumps { count: most, speed });
    movement.keeps_jumping = most == 0 && used().any(|tries| tries.keeps_jumping());
    let off_ground = |event: &Event| event.power_of(ON_JUMP).filter(|_| event.chance == 1.0);
    if let Some(power) = take(events, off_ground) {
        movement.jump_speed = power;
    }
    let keeps_jumping = movement.keeps_jumping;
    let mut jumps = held_keys(tries, patterns, keeps_jumping);
    if !keeps_jumping {
        read_start(&mut jumps, events, speed, most > 0);
    }
    for jumps in &mut jumps {
        *jumps = jumps.filter(|jumps| jumps.held != Held::ByChance(0.0));
    }
    jumps
}

/// Takes the event for the first decision of a bot out of a list, and gives its chance to the
/// movement profiles that have that one or its opposite. A bot that cannot jump in the air
/// only has such an event if it never lets go of its key.
fn read_start(
    jumps: &mut [Option<Jumps>],
    events: &mut Vec<Event>,
    speed: f64,
    has_air_jumps: bool,
) {
    let fits = |jumps: &Jumps, chance: f64| match jumps.held {
        Held::InTurns { .. } => has_air_jumps && chance == 1.0,
        Held::ByChance(own) => {
            let mut chances = [chance, 1.0 - chance].into_iter();
            let is_same = chances.any(|chance| (chance - own).abs() < ROUNDING);
            is_same && (has_air_jumps || chance == 1.0)
        }
    };
    let start = |event: &Event| {
        let is_start = event.power_of(ON_SPAWN) == Some(speed);
        let is_used = is_start && jumps.iter().flatten().any(|it| fits(it, event.chance));
        is_used.then_some(event.chance)
    };
    let Some(chance) = take(events, start) else {
        return;
    };
    for jumps in jumps.iter_mut().flatten() {
        if matches!(jumps.held, Held::ByChance(_)) && fits(jumps, chance) {
            jumps.held = Held::ByChance(chance);
        }
    }
}

/// Reads a jetpack that only stands for the jump key of a bot, adds to its movement how it
/// jumps, and returns when it holds the key. The event for its first decision is taken out of
/// the list. Such a bot may also jump by itself close to the ground, which is lost.
pub(crate) fn read_key(
    bot: &Profile,
    tries: &[Option<Tries>],
    events: &mut Vec<Event>,
    movement: &mut Movement,
    caveats: &mut Vec<&'static str>,
) -> Option<Jumps> {
    let speed = movement.jump_speed;
    let is_used = speed > 0.0 && tries.iter().all(Option::is_none);
    if !(is_key(bot) && is_used) {
        return None;
    }
    let jumps = uses(bot, caveats)?;
    caveats.extend(bot.losses(KEY_LOSSES));
    let count = ALWAYS;
    movement.air_jumps = Some(AirJumps { count, speed });
    let chance = first_chance(jumps.held);
    take(events, |event| {
        let is_start = event.power_of(ON_SPAWN) == Some(speed) && event.chance == chance;
        is_start.then_some(())
    });
    Some(jumps)
}

/// When a jetpack is on and off.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rhythm {
    /// Time until it may start.
    pub interval: Range,
    /// Time until it may stop.
    pub duration: Range,
    /// Chance to start after each time.
    pub starts: f64,
    /// Chance to stop after each time.
    pub stops: f64,
}

impl Rhythm {
    /// Does what a bot does with its jump key. One in the model that decides again after each
    /// interval whether its jetpack is on starts by that chance in the game, and else stops
    /// (docs/porting-open-questions.md, question 8). If it is on in turns, it always starts and
    /// always stops, and the pauses before and after the other key also pass until it starts.
    pub fn new(Jumps { interval, held }: Jumps) -> Self {
        let duration = Range {
            max: interval.max.max(SHORTEST_JUMP),
            ..interval
        };
        let (pause, [starts, stops]) = match held {
            Held::ByChance(chance) => (Range::default(), [chance, 1.0 - chance]),
            Held::InTurns { pause } => (pause.times(2.0), [1.0; 2]),
        };
        Self {
            interval: Range {
                min: duration.min + pause.min,
                max: duration.max + pause.max,
            },
            duration,
            starts,
            stops,
        }
    }

    /// Reads the times and the chances of a bot.
    pub fn read(bot: &Profile) -> Self {
        Self {
            interval: bot.switched_range(
                "JetpackRandomizeActivationInterval",
                "JetpackActivationIntervalMin",
                "JetpackActivationIntervalMax",
            ),
            duration: bot.range("JetpackForceDurationMin", "JetpackForceDurationMax"),
            starts: bot.number("JetpackActivationChance").min(1.0),
            stops: bot.number("JetpackDeactivationChance").min(1.0),
        }
    }

    /// Returns when a bot in the model holds its key to have the same rhythm, if it can: by a
    /// chance, or in turns if the jetpack is not off for a shorter time than on.
    pub fn jumps(self) -> Option<Jumps> {
        let Self {
            interval, duration, ..
        } = self;
        let is_same = interval == duration;
        let pauses = [interval.min - duration.min, interval.max - duration.max];
        let held = if [self.starts, self.stops] == [1.0; 2] {
            let [min, max] = pauses.map(|time| time / 2.0);
            let pause = Range::new(min, max);
            (pause.min >= 0.0).then_some(Held::InTurns { pause })
        } else {
            let is_single = (self.starts + self.stops - 1.0).abs() < ROUNDING;
            (is_same && is_single && self.starts > 0.0).then_some(Held::ByChance(self.starts))
        };
        held.map(|held| Jumps {
            interval: duration,
            held,
        })
    }
}

/// Tells whether a bot has a jetpack that does nothing but let it jump whenever it starts.
fn is_key(bot: &Profile) -> bool {
    let others = [
        "JetpackForceActivateWhenGrounded",
        "JetpackOverrideAirControl",
    ];
    bot.text("Fly System").eq_ignore_ascii_case("JETPACK")
        && bot.flag("JetpackJumpBeforeActivation")
        && bot.flag("JetpackAllowJumpInAir")
        && !others.iter().any(|key| bot.flag(key))
        && NOTHING.iter().all(|key| bot.number(key) == 0.0)
        && bot.number("JetpackMaxSpeed") >= NO_LIMIT
}
