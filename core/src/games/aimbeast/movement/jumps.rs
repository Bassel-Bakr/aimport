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

use super::SHORTEST_JUMP;
use super::read::Event;
use crate::games::aimbeast::files::Profile;
use crate::games::aimbeast::format::Value;
use crate::games::aimbeast::parts::{NamedValue, number, text};
use crate::model::profiles::{AirJumps, Held, Jetpack, Jumps, Movement, Range};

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

/// Acceleration of a fall with the gravity 1.
const GRAVITY: f64 = 980.0;

/// Largest difference between equal chances or times.
const ROUNDING: f64 = 1e-4;

/// Highest chance of several tries in one. Only a key that is never up has the chance 1.
const ALMOST_SURE: f64 = 1.0 - ROUNDING;

/// Names of an event that makes a new bot jump, wherever it is.
const ON_SPAWN: [&str; 2] = ["ON SPAWN", "JUMP (IN AIR)"];

/// Names of an event that gives a jump off the ground another speed.
const ON_JUMP: [&str; 2] = ["ON JUMP", "JUMP"];

/// Records of the events that a bot may need: what starts them, what they do, whether their
/// power is random, their chance, and their lowest and highest power.
const EVENTS: [[&str; 6]; 2] = [
    [
        "EventTrigger_1",
        "EventTriggered_1",
        "EventIsRandomized_1?",
        "EventChance_1",
        "EventPowerMin_1",
        "EventPowerMax_1",
    ],
    [
        "EventTrigger_2",
        "EventTriggered_2",
        "EventIsRandomized_2?",
        "EventChance_2",
        "EventPowerMin_2",
        "EventPowerMax_2",
    ],
];

/// Records that are 0 if a jetpack only stands for the jump key.
const NOTHING: [&str; 7] = [
    "JetpackForceMin",
    "JetpackForceMax",
    "JetpackActivationDelayAfterJumpMin",
    "JetpackActivationDelayAfterJumpMax",
    "JetpackMinFloorClearance",
    "JetpackMinCeilingClearance",
    "JetpackFallingBrakingSpeedSpin",
];

/// Reason for a bot that still holds its jump key when it lands after a jump in the air.
const LANDING: &str = "it does not jump at once when it lands with its jump key held";

/// Reason for a bot whose jetpack has to make its jumps in the air.
const NO_JETPACK: &str =
    "it loses its jetpack, because Aimbeast needs one for this many jumps in the air";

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

/// Reason for a bot that has a jetpack and also jumps by itself.
const ONLY_JETPACK: &str = "it only uses its jetpack and does not also jump by itself";

/// What lets a bot jump in the game.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Way {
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

