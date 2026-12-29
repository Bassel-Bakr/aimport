//! Counts how often a bot jumps with each of its movement profiles, by the timers of the game and by its key in the neutral
//! scenario, and lets both agree (docs/porting-followup.md, C-023).

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::lifts::Way;
use crate::jump::boosts;
use crate::jump::tries::{Tries, tries};
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Boost, Bot, Held, Jumps, Movement, Pattern, Range};
use geometry::maths::Maths;
use physics::falls::Fall;
use physics::heights::dice::Dice;
use physics::heights::memory::Memory;
use simulation::SIMULATION;

/// The jump keys that have been found so far.
static KEYS: Memory<Vec<Option<Jumps>>> = Memory::new();

/// The timers that have been found so far, and with which movement profiles their bots still jump less often.
static TIMERS: Memory<(Vec<Option<Tries>>, Vec<bool>)> = Memory::new();

/// How long a bot keeps each of its movement profiles, and which one comes next.
#[derive(Debug)]
pub(crate) struct Stays {
    /// How often it draws each one, and for how long it keeps it.
    list: Vec<(f64, Range)>,
    /// How often it draws all of them together.
    total: f64,
    /// Whether it takes them in their order.
    in_order: bool,
}

impl Stays {
    /// Returns those of a bot with some movement profiles, of which those without an own time have the usual one.
    pub(crate) fn new(patterns: &[Sourced<Pattern>], usual: Range, in_order: bool) -> Self {
        let list = patterns.iter().map(|pattern| {
            let pattern = &pattern.value;
            (pattern.weight, pattern.time.unwrap_or(usual))
        });
        let list = Vec::from_iter(list);
        Self {
            total: list.iter().map(|(weight, _)| weight).sum(),
            list,
            in_order,
        }
    }

    /// Returns the one of a bot that never changes how it jumps.
    pub(crate) fn endless() -> Self {
        Self {
            list: vec![(1.0, Range::default())],
            total: 1.0,
            in_order: true,
        }
    }

    /// Returns for how long the bot keeps a profile on average, if it decides anew about its jump key at each change.
    fn until_new_key(&self, place: usize) -> Option<f64> {
        let is_drawn = !self.in_order && self.list.len() > 1;
        is_drawn.then(|| self.list[place].1.mean())
    }

    /// Returns the place of the first profile.
    fn first(&self, dice: &mut Dice) -> usize {
        if self.in_order { 0 } else { self.draw(dice) }
    }

    /// Returns the place of the profile after another one.
    fn next(&self, place: usize, dice: &mut Dice) -> usize {
        if self.in_order {
            (place + 1) % self.list.len()
        } else {
            self.draw(dice)
        }
    }

    /// Draws a profile by how often each is used.
    fn draw(&self, dice: &mut Dice) -> usize {
        let mut left = dice.roll() * self.total;
        let mut places = self.list.iter().map(|(weight, _)| {
            left -= weight;
            left
        });
        places.position(|left| left < 0.0).unwrap_or_default()
    }

    /// Returns for how long the bot now keeps a profile, which is for good if there is no other one or no time.
    fn time(&self, place: usize, dice: &mut Dice) -> f64 {
        let time = self.list[place].1;
        if self.list.len() > 1 {
            endless(dice.within(time))
        } else {
            f64::INFINITY
        }
    }
}

/// Returns how long a timer lasts. The engine of both games sets none for a time of 0, and any other one ends in the next frame at the earliest, also if
/// it is set at the end of the last one (docs/game-logic.md).
fn endless(time: f64) -> f64 {
    if time > 0.0 {
        time.max(SIMULATION.play.beat)
    } else {
        f64::INFINITY
    }
}

/// A bot that jumps and falls.
struct Body<'a> {
    /// How it moves.
    movement: &'a Movement,
    /// When it last jumped or was pushed up.
    since: f64,
    /// Its flight since then.
    fall: Fall,
    /// How a timer pushes it up, if one does.
    push: Option<&'a Boost>,
}

