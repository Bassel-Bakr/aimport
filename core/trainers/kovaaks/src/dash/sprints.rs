//! Reads the sprints of a bot from the abilities of its character, as a steady change of its speed.
//!
//! A sprint multiplies the highest speed of a bot by `SpeedModifier` for `AbilityDuration`. The bot
//! tries it like a dash (see [`super::read`]), so it sprints for a share of its time. Ahead, it always
//! does, and in the other directions only where the ability allows it. Within one sprint, its
//! acceleration limits how much faster or slower it gets. Hits can start sprints too (see [`super::hurts`]). The neutral
//! scenario has no sprints, so the bot gets the mean speed in each direction for good (docs/porting-followup.md, C-047).

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::common::ability::{Stream, hurts, is_tried_once, is_used, lost_tries, pause, step};
use crate::common::charges::Charges;
use crate::dash::hurts::Counter;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Character, Movement};
use physics::heights::dice::Dice;
use support::settings::Settings;

/// Reason for sprints that become a steady speed.
const STEADY: &str = "its sprints become a steady speed that is as fast on average";

/// Reason for a bot that hits make sprint more often.
const HITS: &str = "hits do not make it sprint";

/// Reason for a bot that sprints as often as steady hits make it.
const SHOT: &str = "its sprints at hits count as if the player shot at it all the time";

/// Reason for a bot whose sprints do not work ahead and sideways at once.
const SLANTED: &str = "its sprints also make it faster ahead and sideways at once";

/// Reason for a sprint that a bot only tries once in its life.
const ONCE: &str = "it does not sprint once after it appears";

/// Reason for sprints that end as soon as the keys of the bot lead where they do not work.
const GOES_ON: &str = "its sprints do not end when it moves where they do not work";

/// Keys that allow a sprint sideways, back and sideways at once, and back.
const SIDES: [&str; 3] = ["90DegreeSprint", "135DegreeSprint", "180DegreeSprint"];

/// What sprints add to the speed of a bot on average, as shares of its own speed.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Gains {
    /// Ahead.
    ahead: f64,
    /// Sideways, back and sideways at once, and back.
    sides: [f64; 3],
}

/// Changes the speed of a bot with this character by its sprints, and returns where that comes from. The player may be able to hold the button.
/// There is nothing if it has none.
pub(crate) fn apply(
    abilities: &[Sourced<Settings>],
    bot: &Settings,
    character: &mut Character,
    stream: Option<Stream>,
) -> Option<Sourced<()>> {
    if abilities.is_empty() {
        return None;
    }
    let movement = &character.movement;
    let works = |ability: &Settings| {
        let key = if movement.floats() {
            "AIUseInAir"
        } else {
            "AIUseOnGround"
        };
        is_used(ability, bot) && ability.flag(key) && !is_tried_once(ability)
    };
    let used = abilities.iter().map(|ability| Sprint {
        ability: &ability.value,
        is_tried: works(&ability.value),
        stream: stream.filter(|_| hurts(&ability.value)),
    });
    let used: Vec<_> = used.filter(Sprint::is_used).collect();
    let mut spells = spells(&used, bot).into_iter();
    let mut gains = Gains::default();
    let mut result = Sourced::unsourced(());
    for ability in abilities {
        result = result.with(ability);
        let settings = &ability.value;
        let reacts = hurts(settings);
        let is_tried = works(settings);
        let is_once = is_tried_once(settings) && is_used(settings, bot);
        result = caveat_if(result, is_once, ONCE);
        if !is_tried && !(reacts && stream.is_some()) {
            result = caveat_if(result, reacts, HITS);
            continue;
        }
        let spell = spells.next().unwrap_or_default();
        let gain = gain(settings, spell, movement);
        gains.ahead += gain;
        for (side, key) in gains.sides.iter_mut().zip(SIDES) {
            *side += if settings.flag(key) { gain } else { 0.0 };
        }
        let is_slanted = gain != 0.0 && !settings.flag("45DegreeSprint");
        result = caveat_if(result, is_slanted, SLANTED);
        let more = reacts && spell.share < 1.0;
        result = caveat_if(result, more, if stream.is_some() { SHOT } else { HITS });
        let goes_on = gain != 0.0 && settings.flag("TapToSprint");
        result = caveat_if(result, goes_on, GOES_ON);
        result = lost_tries(settings, bot)
            .filter(|_| is_tried)
            .fold(result, |result, caveat| caveat_if(result, true, caveat));
    }
    if gains != Gains::default() {
        change(&mut character.movement, gains);
        result = result.caveat(STEADY);
    }
    Some(result)
}

