//! Writes and reads how a bot crouches (docs/porting-followup.md, C-022).
//!
//! In the game, a bot tries to crouch each time that a timer T ends, by a chance c. A success
//! makes it crouch for a time d, or starts that time anew. With P as the chance that no try
//! within d succeeds, and r as the rest of d after the last of these tries, it crouches for
//! T(1/P - 1)/c + r at once on average, and stands for T/c - r.
//!
//! A bot in the model crouches in intervals of the mean length a by a chance p each, so it crouches
//! for a/(1 - p) at once and stands for a/p. The timer starts anew with each movement profile, and
//! some bots change that quickly. So the new one is as short as it can be.

use crate::common::bodies::is_capsule;
use crate::common::events::read::Event;
use crate::common::events::write::NewEvent;
use crate::common::events::write::must_wait;
use crate::file::files::Profile;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::number;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Crouching;
use contracts::model::profiles::Held;
use contracts::model::profiles::Hitbox;
use contracts::model::profiles::Pattern;
use contracts::model::profiles::Range;

/// Shortest interval in seconds of a new bot. Its timer is about as short if the interval allows
/// that, and at least 0.03 s.
const SHORTEST: f64 = 0.05;

/// Rest in seconds of the time of a new bot after its last try. It keeps a bot down that always
/// succeeds, even if a frame is late.
const REST: f64 = 0.02;

/// Number of equal parts of a range of times whose middles stand for all of it.
const PARTS: u32 = 100;

/// Part of the time between two tries that only comes from rounded numbers.
const ROUNDING: f64 = 1e-4;

/// Reason for a bot whose single times of crouching and standing differ.
const TIMES: &str =
    "it crouches as often and as long on average, but the single times are different";

/// Reason for a bot that crouches in the air.
const FEET: &str = "it also pulls up its feet when it crouches in the air";

/// Reason for a bot that does not crouch in the game.
const LOST: &str =
    "it does not crouch like this in Aimbeast, so it always has the mean of its speeds";

/// Reason for a bot whose own speed comes back a little later in each round.
const LATER: &str = "it changes back to its own speed 0.05 s later each time";

/// Names of the event by which a timer changes the speed of a bot.
const CHANGE: [&str; 2] = ["TIMER", "SPEED UP/DOWN"];

/// Seconds by which the event that brings the own speed back comes later than the one before it, which its
/// timer may delay by a frame twice as often.
const DELAY: f64 = 0.05;

/// Shortest time for which a bot can keep each of two speeds by events.
const SHORTEST_TURN: f64 = 1.0;

/// When a bot crouches with a movement profile in the game.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Tries {
    /// Time between two tries.
    timer: f64,
    /// Chance of each.
    chance: f64,
    /// How long a success lasts.
    time: Range,
}

impl Tries {
    /// Returns the tries of a bot that crouches in intervals of this mean length by this chance.
    fn new(interval: f64, chance: f64) -> Self {
        if chance == 1.0 {
            return Self::lasting(SHORTEST, chance, 1.0);
        }
        let interval = interval.max(SHORTEST);
        let between = interval / chance + REST;
        let missed = (1.0 - chance) * (1.0 + chance * REST / interval);
        let count = (missed.ln() / (1.0 - SHORTEST / between).ln()).floor();
        let count = count.max(1.0);
        let chance = 1.0 - missed.powf(count.recip());
        Self::lasting(chance * between, chance, count)
    }

    /// Returns tries of which each lasts for this number of the next ones.
    fn lasting(timer: f64, chance: f64, count: f64) -> Self {
        let time = count * timer + REST;
        Self {
            timer,
            chance,
            time: Range::new(time, time),
        }
    }

    /// Returns the interval and the chance of a bot that crouches as often and as long.
    fn intervals(self) -> (f64, f64) {
        let Self {
            timer,
            chance,
            time,
        } = self;
        let length = (time.max - time.min) / f64::from(PARTS);
        let parts = (0..PARTS).map(|part| time.min + (f64::from(part) + 0.5) * length);
        let mut missed = 0.0;
        let mut rest = 0.0;
        for time in parts {
            let count = (time / timer + ROUNDING).floor();
            let none = (1.0 - chance).powf(count) / f64::from(PARTS);
            missed += none;
            rest += none * (time - count * timer);
        }
        if missed == 0.0 {
            return (timer, 1.0);
        }
        let rest = rest / missed;
        let stands = timer / chance - rest;
        let share = 1.0 - stands * chance * missed / timer;
        (stands * share, share)
    }
}

