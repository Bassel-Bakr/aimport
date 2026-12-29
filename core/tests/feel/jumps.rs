//! Counts how often a target jumps with the timers of each game. It goes through the times for which
//! a bot keeps its patterns, and takes the numbers as the files have them, so it does not depend on
//! how the converter chooses them.

use crate::{common, parse_save};
use aimbeast::AIMBEAST;
use aimbeast::file::format::{SaveObject, Value};
use aimbeast::file::schema::{BOT, Class, MOVEMENT};
use contracts::Effort;
use contracts::scenario::Scenario;
use contracts::scenario::profiles::{Boost, Bot, Held, Jumps, Movement, Range};
use contracts::trainer::{FileName, FindFile, Trainer, find_nothing};
use convert::{convert, find};
use physics::falls::Fall;

/// How many times a bot takes a pattern until its jumps are counted.
const STAYS: usize = 20_000;

/// Seconds for which a bot that never changes its pattern is watched, or one that keeps it for longer than that.
const ALONE: f64 = 20_000.0;

/// Shortest time in seconds in which a game notices a key, which is about a frame.
const FRAME: f64 = 0.005;

/// Seconds by which two timers that end together may differ after many rounds, because the computer rounds each sum.
const SAME: f64 = 1e-6;

/// First version of a movement profile with another time for the jumps in the air.
const TWO_TIMERS: f64 = 2.199;

/// Number of jumps in the air from which on a jetpack makes them.
const ENDLESS: u32 = 100;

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

    /// Tells whether something with a chance happens.
    fn happens(&mut self, chance: f64) -> bool {
        self.pick(Range::new(0.0, 1.0)) < chance
    }
}

/// What a bot does while it keeps a pattern.
struct Stay<T> {
    /// Name of the pattern.
    name: String,
    /// How often the bot takes it compared to the others.
    weight: f64,
    /// For how long it keeps it, or none for ever.
    time: Option<Range>,
    /// When it jumps.
    rule: T,
}

/// The flights of a bot.
struct Flights<'a> {
    /// How it moves.
    movement: &'a Movement,
    /// When the current one began.
    since: f64,
    /// The current one.
    fall: Fall,
    /// How often the bot has jumped.
    count: f64,
}

impl<'a> Flights<'a> {
    /// Returns those of a bot that stands, if it can fall.
    fn new(movement: &'a Movement) -> Option<Self> {
        let fall = Fall::new(movement, 0.0, 0.0)?;
        Some(Self {
            movement,
            since: 0.0,
            fall,
            count: 0.0,
        })
    }

    /// Returns when it lands.
    fn lands(&self) -> f64 {
        self.since + self.fall.time()
    }

    /// Gives the bot a speed up, wherever it is.
    fn throw(&mut self, now: f64, speed: f64) {
        let height = self.fall.height_after(now - self.since).max(0.0);
        (self.since, self.fall.height, self.fall.speed) = (now, height, speed);
    }

    /// Lets the bot jump, with another speed in the air than from the ground.
    fn jump(&mut self, now: f64, random: &mut Random) {
        let in_air = self.movement.air_jumps.filter(|_| self.lands() > now);
        let speed = in_air.map_or_else(
            || random.pick(self.movement.jump_speed),
            |jumps| jumps.speed,
        );
        self.throw(now, speed);
        self.count += 1.0;
    }
}

/// How a KovaaKs bot holds its jump key. It decides after each interval (`FUN_1411d0b30`), also in the air, and at
/// each change of the pattern (`FUN_1411d5eb0`) unless the patterns come in order: `FUN_1411d8060`
/// then has stored the new one before, so the game sees no change.
struct Hand {
    /// When it decides again.
    due: f64,
    /// Whether it holds the key.
    is_held: bool,
    /// Whether it jumped since the key was up on the ground (`+0xd9c`), which only counts there.
    is_used: bool,
    /// Whether it jumped since the key was up (`+0xd9d`), which only counts in the air.
    is_locked: bool,
    /// How many jumps in the air are left (`+0xdb8`).
    left: u32,
    /// Whether the jump key had the last turn, if it takes turns with another one.
    had_turn: bool,
    /// Whether it makes the pause between two keys.
    is_pausing: bool,
}