/// Adds a caveat to a value if it applies.
fn caveat_if(value: Sourced<()>, applies: bool, caveat: &'static str) -> Sourced<()> {
    if applies && !value.caveats.contains(&caveat) {
        value.caveat(caveat)
    } else {
        value
    }
}

/// A sprint of a bot, and what makes the bot use it.
#[derive(Clone, Copy)]
struct Sprint<'a> {
    /// Its settings.
    ability: &'a Settings<'a>,
    /// Whether the bot tries it by itself.
    is_tried: bool,
    /// The shots of the player, if hits start it.
    stream: Option<Stream>,
}

impl Sprint<'_> {
    /// Tells whether anything makes the bot use it.
    fn is_used(&self) -> bool {
        self.is_tried || self.stream.is_some()
    }
}

/// How a bot uses a sprint.
#[derive(Debug, Default, Clone, Copy)]
struct Spell {
    /// How long it goes on at once.
    time: f64,
    /// Share of the time in which it goes on.
    share: f64,
}

/// Returns how long a sprint goes on if nothing replaces it. No timer ends one with a duration of 0.
fn lasting(ability: &Settings) -> f64 {
    let time = ability.number("AbilityDuration").unwrap_or_default();
    if time > 0.0 { time } else { f64::INFINITY }
}

/// Returns how a bot uses each of its sprints. It has only one at a time, so several are played, and so are hits.
fn spells(sprints: &[Sprint], bot: &Settings) -> Vec<Spell> {
    match sprints {
        [
            Sprint {
                ability,
                stream: None,
                ..
            },
        ] => {
            let time = lasting(ability);
            let share = (time / pause(ability, bot).mean()).min(1.0);
            vec![Spell { time, share }]
        }
        _ => play(sprints, bot),
    }
}

/// The sprint of a bot that goes on.
#[derive(Debug, Clone, Copy)]
struct Current {
    /// Which of its sprints it is.
    index: usize,
    /// Since when it goes on.
    since: f64,
}

/// What a bot with several sprints did so far.
#[derive(Debug)]
struct Runner {
    /// The sprint that goes on.
    current: Option<Current>,
    /// How long each sprint went on altogether, and how often one did.
    spells: Vec<(f64, f64)>,
}

impl Runner {
    /// Ends the sprint that goes on at a time, and may begin another one.
    fn change(&mut self, next: Option<usize>, now: f64) {
        if let Some(Current { index, since }) = self.current.filter(|it| now > it.since) {
            let (time, count) = &mut self.spells[index];
            *time += now - since;
            *count += 1.0;
        }
        self.current = next.map(|index| Current { index, since: now });
    }
}

/// What starts and ends a sprint of a bot while it is played.
struct Timer {
    /// Its charges.
    charges: Charges,
    /// How long it goes on.
    time: f64,
    /// When its timer ends, which is never if that is infinite.
    end: f64,
    /// Whether the bot tries it by itself.
    is_tried: bool,
    /// The damage that starts it, if hits do.
    counter: Option<Counter>,
}

impl Timer {
    /// Begins with a sprint that was never used.
    fn new(sprint: &Sprint) -> Self {
        Self {
            charges: Charges::new(sprint.ability),
            time: lasting(sprint.ability),
            end: f64::INFINITY,
            is_tried: sprint.is_tried,
            counter: sprint.stream.map(|_| Counter::new(sprint.ability)),
        }
    }

    /// Returns when it ends or a hit starts it.
    fn next(&self) -> f64 {
        self.counter.map_or(self.end, |it| it.due.min(self.end))
    }

    /// Starts at a time if a hit made that due and it is ready, and tells whether it does.
    fn reacts(&mut self, now: f64) -> bool {
        let is_due = self.counter.as_mut().and_then(|it| it.take(now)).is_some();
        let starts = is_due && self.charges.react(now);
        self.begin(starts, now)
    }