impl<'a> Body<'a> {
    /// Returns a bot that stands, if it falls at all and its jumps lead up. A timer may also push it up.
    fn new(movement: &'a Movement, push: Option<&'a Boost>) -> Option<Self> {
        let Range { min, max } = movement.jump_speed;
        let leads_up = min >= 0.0 && max > 0.0;
        let fall = Fall::new(movement, 0.0, 0.0);
        let fall = fall.filter(|_| !movement.floats() && leads_up)?;
        Some(Self {
            movement,
            since: 0.0,
            fall,
            push: push.filter(|push| push.beat.is_some()),
        })
    }

    /// Returns when it lands after its last jump.
    fn lands(&self) -> f64 {
        self.since + self.fall.time()
    }

    /// Lets it jump from the ground or in the air.
    fn jump(&mut self, now: f64, dice: &mut Dice) {
        (self.fall.height, self.fall.speed) = if now < self.lands() {
            let own = self.movement.jump_speed.max;
            let speed = self.movement.air_jumps.map_or(own, |jumps| jumps.speed);
            (self.fall.height_after(now - self.since), speed)
        } else {
            (0.0, dice.within(self.movement.jump_speed))
        };
        self.since = now;
    }

    /// Returns when the timer that starts now tries to push it up, which is never without one.
    fn next_push(&self, now: f64, dice: &mut Dice) -> f64 {
        let pause = |push: &Boost| now + endless(dice.within(push.pause));
        self.push.map_or(f64::INFINITY, pause)
    }

    /// Lets the timer try to push it up, which may need the ground, and tells whether it did.
    fn try_push(&mut self, now: f64, dice: &mut Dice) -> bool {
        let Some(push) = self.push else {
            return false;
        };
        let comes = dice.roll() < push.beat.unwrap_or_default();
        let is_pushed = comes && (push.in_air || self.lands() <= now);
        if is_pushed {
            let height = self.fall.height_after(now - self.since);
            (self.fall.height, self.fall.speed) = (height.max(0.0), push.speed);
            self.since = now;
        }
        is_pushed
    }
}

/// The jumps of a bot in some time.
struct Counted {
    /// How often it jumped with each movement profile.
    jumps: Vec<f64>,
    /// The time.
    time: f64,
}

/// Counts the jumps of a bot by the timers of the game (`AB_M_BOT`, offsets 24791 to 25141 and 85732 to 86070). Each change of the
/// movement profile starts the timer anew, and so does each landing from `GameVersion` 2.2 on. Before that, the timer runs on in the
/// air, where a try does nothing without a jump that is left, or if the bot was pushed up and has not jumped itself.
fn by_timers(tries: &[Option<Tries>], stays: &Stays, body: Body, events: usize) -> Counted {
    let mut jumps = vec![0.0; tries.len()];
    let time = play_timers(tries, stays, body, events, |place, _| jumps[place] += 1.0);
    Counted { jumps, time }
}

/// Plays so many ends of the timers of a bot and landings, notes the profile and the time of each jump, and returns how long that was.
/// If a try to jump ends together with that of a push, the push comes first, because its timer has begun anew less often.
fn play_timers(
    tries: &[Option<Tries>],
    stays: &Stays,
    mut body: Body,
    most: usize,
    mut note: impl FnMut(usize, f64),
) -> f64 {
    let mut dice = Dice(0);
    let mut place = stays.first(&mut dice);
    let mut now = 0.0;
    let mut done = 0;
    let mut is_up = false;
    let mut events = 0;
    let mut push = body.next_push(now, &mut dice);
    while events < most {
        let end = now + stays.time(place, &mut dice);
        let pause = |done: u32, dice: &mut Dice| {
            let pauses = tries[place].map_or([Range::default(); 2], |tries| tries.pauses);
            endless(dice.within(pauses[usize::from(done > 0)]))
        };
        let mut due = now + pause(done, &mut dice);
        while events < most {
            events += 1;
            let lands = if is_up { body.lands() } else { f64::INFINITY };
            let next = due.min(lands).min(push).min(end);
            if next == f64::INFINITY {
                return now;
            }
            now = next;
            if now >= end {
                break;
            }
            if lands <= due.min(push) {
                (done, is_up) = (0, false);
                if tries[place].is_some_and(|tries| tries.restarts) {
                    due = now + pause(done, &mut dice);
                }
                continue;
            }
            if push <= due + AIMBEAST.common_lifts.rounding {
                is_up |= body.try_push(push, &mut dice);
                push = body.next_push(push, &mut dice);
                continue;
            }
            let can_jump = |tries: &Tries| match done {
                0 => !is_up,
                done => done <= tries.air_jumps,
            };
            let tries = tries[place].filter(can_jump);
            if tries.is_some_and(|tries| dice.roll() < tries.chance) {
                body.jump(now, &mut dice);
                note(place, now);
                done += 1;
                is_up = true;
            }
            due = now + pause(done, &mut dice);
        }
        place = stays.next(place, &mut dice);
    }
    now
}