impl Hand {
    /// Decides about the key, and returns for how long.
    fn decide(&mut self, jumps: Option<Jumps>, random: &mut Random) -> f64 {
        let (interval, held) = jumps.map_or((Range::default(), Held::ByChance(0.0)), |it| {
            (it.interval, it.held)
        });
        let pause = match held {
            Held::ByChance(chance) => {
                self.is_held = random.happens(chance);
                return random.pick(interval);
            }
            Held::InTurns { pause } => pause,
        };
        self.is_pausing = !self.is_pausing && pause.max > 0.0;
        if self.is_pausing {
            self.is_held = false;
            return random.pick(pause);
        }
        self.had_turn = !self.had_turn;
        self.is_held = self.had_turn;
        random.pick(interval)
    }

    /// Keeps the key as it is for a time, in which the bot jumps as soon as `FUN_14120cfc0` lets it.
    fn keep(&mut self, [start, end]: [f64; 2], flights: &mut Flights, random: &mut Random) {
        let movement = flights.movement;
        let most = movement.air_jumps.map_or(0, |jumps| jumps.count);
        if !self.is_held {
            self.is_locked = false;
            self.is_used &= flights.lands() >= end;
        }
        let mut now = start;
        while self.is_held && now < end {
            let stands = flights.lands() <= now;
            let can_jump = if stands {
                !self.is_used
            } else {
                self.left > 0 && !self.is_locked
            };
            if can_jump {
                self.left = if stands { most } else { self.left - 1 };
                flights.jump(now, random);
                (self.is_used, self.is_locked) = (!movement.keeps_jumping, true);
            } else {
                now = if stands { end } else { flights.lands() };
            }
        }
    }
}

/// How Aimbeast tries to jump. It first waits for the whole time after each change of the movement
/// profile (`JumpATimer` in `InitLMP`). The time goes on in the air, where a try does nothing without a jump that is left, or if the
/// bot has not jumped itself (`AB_M_BOT.txt`, offsets 24791 to 25141 and 85732 to 86070).
struct Tries {
    /// Times until each try on the ground and in the air, of which one of 0 never ends.
    timers: [Range; 2],
    /// Chance of each.
    chance: f64,
    /// How many jumps the bot has until it lands.
    most: u32,
    /// Whether each landing starts the time anew.
    restarts: bool,
}

impl Tries {
    /// Returns when the next try comes after some jumps in a row.
    fn next(&self, now: f64, jumps: u32, random: &mut Random) -> f64 {
        now + endless(random.pick(self.timers[usize::from(jumps > 0)]))
    }
}

/// Returns the time of a timer of Aimbeast, which never ends if it is 0.
fn endless(time: f64) -> f64 {
    if time > 0.0 {
        time.max(FRAME)
    } else {
        f64::INFINITY
    }
}

/// An event of an Aimbeast bot that throws it up at each landing or by a timer.
struct Throw {
    /// Speeds up that it draws from.
    powers: Range,
    /// Times that its timer draws from, unless it comes with each landing.
    interval: Option<Range>,
    /// Chance that it throws the bot up.
    chance: f64,
    /// Whether it also comes in the air.
    in_air: bool,
}