/// Returns how a bot crouches with a movement profile, if it does that in the game. Crouching
/// changes the speed, so it would start a bot that waits for a hit.
fn possible(pattern: &Pattern, bot: &Bot) -> Option<(Crouching, f64)> {
    let crouching = pattern.crouching?;
    let Held::ByChance(chance) = crouching.held else {
        return None;
    };
    let can_crouch = is_capsule(&bot.character.hitbox) && !must_wait(bot);
    can_crouch.then_some((crouching, chance))
}

/// Returns how long a bot has each of two speeds, and the second one as a part of its own, if events can
/// change between them (docs/porting-followup.md, C-081).
fn turns(pattern: &Pattern, bot: &Bot) -> Option<(f64, f64)> {
    let Crouching {
        interval,
        held,
        speed,
        height,
    } = pattern.crouching?;
    let is_even = interval.min == interval.max && interval.min >= SHORTEST_TURN;
    let is_in_turns = matches!(held, Held::InTurns { pause } if pause.max == 0.0);
    let is_free = bot.patterns.len() == 1
        && bot.freeze.is_none()
        && bot.character.movement.flight.is_none()
        && !must_wait(bot);
    (is_even && is_in_turns && is_free && height == 1.0).then_some((interval.min, speed))
}

/// Returns the events that change a bot between two speeds, if it needs some.
pub(crate) fn events(bot: &Bot) -> Vec<NewEvent> {
    let mut patterns = bot.patterns.iter();
    let Some((time, speed)) = patterns.find_map(|pattern| turns(&pattern.value, bot)) else {
        return Vec::new();
    };
    let event = |(speed, time)| NewEvent {
        names: CHANGE,
        chance: 1.0,
        power: Some(speed),
        interval: Some(Range::new(time, time)),
    };
    [(speed, time), (1.0, 2.0 * time + DELAY)].map(event).into()
}

/// Takes such a pair of events out of a list, and returns how the bot changes its speed.
pub(crate) fn read_turns(events: &mut Vec<Event>) -> Option<Crouching> {
    let pair = events.iter().filter(|event| event.does(CHANGE[1]));
    let pair = pair.map(|event| {
        let (time, power) = event.timed(CHANGE)?;
        let is_sure = event.chance == 1.0 && time.min == time.max && power.min == power.max;
        is_sure.then_some((time.min, power.min))
    });
    let mut pair = pair.collect::<Option<Vec<_>>>()?;
    pair.sort_by(|(one, _), (other, _)| one.total_cmp(other));
    let [(time, speed), (round, own)] = pair[..] else {
        return None;
    };
    let is_round = (0.0..=2.0 * DELAY).contains(&(round - 2.0 * time));
    if !is_round || own != 1.0 || speed < 0.0 {
        return None;
    }
    events.retain(|event| !event.does(CHANGE[1]));
    Some(Crouching {
        interval: Range::new(time, time),
        held: Held::InTurns {
            pause: Range::default(),
        },
        speed,
        height: 1.0,
    })
}

/// Returns the part of its speed that a bot always has with a movement profile, because it does
/// not crouch in the game as it should.
pub(crate) fn lasting_speed(pattern: &Pattern, bot: &Bot) -> f64 {
    let is_right = possible(pattern, bot).is_some() || turns(pattern, bot).is_some();
    if is_right { 1.0 } else { pattern.mean_speed() }
}

/// Returns the reason for a bot that does not crouch in the game with one of its patterns, or not quite as
/// it should.
pub(crate) fn loss(bot: &Bot) -> Option<&'static str> {
    let mut patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    let is_late = patterns.clone().any(|it| turns(it, bot).is_some());
    let is_lost = |it: &Pattern| it.crouching.is_some() && possible(it, bot).is_none();
    let is_lost = patterns.any(is_lost);
    is_lost.then_some(if is_late { LATER } else { LOST })
}

