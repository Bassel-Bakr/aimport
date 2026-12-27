//! Works out how often a bot takes its movement profiles if some have a cooldown.
//!
//! The game draws a place in the list of the profiles that have no cooldown at that time, but then takes the profile at
//! that place in the list of all. The neutral scenario only knows weights, so the changes are played, and the weights
//! become the shares of them (docs/porting-followup.md, C-055). In a fixed order, a cooldown does nothing.
//!
//! Without repeats, each profile comes once before any comes again, so all of them come equally often.

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use contracts::scenario::profiles::{Bot, Range};
use physics::heights::dice::Dice;
use support::settings::Settings;

/// Reason for a movement profile with a cooldown.
const EARLY: &str = "its cooldown only changes how often it comes";

/// Reason for movement profiles that each come once before any comes again.
const REPEATS: &str = "it may come again before all others came";

/// Setting for whether a movement profile can come again before the others came.
const REPEAT: &str = "RepeatDodgeProfileEntries";

/// A movement profile while the changes are played.
#[derive(Debug, Clone, Copy)]
struct Entry {
    /// How often it is drawn compared to the others.
    weight: f64,
    /// How long it lasts.
    time: Range,
    /// How long it cannot come back after its end.
    cooldown: f64,
}

/// Changes how often a bot takes its movement profiles by their cooldowns. The settings of these profiles are in the order
/// of the patterns.
pub(crate) fn apply(bot: &mut Bot, profile: &Settings, dodges: &[Settings]) {
    let weights: f64 = bot.patterns.iter().map(|it| it.value.weight).sum();
    if bot.patterns_in_order || bot.patterns.len() < 2 || weights <= 0.0 {
        forget(bot);
        return;
    }
    if !profile.flag(REPEAT) {
        forget(bot);
        take_turns(bot);
        return;
    }
    let usual = bot.pattern_time;
    let entries = bot.patterns.iter().zip(dodges);
    let entries = entries.map(|(pattern, dodge)| Entry {
        weight: pattern.value.weight,
        time: pattern.value.time.unwrap_or(usual),
        cooldown: dodge.number("CooldownTime").unwrap_or_default(),
    });
    let entries: Vec<_> = entries.collect();
    if entries.iter().all(|entry| entry.cooldown <= 0.0) {
        return;
    }
    let changes = play(&entries);
    for (index, pattern) in bot.patterns.iter_mut().enumerate() {
        let count = changes.iter().filter(|change| **change == index).count();
        pattern.value.weight = weights * count as f64 / changes.len() as f64;
    }
}

/// Lets all movement profiles of a bot that have a weight come once before any comes again, and so equally often.
fn take_turns(bot: &mut Bot) {
    bot.patterns_once = bot.patterns.iter().map(|it| it.value.weight).collect();
    for pattern in &mut bot.patterns {
        if pattern.value.weight > 0.0 {
            pattern.value.weight = 1.0;
            pattern.caveats.push(REPEATS);
        }
    }
}

/// Forgets the reason for the cooldowns of a bot, which change nothing or are kept.
fn forget(bot: &mut Bot) {
    for pattern in &mut bot.patterns {
        pattern.caveats.retain(|caveat| *caveat != EARLY);
    }
}

/// Plays the changes of a bot, and returns which movement profile it takes at each.
fn play(entries: &[Entry]) -> Vec<usize> {
    let mut dice = Dice(KOVAAKS.movement_cooldowns.seed);
    let mut waits = vec![0.0_f64; entries.len()];
    let mut changes = Vec::with_capacity(KOVAAKS.movement_cooldowns.changes);
    let mut index = 0;
    for _ in 0..KOVAAKS.movement_cooldowns.changes {
        index = draw(entries, &waits, &mut dice).unwrap_or(index);
        let Entry { time, cooldown, .. } = entries[index];
        let time = dice.span([time.min, time.max]);
        for wait in &mut waits {
            *wait -= time;
        }
        waits[index] = cooldown;
        changes.push(index);
    }
    changes
}

/// Draws a place by weight in the list of the movement profiles that don't have to wait, or in that of all if every one
/// has to. Returns none if nothing in that list has a weight, and the bot keeps its profile.
fn draw(entries: &[Entry], waits: &[f64], dice: &mut Dice) -> Option<usize> {
    let any = waits.iter().any(|wait| *wait <= 0.0);
    let all = entries.iter().zip(waits);
    let free = all.filter(|(_, wait)| !any || **wait <= 0.0);
    let weights = free.map(|(entry, _)| entry.weight);
    let mut left = dice.roll() * weights.clone().sum::<f64>();
    let places = weights.enumerate().filter(|(_, weight)| *weight > 0.0);
    let mut last = None;
    for (place, weight) in places {
        last = Some(place);
        left -= weight;
        if left < 0.0 {
            break;
        }
    }
    last
}