impl Throw {
    /// Reads the event of a bot with a number, if it throws the bot up. One that only comes at some landings does not count.
    fn read(bot: &SaveObject, slot: usize) -> Option<Self> {
        let key = |name: &str| format!("Event{name}_{slot}");
        let is_on = |name: &str| number(bot, &format!("{}?", key(name))) > 0.0;
        let range = |switch, [min, max]: [&str; 2]| {
            let max = if is_on(switch) { max } else { min };
            Range::new(number(bot, &key(min)), number(bot, &key(max)))
        };
        let is_named =
            |name, wanted| text(bot, &key(name)).is_some_and(|it| it.eq_ignore_ascii_case(wanted));
        let in_air = is_named("Triggered", "JUMP (IN AIR)");
        let chance = number(bot, &key("Chance"));
        let interval = range("RandomizeInterval", ["Interval", "IntervalMax"]);
        let at_landing = is_named("Trigger", "ON LANDED");
        let by_timer = is_named("Trigger", "TIMER") && chance > 0.0 && interval.max > 0.0;
        let comes = at_landing && chance >= 1.0 || by_timer;
        (comes && (in_air || is_named("Triggered", "JUMP"))).then(|| Self {
            powers: range("IsRandomized", ["PowerMin", "PowerMax"]),
            interval: (!at_landing).then_some(interval),
            chance,
            in_air: in_air && !at_landing,
        })
    }

    /// Returns when it comes next, which is never without a timer.
    fn next(&self, now: f64, random: &mut Random) -> f64 {
        now + endless(self.interval.map_or(0.0, |interval| random.pick(interval)))
    }

    /// Reads all of a bot.
    fn all(bot: &SaveObject) -> Vec<Self> {
        let is_on = number(bot, "EnableEvents?") > 0.0;
        let count = number(bot, "EventsCount") as usize;
        let slots = 1..=if is_on { count } else { 0 };
        slots.filter_map(|slot| Self::read(bot, slot)).collect()
    }

    /// Tells whether the scenario of a bot has this as a push, and not as a jump.
    fn is_push(&self, bot: &Bot) -> bool {
        let boost = bot.boost.as_ref();
        self.in_air || self.interval.is_some() && boost.is_some_and(|boost| !boost.value.in_air)
    }
}

/// Returns how often a bot jumps in each minute. The files are those
/// of an Aimbeast scenario, and without them it is one of KovaaKs. Jumps by a jetpack do not count. With jumps in the air, a
/// bot does not have to land for the next one.
pub fn per_minute(name: &str, bot: &Bot, files: Option<FindFile>) -> f64 {
    let movement = &bot.character.movement;
    let in_air = movement.air_jumps.map_or(0, |air| air.count);
    if movement.floats() || movement.jetpack.is_some() || in_air >= ENDLESS {
        return 0.0;
    }
    let Some(flights) = Flights::new(movement) else {
        return 0.0;
    };
    60.0 * match files {
        None => with_key(bot, flights),
        Some(files) => with_timers(name, bot, files, flights),
    }
}

/// Returns the push of a bot if its times do not depend on when the bot lands: it also comes in the air, or a timer tries it again after
/// each interval, whatever became of the last try.
fn steady_push(bot: &Bot) -> Option<Boost> {
    let boost = bot.boost.as_ref()?.value;
    let is_steady = boost.beat.is_some() || boost.in_air && boost.along.is_none();
    is_steady.then_some(boost)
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
    let Some(file) = load(files, name, &BOT) else {
        return 0.0;
    };
    let throws = Throw::all(&file).into_iter();
    let pushes = throws.filter(|throw| throw.is_push(bot));
    let leap = if number(&file, "EnableLeap?") > 0.0 {
        number(&file, "Leap Z Boost Max")
    } else {
        0.0
    };
    pushes.map(|push| push.powers.max).fold(leap, f64::max)
}

/// Returns a file of an Aimbeast scenario.
fn load(files: FindFile, name: &str, class: &Class) -> Option<SaveObject> {
    let file = files(&FileName::new(name, class.extension)?)?;
    Some(parse_save(class, &file))
}