/// Tells whether a bot that a timer pushes up only jumps by itself at first. From some moment on, it always lands after its last
/// try and before the next push then, so it jumps in the first half of a long time and never in the second one.
pub(crate) fn only_at_start(
    tries: &[Option<Tries>],
    stays: &Stays,
    (movement, push): (&Movement, Option<&Boost>),
) -> bool {
    let body = Body::new(movement, push).filter(|body| body.push.is_some());
    let events = AIMBEAST.jump_counts.events.into_iter().max();
    let Some((body, events)) = body.zip(events) else {
        return false;
    };
    let mut last = None;
    let time = play_timers(tries, stays, body, events, |_, now| last = Some(now));
    last.is_some_and(|last| last < time / 2.0)
}

/// How a bot of the neutral scenario holds its jump key.
struct Hand {
    /// Whether it holds the key.
    is_held: bool,
    /// When it decides again.
    due: f64,
    /// Whether the jump key had the last turn, if it takes turns with another one.
    had_turn: bool,
    /// Whether it makes the pause between two keys.
    is_pausing: bool,
    /// Whether the bot has jumped since the key was last up on the ground, so that it cannot jump from there.
    is_used: bool,
    /// Whether the bot has jumped since the key was last up, so that it cannot jump in the air.
    is_locked: bool,
    /// How many jumps in the air are left.
    left: u32,
}

impl Hand {
    /// Decides about the key at some time.
    fn decide(&mut self, jumps: Option<Jumps>, now: f64, dice: &mut Dice) {
        let Some(Jumps { interval, held }) = jumps else {
            (self.is_held, self.due) = (false, f64::INFINITY);
            return;
        };
        let time = match held {
            Held::ByChance(chance) => {
                self.is_held = dice.roll() < chance;
                interval
            }
            Held::InTurns { pause } if !self.is_pausing && pause.max > 0.0 => {
                (self.is_held, self.is_pausing) = (false, true);
                pause
            }
            Held::InTurns { .. } => {
                self.had_turn = !self.had_turn;
                (self.is_held, self.is_pausing) = (self.had_turn, false);
                interval
            }
        };
        self.due = now + endless(dice.within(time));
    }

    /// Passes over the decisions that do nothing, because the bot is in the air without a jump left until some time. The last ones
    /// before that still come. With a fixed interval, also one that is always shorter than a frame, this leaves the key like all decisions would.
    fn pass(&mut self, jumps: Option<Jumps>, until: f64, dice: &mut Dice) {
        let Some(Jumps {
            interval,
            held: Held::ByChance(chance),
        }) = jumps
        else {
            return;
        };
        let time = endless(interval.max);
        let passed = ((until - self.due) / time).floor() - 1.0;
        let is_fixed = interval.min > 0.0 && endless(interval.min) == time;
        if self.left == 0 && is_fixed && passed.is_finite() && passed >= 1.0 {
            self.due += passed * time;
            self.is_locked &= dice.roll() < chance.power(passed);
        }
    }

    /// Keeps the key as it is for a time, and returns how often the bot jumps in it (`FUN_14120cfc0`).
    fn keep(&mut self, [mut now, end]: [f64; 2], body: &mut Body, dice: &mut Dice) -> f64 {
        if !self.is_held {
            self.is_locked = false;
            self.is_used &= body.lands() >= end;
            return 0.0;
        }
        let mut jumps = 0.0;
        loop {
            if body.lands() <= now && !self.is_used {
                self.left = body.movement.air_jumps.map_or(0, |jumps| jumps.count);
            } else if body.lands() > now && self.left > 0 && !self.is_locked {
                self.left -= 1;
            } else if !self.is_used && body.lands() < end {
                now = body.lands();
                continue;
            } else {
                return jumps;
            }
            body.jump(now, dice);
            jumps += 1.0;
            (self.is_used, self.is_locked) = (!body.movement.keeps_jumping, true);
        }
    }
}

