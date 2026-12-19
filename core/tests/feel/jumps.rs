//! Counts how often a target jumps with the timers of each game. It goes through the times for which
//! a bot keeps its patterns, and takes the numbers as the files have them, so it does not depend on
//! how the converter chooses them.

use aimport_core::games::aimbeast::format::{SaveObject, Value};
use aimport_core::games::aimbeast::schema::{BOT, Class, MOVEMENT};
use aimport_core::games::{FileName, FindFile};
use aimport_core::model::profiles::{Bot, Held, Jumps, Range};

use crate::parse_save;

/// How many times a bot takes a pattern until its jumps are counted.
const STAYS: usize = 20_000;

/// Seconds after which a bot goes on with its only pattern.
const ALONE: f64 = 1.0;

/// Shortest time in seconds in which a game notices a key, which is about a frame.
const FRAME: f64 = 0.005;

/// First version of a movement profile with another time for the jumps in the air.
const TWO_TIMERS: f64 = 2.199;

/// Number of jumps in the air from which on a jetpack makes them.
const ENDLESS: u32 = 100;

/// Acceleration of a fall with the gravity 1.
const GRAVITY: f64 = 980.0;

/// Numbers that look random and are the same in each run.
struct Random(u64);

impl Random {
    /// Returns a number from a range.
    fn pick(&mut self, range: Range) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        let part = (self.0 >> 11) as f64 / (1_u64 << 53) as f64;
        range.min + part * (range.max - range.min)
    }
}

/// What a bot does while it keeps a pattern.
struct Stay<T> {
    /// Name of the pattern.
    name: String,
    /// How often the bot takes it compared to the others.
    weight: f64,
    /// For how long it keeps it.
    time: Range,
    /// When it jumps.
    rule: T,
}

/// How KovaaKs presses the jump key. It decides at each change of the pattern and after each
/// interval (`FUN_1411d5eb0` and `FUN_1411d0b30`).
struct Key {
    /// Time until it decides again.
    interval: Range,
    /// Jumps for each decision, if the key is up before.
    jumps: f64,
    /// Chance that the key is up before a decision that does not follow a change.
    is_up: f64,
    /// Chance that the key is down at the end.
    is_down: f64,
    /// Whether the bot only jumps if the key was up before.
    must_release: bool,
}

/// How Aimbeast tries to jump. It first waits for the whole time after each change of the movement
/// profile (`JumpATimer` in `InitLMP`).
struct Tries {
    /// Time until each try.
    timer: f64,
    /// Chance of each.
    chance: f64,
}

/// Returns how often a bot jumps in each minute, with the time until it lands. The files are those
/// of an Aimbeast scenario, and without them it is one of KovaaKs. Jumps by a jetpack do not count.
pub fn per_minute(name: &str, bot: &Bot, files: Option<FindFile>) -> f64 {
    let movement = &bot.character.movement;
    let in_air = movement.air_jumps.map_or(0, |air| air.count);
    if movement.floats() || movement.jetpack.is_some() || in_air >= ENDLESS {
        return 0.0;
    }
    let rate = match files {
        Some(files) => with_timers(name, files),
        None => with_key(bot),
    };
    let flight = if in_air > 0 {
        0.0
    } else {
        2.0 * movement.jump_speed / (movement.gravity * GRAVITY)
    };
    60.0 / (flight + rate.recip())
}

/// Returns the speed with which a bot pushes itself up from the ground, or 0 if it does not. In the
/// files of an Aimbeast scenario, that is an event with a timer or a leap. The same event only lets a
/// bot that floats fly up and down.
pub fn push_speed(name: &str, bot: &Bot, files: Option<FindFile>) -> f64 {
    if bot.character.movement.floats() {
        return 0.0;
    }
    let Some(files) = files else {
        return bot.boost.as_ref().map_or(0.0, |boost| boost.value.speed);
    };
    let file = FileName::new(name, BOT.extension).and_then(|name| files(&name));
    let Some(bot) = file.map(|file| parse_save(&BOT, &file)) else {
        return 0.0;
    };
    let is_on = number(&bot, "EnableEvents?") > 0.0;
    let events = if is_on {
        number(&bot, "EventsCount")
    } else {
        0.0
    };
    let names = ["EventTrigger", "EventTriggered"];
    let pushes = (1..=events as usize).filter(|slot| {
        let words = names.map(|name| text(&bot, &format!("{name}_{slot}")));
        let is_jump = |word: &String| ["JUMP", "JUMP (IN AIR)"].contains(&&**word);
        words[0].as_deref() == Some("TIMER") && words[1].as_ref().is_some_and(is_jump)
    });
    let speeds = pushes.map(|slot| number(&bot, &format!("EventPowerMax_{slot}")));
    let leap = if number(&bot, "EnableLeap?") > 0.0 {
        number(&bot, "Leap Z Boost Max")
    } else {
        0.0
    };
    speeds.fold(leap, f64::max)
}

/// Returns how often a KovaaKs bot presses its jump key so that it jumps.
fn with_key(bot: &Bot) -> f64 {
    let movement = &bot.character.movement;
    let must_release = movement.air_jumps.is_some() || !movement.keeps_jumping;
    let stays = bot.patterns.iter().map(|pattern| &pattern.value);
    let stays = stays.map(|pattern| Stay {
        name: pattern.name.clone(),
        weight: pattern.weight,
        time: pattern.time.unwrap_or(bot.pattern_time),
        rule: key(pattern.jumps, must_release),
    });
    let [mut due, mut is_down] = [0.0; 2];
    count(
        stays.collect(),
        bot.patterns_in_order,
        |key: &Key, time, is_new, random| {
            let mut jumps = 0.0;
            if is_new {
                due = random.pick(key.interval).max(FRAME);
                let is_up = if key.must_release { 1.0 - is_down } else { 1.0 };
                jumps += key.jumps * is_up;
                is_down = key.is_down;
            }
            while due < time {
                due += random.pick(key.interval).max(FRAME);
                jumps += key.jumps * key.is_up;
            }
            due -= time;
            jumps
        },
    )
}