/// Returns how often a KovaaKs bot jumps in each second. A push from the ground leaves it all of its jumps in the air.
fn with_key(bot: &Bot, mut flights: Flights) -> f64 {
    let most = flights.movement.air_jumps.map_or(0, |jumps| jumps.count);
    let stays = bot.patterns.iter().map(|pattern| &pattern.value);
    let stays = stays.map(|pattern| Stay {
        name: pattern.name.clone(),
        weight: pattern.weight,
        time: (bot.patterns.len() > 1).then(|| pattern.time.unwrap_or(bot.pattern_time)),
        rule: pattern.jumps,
    });
    let in_order = bot.patterns_in_order;
    let push = steady_push(bot);
    let first = |push: Boost| if push.waits { push.pause.min } else { 0.0 };
    let mut next_push = push.map_or(f64::INFINITY, first);
    let mut hand = Hand {
        due: 0.0,
        is_held: false,
        is_used: false,
        is_locked: false,
        left: most,
        had_turn: false,
        is_pausing: true,
    };
    let seconds = stay(
        stays.collect(),
        in_order,
        |jumps, [mut now, end], is_new, random| {
            if is_new && !in_order {
                (hand.due, hand.is_pausing) = (now, true);
            }
            while now < end {
                if hand.due <= now {
                    hand.due = now + hand.decide(*jumps, random).max(FRAME);
                }
                if let Some(push) = push.filter(|_| next_push <= now) {
                    let stands = flights.lands() <= now;
                    if random.happens(push.beat.unwrap_or(1.0)) && (push.in_air || stands) {
                        flights.throw(now, push.speed);
                        hand.left = if stands { most } else { hand.left };
                    }
                    next_push = now + random.pick(push.pause).max(FRAME);
                }
                let next = hand.due.min(next_push).min(end);
                hand.keep([now, next], &mut flights, random);
                now = next;
            }
        },
    );
    flights.count / seconds
}

/// Returns how an Aimbeast bot tries to jump with a movement profile.
fn tries(profile: &SaveObject) -> Tries {
    let version = number(profile, "GameVersion");
    let range = |[min, max]: [&str; 2]| Range::new(number(profile, min), number(profile, max));
    let is_drawn = version as f32 >= AIMBEAST.jump_boosts.drawn_timer as f32;
    let on_ground = range([
        "JumpTimer",
        if is_drawn {
            "JumpTimerMax"
        } else {
            "JumpTimer"
        },
    ]);
    let has_two = version > TWO_TIMERS;
    let in_air = if has_two {
        range(["InAirJumpTimer", "InAirJumpTimerMax"])
    } else {
        on_ground
    };
    let can_jump = number(profile, "CanJump?") > 0.0;
    Tries {
        timers: [on_ground, in_air],
        most: number(profile, "JumpMaxCount") as u32,
        restarts: has_two,
        chance: if can_jump {
            number(profile, "JumpChance").min(1.0)
        } else {
            0.0
        },
    }
}