/// Counts the jumps of a bot by its key in the neutral scenario. It decides about the key after each interval, also in the
/// air, and at once after a change of its pattern, unless the patterns follow each other in their order. A push from the ground
/// leaves it all of its jumps in the air.
fn by_keys(keys: &[Option<Jumps>], stays: &Stays, mut body: Body, time: f64) -> Vec<f64> {
    let mut dice = Dice(0);
    let mut jumps = vec![0.0; keys.len()];
    let mut place = stays.first(&mut dice);
    let most = body.movement.air_jumps.map_or(0, |jumps| jumps.count);
    let mut now = 0.0;
    let mut hand = Hand {
        is_held: false,
        due: 0.0,
        had_turn: false,
        is_pausing: true,
        is_used: false,
        is_locked: false,
        left: most,
    };
    let mut push = body.next_push(now, &mut dice);
    while now < time {
        let end = (now + stays.time(place, &mut dice)).min(time);
        while now < end {
            hand.pass(keys[place], body.lands().min(push).min(end), &mut dice);
            if hand.due <= now {
                hand.decide(keys[place], now, &mut dice);
            }
            if push <= now {
                let stands = body.lands() <= now;
                if body.try_push(now, &mut dice) && stands {
                    hand.left = most;
                }
                push = body.next_push(now, &mut dice);
            }
            let next = hand.due.min(push).min(end);
            jumps[place] += hand.keep([now, next], &mut body, &mut dice);
            now = next;
        }
        let last = place;
        place = stays.next(place, &mut dice);
        let goes_on = place == last || (stays.in_order && hand.due.is_finite());
        if !goes_on {
            (hand.due, hand.is_pausing) = (now, true);
        }
    }
    jumps
}

/// Tells whether two numbers of random jumps differ by no more than their standard deviation.
fn is_by_chance(one: f64, other: f64) -> bool {
    (one - other).whole_power(2) <= one + other
}

/// Changes the intervals after which a bot decides about its jump key until it jumps as often as in the game with each of its
/// movement profiles. The flights count too, also those after a push by a timer, because the bot loses its tries there, and its key
/// goes on. The bot may keep its profiles for another time in the game than in the neutral scenario, so both come with their own ones, the
/// game first. A profile with which it never jumps in the game leaves the key up.
pub(crate) fn fit(
    tries: &[Option<Tries>],
    stays: [&Stays; 2],
    (movement, push): (&Movement, Option<&Boost>),
    keys: &mut [Option<Jumps>],
) {
    let key = format!("{tries:?} {stays:?} {movement:?} {push:?} {keys:?}");
    let found = KEYS.get(key, || {
        let mut keys = keys.to_vec();
        find_keys(tries, stays, (movement, push), &mut keys);
        keys
    });
    keys.clone_from_slice(&found);
}

/// Does the work of [`fit`] for a bot that has not come before.
fn find_keys(
    tries: &[Option<Tries>],
    stays: [&Stays; 2],
    (movement, push): (&Movement, Option<&Boost>),
    keys: &mut [Option<Jumps>],
) {
    let mut wanted = Vec::new();
    for events in AIMBEAST.jump_counts.events {
        wanted = approach(tries, stays, (movement, push), keys, events);
    }
    for (jumps, wanted) in keys.iter_mut().zip(wanted) {
        if let Some(jumps) = jumps.as_mut().filter(|_| wanted == 0.0) {
            jumps.held = Held::ByChance(0.0);
        }
    }
}