/// Returns how KovaaKs presses the key of a bot with these jumps. With the key for crouching in
/// turns, a decision stands for a whole round.
fn key(jumps: Option<Jumps>, must_release: bool) -> Key {
    let (interval, held) = jumps.map_or((Range::default(), Held::ByChance(0.0)), |it| {
        (it.interval, it.held)
    });
    match held {
        Held::InTurns { pause } => Key {
            interval: Range::new(interval.min + pause.min, interval.max + pause.max).times(2.0),
            jumps: 1.0,
            is_up: 1.0,
            is_down: 0.5,
            must_release: true,
        },
        Held::ByChance(chance) if must_release => Key {
            interval,
            jumps: chance,
            is_up: 1.0 - chance,
            is_down: chance,
            must_release,
        },
        Held::ByChance(chance) => Key {
            interval,
            jumps: chance / (1.0 - chance),
            is_up: 1.0,
            is_down: chance,
            must_release,
        },
    }
}

/// Returns how often a try of an Aimbeast bot to jump works. If it has another time for those in the
/// air, that one counts, because the time on the ground is then that of its pushes up.
fn with_timers(name: &str, files: FindFile) -> f64 {
    let load = |name: &str, class: &Class| {
        let file = files(&FileName::new(name, class.extension)?)?;
        Some(parse_save(class, &file))
    };
    let Some(bot) = load(name, &BOT) else {
        return 0.0;
    };
    let swaps = number(&bot, "SwapMovementProfiles?") > 0.0;
    let profiles = number(&bot, "MovementProfilesCount") as usize;
    let profiles = 1..=if swaps { profiles } else { 1 };
    let stays = profiles.map(|place| {
        let own = |ending: &str| format!("MovementProfile{place:02}{ending}");
        let is_own = number(&bot, &own("OverrideSwapTime")) > 0.0;
        let times = if is_own {
            [own("SwapTimeMin"), own("SwapTimeMax")]
        } else {
            ["Min", "Max"].map(|end| format!("SwapProfileTime{end}"))
        };
        let [min, max] = times.map(|time| number(&bot, &time));
        let name = text(&bot, &own("")).unwrap_or_default();
        let rule = load(&name, &MOVEMENT).filter(|it| number(it, "CanJump?") > 0.0);
        let number_of = |key| rule.as_ref().map_or(0.0, |rule| number(rule, key));
        let timer = if number_of("GameVersion") >= TWO_TIMERS {
            "InAirJumpTimer"
        } else {
            "JumpTimer"
        };
        Stay {
            weight: number(&bot, &format!("MovementProfileWeight{place:02}")),
            time: Range::new(min, max),
            rule: Tries {
                timer: number_of(timer).max(FRAME),
                chance: number_of("JumpChance").min(1.0),
            },
            name,
        }
    });
    let in_order = number(&bot, "CycleMovementProfiles?") > 0.0;
    let mut due = None;
    count(stays.collect(), in_order, |tries: &Tries, time, _, _| {
        let mut left = due.filter(|_| !swaps).unwrap_or(tries.timer);
        let mut jumps = 0.0;
        while left < time {
            left += tries.timer;
            jumps += tries.chance;
        }
        due = Some(left - time);
        jumps
    })
}

/// Lets a bot take its patterns again and again, and returns its jumps in each second. The function
/// returns those for a rule and a time, and is told whether the bot has changed its pattern.
fn count<T>(
    mut stays: Vec<Stay<T>>,
    in_order: bool,
    mut jumps: impl FnMut(&T, f64, bool, &mut Random) -> f64,
) -> f64 {
    if let [only] = &mut stays[..] {
        only.time = Range::new(ALONE, ALONE);
    }
    let weights = Range::new(0.0, stays.iter().map(|stay| stay.weight).sum());
    let mut random = Random(1);
    let mut last: Option<usize> = None;
    let [mut all, mut seconds] = [0.0; 2];
    for _ in 0..STAYS {
        let mut place = random.pick(weights);
        let by_weight = stays.iter().position(|stay| {
            place -= stay.weight;
            place < 0.0
        });
        let next = last
            .filter(|_| in_order)
            .map(|last| (last + 1) % stays.len());
        let next = next.or(by_weight).unwrap_or_default();
        let Some(stay) = stays.get(next) else {
            return 0.0;
        };
        let is_new = last.is_none_or(|last| stays[last].name != stay.name);
        let time = random.pick(stay.time).max(FRAME);
        all += jumps(&stay.rule, time, is_new, &mut random);
        seconds += time;
        last = Some(next);
    }
    all / seconds
}

/// Returns the number in a record of a file, which is 1 for one that is on.
fn number(object: &SaveObject, key: &str) -> f64 {
    match value(object, key) {
        Some(Value::Float(number)) => f64::from(*number),
        Some(Value::Int(number)) => f64::from(*number),
        Some(Value::Bool(is_on)) => f64::from(*is_on),
        _ => 0.0,
    }
}

/// Returns the text in a record of a file.
fn text(object: &SaveObject, key: &str) -> Option<String> {
    match value(object, key) {
        Some(Value::Str(text)) => Some(text.to_string()),
        _ => None,
    }
}

/// Returns what a record of a file has.
fn value<'a>(object: &'a SaveObject, key: &str) -> Option<&'a Value> {
    let mut records = object.records.iter();
    let record = records.find(|record| record.name.to_string() == key)?;
    Some(&record.value)
}