/// Returns how often an Aimbeast bot jumps in each second, with the tries of its movement profiles and with its events. The
/// timers of the events go on all the time, whatever else happens (`AB_M_BOT.txt`, offsets 88667 and 95747). An event
/// that ends together with a try comes first, because its timer has begun anew less often.
fn with_timers(name: &str, body: &Bot, files: FindFile, mut flights: Flights) -> f64 {
    let Some(bot) = load(files, name, &BOT) else {
        return 0.0;
    };
    let throws = Throw::all(&bot).into_iter();
    let has_steady = steady_push(body).is_some();
    let throws = Vec::from_iter(throws.filter(|throw| has_steady || !throw.is_push(body)));
    if let Some(throw) = throws.iter().find(|throw| throw.interval.is_none()) {
        flights.throw(0.0, throw.powers.mean());
        return flights.fall.time().recip();
    }
    let stays = stays(&bot, files);
    let in_order = number(&bot, "CycleMovementProfiles?") > 0.0;
    let mut ends = vec![0.0; throws.len()];
    let mut jumps = 0;
    let mut is_up = false;
    let seconds = stay(stays, in_order, |tries: &Tries, [start, end], _, random| {
        if start == 0.0 {
            for (place, throw) in throws.iter().enumerate() {
                ends[place] = throw.next(start, random);
            }
        }
        let mut due = tries.next(start, jumps, random);
        loop {
            let next = (0..ends.len()).min_by(|one, other| ends[*one].total_cmp(&ends[*other]));
            let next = next.filter(|place| ends[*place] < due + SAME);
            let now = next.map_or(due, |place| ends[place]);
            if is_up && flights.lands() <= now.min(end) {
                (jumps, is_up) = (0, false);
                if tries.restarts {
                    due = tries.next(flights.lands(), jumps, random);
                }
                continue;
            }
            if now >= end - SAME {
                break;
            }
            if let Some(place) = next {
                let throw = &throws[place];
                ends[place] = throw.next(now, random);
                if random.happens(throw.chance) && (throw.in_air || !is_up) {
                    flights.throw(now, random.pick(throw.powers));
                    is_up = true;
                    flights.count += f64::from(u8::from(!throw.is_push(body)));
                }
                continue;
            }
            let can_jump = if jumps == 0 {
                !is_up
            } else {
                jumps < tries.most
            };
            if random.happens(tries.chance) && can_jump {
                flights.jump(now, random);
                (jumps, is_up) = (jumps + 1, true);
            }
            due = tries.next(now, jumps, random);
        }
    });
    flights.count / seconds
}

/// Returns how long an Aimbeast bot keeps each of its movement profiles, and how it tries to jump with it.
fn stays(bot: &SaveObject, files: FindFile) -> Vec<Stay<Tries>> {
    let swaps = number(bot, "SwapMovementProfiles?") > 0.0;
    let profiles = number(bot, "MovementProfilesCount") as usize;
    let profiles = 1..=if swaps { profiles } else { 1 };
    let stays = profiles.map(|place| {
        let own = |ending: &str| format!("MovementProfile{place:02}{ending}");
        let is_own = number(bot, &own("OverrideSwapTime")) > 0.0;
        let times = if is_own {
            [own("SwapTimeMin"), own("SwapTimeMax")]
        } else {
            ["Min", "Max"].map(|end| format!("SwapProfileTime{end}"))
        };
        let [min, max] = times.map(|time| number(bot, &time));
        let name = text(bot, &own("")).unwrap_or_default();
        let never = Tries {
            timers: [Range::default(); 2],
            chance: 0.0,
            most: 0,
            restarts: false,
        };
        Stay {
            weight: number(bot, &format!("MovementProfileWeight{place:02}")),
            time: swaps.then(|| Range::new(min, max)),
            rule: load(files, &name, &MOVEMENT).map_or(never, |profile| tries(&profile)),
            name,
        }
    });
    stays.collect()
}

/// Lets a bot take its patterns again and again, and returns for how many seconds in all. The function gets the rule of
/// each one with its start and end, and is told whether the bot has changed its pattern.
fn stay<T>(
    stays: Vec<Stay<T>>,
    in_order: bool,
    mut keep: impl FnMut(&T, [f64; 2], bool, &mut Random),
) -> f64 {
    let weights = Range::new(0.0, stays.iter().map(|stay| stay.weight).sum());
    let mut random = Random(1);
    let mut last: Option<usize> = None;
    let mut seconds = 0.0;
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
            return f64::INFINITY;
        };
        let is_new = last.is_none_or(|last| stays[last].name != stay.name);
        let Some(time) = stay.time else {
            keep(&stay.rule, [0.0, ALONE], is_new, &mut random);
            return ALONE;
        };
        let time = random.pick(time).max(FRAME);
        let end = seconds + time.min(ALONE);
        keep(&stay.rule, [seconds, end], is_new, &mut random);
        seconds = end;
        if time >= ALONE {
            break;
        }
        last = Some(next);
    }
    seconds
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