/// Changes the intervals like [`fit`] by the jumps in so many events, until some rounds in a row bring no improvement. Returns the jumps with each profile in
/// the game, or none if the bot never lands.
fn approach(
    tries: &[Option<Tries>],
    [in_game, stays]: [&Stays; 2],
    (movement, push): (&Movement, Option<&Boost>),
    keys: &mut [Option<Jumps>],
    events: usize,
) -> Vec<f64> {
    let Some(body) = Body::new(movement, push) else {
        return Vec::new();
    };
    let wanted = by_timers(tries, in_game, body, events);
    let mut best = (f64::INFINITY, keys.to_vec());
    let mut worse = 0;
    for _ in 0..AIMBEAST.jump_read.rounds {
        let Some(body) = Body::new(movement, push) else {
            break;
        };
        let found = by_keys(keys, stays, body, wanted.time);
        let pairs = || wanted.jumps.iter().copied().zip(found.iter().copied());
        let error = pairs().map(|(wanted, found)| (wanted - found).abs()).sum();
        if error < best.0 {
            (best, worse) = ((error, keys.to_vec()), 0);
        } else {
            worse += 1;
        }
        let is_same = pairs().all(|(wanted, found)| is_by_chance(wanted, found));
        if is_same || worse == AIMBEAST.jump_counts.worse_rounds {
            break;
        }
        let last = keys.to_vec();
        for (place, (jumps, pair)) in keys.iter_mut().zip(pairs()).enumerate() {
            correct(jumps, pair, stays.until_new_key(place));
        }
        if *keys == last[..] {
            break;
        }
    }
    keys.clone_from_slice(&best.1);
    wanted.jumps
}

/// The timer and the chance with which a bot tries to jump with one of its movement profiles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Timer {
    /// Time between two tries.
    pub(crate) time: f64,
    /// Chance of each.
    pub(crate) chance: f64,
    /// Whether the bot still jumps less often than in the neutral scenario.
    pub(crate) is_rarer: bool,
}

/// The timers of all movement profiles of a bot.
pub(crate) struct Timers<'a> {
    /// The name of each profile and its timer, if the bot jumps with it.
    list: Vec<(&'a str, Option<Timer>)>,
}

impl<'a> Timers<'a> {
    /// Finds the timers with which a bot jumps as often in the game as in the neutral scenario. Those of a bot that also uses a
    /// jetpack or pushes itself up only follow the rules without flights.
    pub(crate) fn new(bot: &'a Bot) -> Self {
        let patterns = || bot.patterns.iter().map(|pattern| &pattern.value);
        let movement = &bot.character.movement;
        let air_jumps = movement.air_jumps.map_or(0, |jumps| jumps.count);
        let mut own = Vec::from_iter(patterns().map(|pattern| {
            tries(pattern, bot).map(|[time, chance]| Tries {
                timer: time,
                chance,
                air_jumps,
                swap_time: None,
                pauses: [Range::new(time, time); 2],
                restarts: false,
            })
        }));
        let is_plain = Way::new(bot) == Way::Tries && movement.jetpack.is_none();
        let rarer = if is_plain && boosts::jumped(bot).is_none() {
            let rarer;
            (own, rarer) = found_timers(own, bot);
            rarer
        } else {
            vec![false; own.len()]
        };
        let timers = own.into_iter().zip(rarer).map(|(tries, is_rarer)| {
            tries.map(|Tries { timer, chance, .. }| Timer {
                time: timer,
                chance,
                is_rarer,
            })
        });
        Self {
            list: patterns()
                .map(|pattern| pattern.name.as_str())
                .zip(timers)
                .collect(),
        }
    }

    /// Returns the timer of a movement profile.
    pub(crate) fn of(&self, pattern: &Pattern) -> Option<Timer> {
        let mut list = self.list.iter();
        list.find(|(name, _)| *name == pattern.name)?.1
    }
}

/// Returns the tries of a bot after [`fit_timers`] for all numbers of events, and with which movement profiles it still jumps less often. Lists of targets
/// have the same bot again and again, so each one is only worked out once.
fn found_timers(own: Vec<Option<Tries>>, bot: &Bot) -> (Vec<Option<Tries>>, Vec<bool>) {
    let stays = Stays::new(&bot.patterns, bot.pattern_time, bot.patterns_in_order);
    let keys = Vec::from_iter(bot.patterns.iter().map(|pattern| pattern.value.jumps));
    let movement = &bot.character.movement;
    if own.iter().all(Option::is_none) && keys.iter().all(Option::is_none) {
        let rarer = vec![false; own.len()];
        return (own, rarer);
    }
    TIMERS.get(format!("{own:?} {stays:?} {keys:?} {movement:?}"), || {
        let mut own = own;
        let events = AIMBEAST.jump_counts.events.into_iter();
        let rarer = events
            .map(|events| fit_timers(&mut own, bot, events))
            .last();
        (own, rarer.unwrap_or_default())
    })
}