/// Returns the records of a movement profile for crouching, and adds what is lost. A bot goes on
/// trying to crouch with a profile that does not allow it, so that one gets no chance if another
/// one has some.
pub(crate) fn records(
    pattern: &Pattern,
    bot: &Bot,
    reasons: &mut Vec<&'static str>,
) -> Vec<NamedValue> {
    let Some((crouching, chance)) = possible(pattern, bot) else {
        let mut others = bot.patterns.iter();
        let crouches = others.any(|other| possible(&other.value, bot).is_some());
        let nothing = [
            ("CrouchChance", number(0.0)),
            ("CrouchHeightMultiplier", number(1.0)),
        ];
        return nothing.into_iter().filter(|_| crouches).collect();
    };
    let hitbox = &bot.character.hitbox;
    let tries = Tries::new(crouching.interval.mean(), chance);
    let is_in_air = pattern.jumps.is_some() || bot.character.movement.floats();
    reasons.extend((chance < 1.0).then_some(TIMES));
    reasons.extend((is_in_air && crouching.height != 1.0).then_some(FEET));
    vec![
        ("CanCrouch?", Value::Bool(true)),
        ("CrouchTimer", number(tries.timer)),
        ("CrouchChance", number(tries.chance)),
        ("CrouchTimeMin", number(tries.time.min)),
        ("CrouchTimeMax", number(tries.time.max)),
        ("CrouchSpeedMultiplier", number(crouching.speed)),
        (
            "CrouchHeightMultiplier",
            number(straight_part(hitbox, crouching.height)),
        ),
    ]
}

/// Returns the height of a capsule without its round ends.
fn straight(hitbox: &Hitbox) -> f64 {
    (hitbox.height - 2.0 * hitbox.radius).max(0.0)
}

/// Returns how much of the part of a capsule between its round ends is left if this part of its
/// whole height is. The ends keep their size.
fn straight_part(hitbox: &Hitbox, height: f64) -> f64 {
    let straight = straight(hitbox);
    if straight > 0.0 {
        (1.0 - hitbox.height * (1.0 - height) / straight).max(0.0)
    } else {
        1.0
    }
}

/// Reads how a bot with this body crouches with a movement profile, if that changes it. The bot
/// can have its own numbers instead of those of the profile.
pub(crate) fn read(profile: &Profile, bot: &Profile, hitbox: &Hitbox) -> Option<Crouching> {
    let tries = Tries {
        timer: profile.number("CrouchTimer"),
        chance: profile.number("CrouchChance").min(1.0),
        time: profile.range("CrouchTimeMin", "CrouchTimeMax"),
    };
    let kind = bot.text("BotType").to_ascii_uppercase();
    let can_crouch = profile.flag("CanCrouch?") && !["SPHERE", "BOX"].contains(&kind.as_str());
    if !can_crouch || tries.timer <= 0.0 || tries.chance <= 0.0 {
        return None;
    }
    let part = |switch, own, shared| {
        let is_own = bot.flag(switch);
        if is_own {
            bot.number(own)
        } else {
            profile.number(shared)
        }
    };
    let left = part(
        "OverrideCrouchHeightM?",
        "OverrideCrouchHeight",
        "CrouchHeightMultiplier",
    );
    let whole = if kind == "HUMAN" {
        hitbox.height
    } else {
        straight(hitbox)
    };
    let (interval, chance) = tries.intervals();
    let crouching = Crouching {
        interval: Range::new(interval, interval),
        held: Held::ByChance(chance),
        speed: part(
            "OverrideCrouchSpeedM?",
            "OverrideCrouchSpeed",
            "CrouchSpeedMultiplier",
        ),
        height: 1.0 - whole * (1.0 - left) / hitbox.height,
    };
    Some(crouching).filter(|it| it.speed != 1.0 || it.height != 1.0)
}

/// Returns what is different about a bot that does not always crouch with a movement profile.
pub(crate) fn caveat(crouching: Option<Crouching>) -> Option<&'static str> {
    crouching.filter(|it| it.share() < 1.0).map(|_| TIMES)
}