/// Returns a scenario with a bot that takes two patterns in their order or at random. Each of them has
/// the chance to hold the jump key, the mean time until the next decision, and its own mean time.
fn two_patterns(patterns: [[f64; 3]; 2], in_order: bool) -> String {
    let patterns = patterns.iter().zip(["A", "B"]);
    let patterns = patterns.map(|([chance, interval, time], name)| {
        let [least, most] = [0.75 * interval, 1.25 * interval];
        let [shortest, longest] = [0.75 * time, 1.25 * time];
        format!(
            "[Dodge Profile]\nName={name}\nJumpFrequency={chance}\nMinJumpTime={least}\n\
             MaxJumpTime={most}\nMinProfileChangeTime={shortest}\nMaxProfileChangeTime={longest}\n\
             MaxTargetDistance=100000\n"
        )
    });
    format!(
        "Name=Jumps\nMapName=Jumps.map\nPlayerProfile=Body\nAddedBots=Bot.bot\nPlayerTeam=1\nBotTeams=2\n\
         [Bot Profile]\nName=Bot\nCharacterProfile=Body\nDodgeProfileNames=A;B\n\
         DodgeProfileWeights=1;1\nRandomizeDodgeProfiles={}\n\
         [Character Profile]\nName=Body\nMaxHealth=100\nMainBBHeight=100\nMainBBRadius=20\n\
         JumpVelocity=1\nGravity=3\nMaxSpeed=500\n{}[Map Data]\nreflex map version 8\n",
        !in_order,
        patterns.collect::<String>()
    )
}

/// Returns the only bot of a scenario.
fn only_bot(scenario: &Scenario) -> &Bot {
    let mut kinds = scenario.bots.value.kinds.iter();
    let bot = kinds.find_map(|kind| kind.profile.as_ref());
    &bot.expect("the bot is there").value
}

/// A bot jumps as often in both games and after the way back, even if it takes its patterns about as
/// often as it decides about its jump key. That key keeps its interval at each change between patterns
/// in order, and a random change decides anew.
#[test]
fn short_patterns_have_as_many_jumps() {
    let [from, to] = ["sce", "scen"].map(|extension| find(extension).expect("the game is known"));
    for (patterns, in_order) in [
        ([[0.5, 1.0, 2.0], [0.0, 1.0, 1.0]], true),
        ([[0.5, 1.0, 0.5], [0.5, 1.0, 0.5]], true),
        ([[0.5, 0.2, 2.0], [0.5, 2.0, 3.0]], true),
        ([[0.2, 0.3, 4.0], [0.7, 1.5, 3.0]], true),
        ([[0.5, 1.0, 0.5], [0.5, 1.0, 0.5]], false),
        ([[0.2, 0.3, 4.0], [0.7, 1.5, 3.0]], false),
    ] {
        let text = two_patterns(patterns, in_order);
        let file = text.as_bytes();
        let new = convert(
            from,
            to,
            file,
            "Jumps",
            "Jumps",
            &find_nothing,
            Effort::Quick,
        );
        let (new, _) = new.expect("the scenario is valid");
        let files = common::find_in(&new);
        let read = |game: &dyn Trainer, file, files| {
            let scenario = game.read(file, "Jumps", files);
            scenario.expect("the scenario is valid").0
        };
        let before = read(from, file, &find_nothing);
        let after = read(to, &new.content, &files);
        let mut parts = new.parts.iter();
        let part = parts.find(|part| part.extension == BOT.extension);
        let name = &part.expect("the bot is there").name;
        let rates = [
            per_minute(name, only_bot(&before), None),
            per_minute(name, only_bot(&before), Some(&files)),
            per_minute(name, only_bot(&after), None),
        ];
        let errors = [1, 2].map(|place| (rates[place] / rates[0] - 1.0).abs());
        assert!(
            errors.iter().all(|error| *error < 0.05),
            "{patterns:?} {in_order}: {rates:?}"
        );
    }
}