    /// Starts at a try of the bot if it is ready, and tells whether it does.
    fn tries(&mut self, now: f64) -> bool {
        let starts = self.is_tried && self.charges.take(now);
        self.begin(starts, now)
    }

    /// Sets its end if it starts, and tells whether it does.
    fn begin(&mut self, starts: bool, now: f64) -> bool {
        if starts {
            self.end = now + self.time;
        }
        starts
    }
}

/// Plays the tries of a bot with these sprints, and the hits of the player. A new sprint replaces the last one, and the timer of any ends
/// the one that goes on (docs/porting-followup.md, C-047).
fn play(sprints: &[Sprint], bot: &Settings) -> Vec<Spell> {
    let played = KOVAAKS.dash_sprints.played;
    let mut dice = Dice(KOVAAKS.dash_sprints.seed);
    let chance = bot.signed("UseAbilityFrequency");
    let draw = bot.range("UseAbilityFreqMinTime", "UseAbilityFreqMaxTime");
    let (mut wants, mut drawn) = (false, 0.0);
    let mut timers: Vec<_> = sprints.iter().map(Timer::new).collect();
    let stream = sprints.iter().find_map(|it| it.stream);
    let interval = stream.map_or(f64::INFINITY, |it| it.interval);
    let mut runner = Runner {
        current: None,
        spells: vec![(0.0, 0.0); sprints.len()],
    };
    let step = step(bot);
    let (mut tries, mut shots) = (1.0, 1.0);
    loop {
        let [attempt, shot] = [tries * step, shots * interval];
        let now = timers.iter().map(Timer::next);
        let now = now.fold(attempt.min(shot), f64::min);
        if now > played {
            break;
        }
        for timer in timers.iter_mut().filter(|it| it.end <= now) {
            timer.end = f64::INFINITY;
            runner.change(None, now);
        }
        for (index, timer) in timers.iter_mut().enumerate() {
            if timer.reacts(now) {
                runner.change(Some(index), now);
            }
        }
        if let Some(stream) = stream.filter(|_| shot <= now) {
            shots += 1.0;
            let hits = dice.roll() < KOVAAKS.dash_hurts.accuracy;
            let counters = timers.iter_mut().filter_map(|it| it.counter.as_mut());
            for counter in counters.filter(|_| hits) {
                counter.hit(now, stream.damage, &mut dice);
            }
        }
        if attempt > now {
            continue;
        }
        tries += 1.0;
        if now >= drawn {
            (wants, drawn) = (dice.roll() < chance, now + dice.within(draw));
        }
        for (index, timer) in timers.iter_mut().enumerate() {
            if wants && timer.tries(now) {
                runner.change(Some(index), now);
            }
        }
    }
    runner.change(None, played);
    let spells = runner.spells.into_iter();
    let spells = spells.map(|(time, count)| Spell {
        time: time / count.max(1.0),
        share: time / played,
    });
    spells.collect()
}

/// Returns what a sprint adds to the speed of a bot that moves like this on average, as a share of
/// that speed.
fn gain(ability: &Settings, Spell { time, share }: Spell, movement: &Movement) -> f64 {
    if movement.speed <= 0.0 || !share.is_finite() {
        return 0.0;
    }
    let reach = if movement.acceleration > 0.0 {
        movement.acceleration * time / movement.speed
    } else {
        0.0
    };
    let factor = ability
        .signed("SpeedModifier")
        .clamp(1.0 - reach, 1.0 + reach);
    share * (factor - 1.0)
}

/// Changes a speed and its factors for the directions by what sprints add to them.
fn change(movement: &mut Movement, gains: Gains) {
    let ahead = (1.0 + gains.ahead).max(KOVAAKS.dash_sprints.least);
    let [sideways, back_sideways, back] = gains
        .sides
        .map(|gain| (1.0 + gain).max(KOVAAKS.dash_sprints.least) / ahead);
    movement.speed *= ahead;
    let directions = &mut movement.directions;
    directions.sideways *= sideways;
    directions.back_sideways *= back_sideways;
    directions.back *= back;
}