/// Changes the chances and the times of the tries of a bot until it jumps as often in so many events as in the neutral scenario with
/// each movement profile, or a round brings no improvement. Tells with which ones it still jumps less often.
fn fit_timers(own: &mut [Option<Tries>], bot: &Bot, events: usize) -> Vec<bool> {
    let movement = &bot.character.movement;
    let stays = Stays::new(&bot.patterns, bot.pattern_time, bot.patterns_in_order);
    let keys = Vec::from_iter(bot.patterns.iter().map(|pattern| pattern.value.jumps));
    let mut wanted: Option<Counted> = None;
    let mut best = (f64::INFINITY, own.to_vec(), vec![false; own.len()]);
    for _ in 0..AIMBEAST.jump_read.rounds {
        let Some((body, other)) = Body::new(movement, None).zip(Body::new(movement, None)) else {
            break;
        };
        let found = by_timers(own, &stays, body, events);
        let wanted = wanted.get_or_insert_with(|| Counted {
            jumps: by_keys(&keys, &stays, other, found.time),
            time: found.time,
        });
        let scale = wanted.time / found.time;
        let found = found.jumps.iter().map(|jumps| jumps * scale);
        let pairs = Vec::from_iter(wanted.jumps.iter().copied().zip(found));
        let error = pairs
            .iter()
            .map(|(wanted, found)| (wanted - found).abs())
            .sum();
        if error >= best.0 {
            break;
        }
        let is_rarer =
            |(wanted, found): &(f64, f64)| found < wanted && !is_by_chance(*wanted, *found);
        best = (error, own.to_vec(), pairs.iter().map(is_rarer).collect());
        if pairs
            .iter()
            .all(|(wanted, found)| is_by_chance(*wanted, *found))
        {
            break;
        }
        let last = own.to_vec();
        for ((tries, pair), (_, stay)) in own.iter_mut().zip(&pairs).zip(&stays.list) {
            let stay = (stays.list.len() > 1 && stay.max > 0.0).then(|| stay.mean());
            correct_tries(tries, *pair, stay);
        }
        if *own == last[..] {
            break;
        }
    }
    own.copy_from_slice(&best.1);
    best.2
}

/// Changes the chance of a try halfway to the one that leads to as many jumps. If it would be too high, one more try fits into the
/// time for which the bot keeps the profile, or the time gets shorter if it keeps it for good. A bot that is sure to jump
/// at each try needs no change.
fn correct_tries(tries: &mut Option<Tries>, (wanted, found): (f64, f64), stay: Option<f64>) {
    let own = tries.as_mut().filter(|tries| tries.chance < 1.0);
    let Some(tries) = own.filter(|_| found > 0.0 && !is_by_chance(wanted, found)) else {
        return;
    };
    let most = 1.0 - AIMBEAST.common_lifts.rounding;
    let chance = tries.chance.midpoint(tries.chance * wanted / found);
    if chance > most {
        let shorter = stay.map_or(tries.timer * tries.chance / chance, |stay| {
            stay / ((stay / tries.timer).round() + 0.5)
        });
        let time = shorter.max(AIMBEAST.common_lifts.shortest_jump);
        (tries.timer, tries.pauses) = (time, [Range::new(time, time); 2]);
    }
    tries.chance = chance.min(most);
}

/// Changes an interval halfway to the one that leads to as many jumps. A bot that jumps at each landing needs none. One that keeps its profile
/// for less than the interval until it decides anew only jumps less often by a lower chance.
fn correct(jumps: &mut Option<Jumps>, (wanted, found): (f64, f64), until_new_key: Option<f64>) {
    let own = jumps
        .as_mut()
        .filter(|jumps| jumps.held != Held::ByChance(1.0));
    if let Some(jumps) = own
        && wanted > 0.0
        && found > 0.0
        && !is_by_chance(wanted, found)
    {
        let time = jumps.interval.mean();
        let is_too_short = found > wanted && until_new_key.is_some_and(|stay| stay <= time);
        if let Held::ByChance(chance) = &mut jumps.held
            && is_too_short
        {
            *chance = chance.midpoint(*chance * wanted / found);
        } else {
            let time = time.midpoint(time * found / wanted);
            jumps.interval = Range::new(time, time);
        }
    }
}