/// Returns the records of a bot that jumps with any of its movement profiles. The jumps are
/// those of its most common one, if that has some.
pub(super) fn bot_records(
    jumps: Option<Jumps>,
    movement: &Movement,
    reasons: &mut Vec<&'static str>,
) -> Vec<NamedValue> {
    let way = Way::new(movement);
    let records = match (way, jumps) {
        (Way::Tries, _) => try_records(jumps, movement),
        (Way::Key(speed), Some(jumps)) => key_records(speed, jumps, movement.air_control),
        (Way::Jetpack(it), Some(jumps)) => jetpack_records(it, jumps, movement.air_control),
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
    let found = [
        (is_key && movement.jetpack.is_some(), NO_JETPACK),
        (is_key && way != Way::Key(movement.jump_speed), ONE_JUMP),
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
/// and only knows jumps of a single speed, so events do the rest. A bot that never lets go of
/// its key only jumps when it appears.
fn try_records(jumps: Option<Jumps>, movement: &Movement) -> Vec<NamedValue> {
    let air = movement.air_jumps;
    let speed = air.map_or(movement.jump_speed, |air| air.speed);
    let never_up = |held| held == Held::ByChance(1.0) && !movement.keeps_jumping;
    let starts = |held: &Held| (air.is_some() || never_up(*held)) && !movement.floats();
    let mut events = Vec::new();
    if let Some(held) = jumps.map(|jumps| jumps.held).filter(starts) {
        events.push((ON_SPAWN, first_chance(held), speed));
    }
    if speed != movement.jump_speed {
        events.push((ON_JUMP, 1.0, movement.jump_speed));
    }
    let mut records = event_records(&events);
    records.push(("JumpVelocity", number(speed)));
    records
}

/// Returns the chance of a bot to hold its key when it appears.
fn first_chance(held: Held) -> f64 {
    match held {
        Held::ByChance(chance) => chance,
        Held::InTurns { .. } => 1.0,
    }
}

/// Returns the records of a movement profile for its jumps.
pub(super) fn pattern_records(jumps: Jumps, movement: &Movement) -> Vec<NamedValue> {
    if Way::new(movement) != Way::Tries {
        return Vec::new();
    }
    let count = movement.air_jumps.map_or(0, |air| air.count);
    let [timer, chance] = tries(jumps, must_release(movement));
    vec![
        ("CanJump?", Value::Bool(true)),
        ("JumpTimer", number(timer)),
        ("JumpChance", number(chance)),
        ("JumpMaxCount", Value::Int(count as i32 + 1)),
    ]
}

/// Tells whether a bot must let go of its jump key before it can jump again.
fn must_release(movement: &Movement) -> bool {
    movement.air_jumps.is_some_and(|air| air.count > 0) || !movement.keeps_jumping
}

/// Returns how much of its time a bot that falls and uses its jump key is in the air. Without
/// a jetpack, a try to jump only counts after it has landed. Jumps in the air would make that
/// time a bit longer.
pub(super) fn time_in_air(jumps: Jumps, movement: &Movement) -> f64 {
    if movement.jetpack.is_some() {
        return WITH_JETPACK;
    }
    let [timer, chance] = tries(jumps, must_release(movement));
    let time = 2.0 * movement.jump_speed / (movement.gravity * GRAVITY);
    let missed = (time / timer).ceil().max(1.0) - 1.0;
    time / (timer * (missed + chance.recip()))
}

/// Returns the time between two tries to jump, and the chance of each. If that time would be
/// too short for the game, a longer one has the chance of all tries in it.
fn tries(Jumps { interval, held }: Jumps, must_release: bool) -> [f64; 2] {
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

/// Returns the records of a jetpack. A bot in the model that decides again after each
/// interval whether it is on starts by that chance in the game, and else stops
/// (docs/porting-open-questions.md, question 8). If it is on in turns, it always starts and
/// always stops, and the pauses before and after the other key also pass until it starts.
fn jetpack_records(
    jetpack: Jetpack,
    Jumps { interval, held }: Jumps,
    air_control: f64,
) -> Vec<NamedValue> {
    let longest = interval.max.max(SHORTEST_JUMP);
    let (pause, [starts, stops]) = match held {
        Held::ByChance(chance) => (Range::default(), [chance, 1.0 - chance]),
        Held::InTurns { pause } => (pause.times(2.0), [1.0; 2]),
    };
    let mut records = vec![
        ("Fly System", text("JETPACK")),
        (
            "JetpackActivationIntervalMin",
            number(interval.min + pause.min),
        ),
        ("JetpackActivationIntervalMax", number(longest + pause.max)),
        ("JetpackActivationChance", number(starts)),
        ("JetpackDeactivationChance", number(stops)),
        ("JetpackForceMin", number(jetpack.acceleration)),
        ("JetpackForceMax", number(jetpack.acceleration)),
        ("JetpackTimeToFullForce", number(0.0)),
        ("JetpackForceDurationMin", number(interval.min)),
        ("JetpackForceDurationMax", number(longest)),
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
    };
    let mut records = jetpack_records(jetpack, Jumps { interval, ..jumps }, air_control);
    records.extend([
        ("JumpVelocity", number(speed)),
        ("JetpackJumpBeforeActivation", Value::Bool(true)),
        ("JetpackAllowJumpInAir", Value::Bool(true)),
        ("JetpackActivationDelayAfterJumpMin", number(0.0)),
        ("JetpackActivationDelayAfterJumpMax", number(0.0)),
    ]);
    records.extend(event_records(&[(
        ON_SPAWN,
        first_chance(jumps.held),
        speed,
    )]));
    records
}

/// Returns the records of some events with their names, their chance and their power.
fn event_records(events: &[([&str; 2], f64, f64)]) -> Vec<NamedValue> {
    if events.is_empty() {
        return Vec::new();
    }
    let mut records = vec![
        ("EnableEvents?", Value::Bool(true)),
        ("EventsCount", number(events.len() as f64)),
    ];
    for (keys, ([trigger, effect], chance, power)) in EVENTS.iter().zip(events) {
        records.extend([
            (keys[0], text(trigger)),
            (keys[1], text(effect)),
            (keys[2], Value::Bool(false)),
            (keys[3], number(*chance)),
            (keys[4], number(*power)),
            (keys[5], number(*power)),
        ]);
    }
    records
}

/// How a movement profile lets a bot try to jump.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Tries {
    /// Time between two tries.
    timer: f64,
    /// Chance of each.
    chance: f64,
    /// How many jumps the bot has in the air until it lands.
    air_jumps: u32,
}

impl Tries {
    /// Reads the tries of a movement profile for a bot whose jumps have some speed.
    pub fn read(profile: &Profile, speed: f64) -> Option<Self> {
        (profile.flag("CanJump?") && speed > 0.0).then(|| Self {
            timer: profile.number("JumpTimer"),
            chance: profile.number("JumpChance").min(1.0),
            air_jumps: (profile.number("JumpMaxCount") as u32).saturating_sub(1),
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

    /// Returns when a bot that jumps as often holds its key.
    fn jumps(self, keeps_jumping: bool) -> Jumps {
        let [time, chance] = if self.chance == 1.0 && !self.keeps_jumping() {
            return self.turns();
        } else if self.chance == 1.0 {
            [self.timer, 1.0]
        } else if keeps_jumping {
            [self.timer / (1.0 - self.chance), self.chance]
        } else {
            self.presses()
        };
        Jumps {
            interval: Range::new(time, time),
            held: Held::ByChance(chance),
        }
    }

    /// Returns when a bot that is sure to jump after each time holds its key.
    fn turns(self) -> Jumps {
        let time = self.timer / 2.0;
        let pause = Range::default();
        Jumps {
            interval: Range::new(time, time),
            held: Held::InTurns { pause },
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

/// Reads when a bot holds its jump key with each movement profile, and adds to its movement
/// how it jumps. The events that belong to that are taken out of the list.
pub(super) fn read(
    tries: &[Option<Tries>],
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
    let jumps = tries.iter().map(|it| Some((*it)?.jumps(keeps_jumping)));
    let mut jumps: Vec<_> = jumps.collect();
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

/// Takes the first event out of a list that has some value, and returns that.
fn take<T>(events: &mut Vec<Event>, get: impl Fn(&Event) -> Option<T>) -> Option<T> {
    let mut values = events.iter().map(get).enumerate();
    let (index, value) = values.find_map(|(index, value)| Some((index, value?)))?;
    events.remove(index);
    Some(value)
}

/// Reads a jetpack that only stands for the jump key of a bot, adds to its movement how it
/// jumps, and returns when it holds the key. The event for its first decision is taken out of
/// the list.
pub(super) fn read_key(
    bot: &Profile,
    tries: &[Option<Tries>],
    events: &mut Vec<Event>,
    movement: &mut Movement,
) -> Option<Jumps> {
    let speed = movement.jump_speed;
    let is_used = speed > 0.0 && tries.iter().all(Option::is_none);
    let jumps = Rhythm::read(bot).jumps()?;
    if !(is_key(bot) && is_used) {
        return None;
    }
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
pub(super) struct Rhythm {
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
