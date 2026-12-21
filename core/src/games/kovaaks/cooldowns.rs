//! Works out how often a bot takes its movement profiles if some have a cooldown.
//!
//! A profile with a cooldown cannot come again for that time after it ends, unless all others have to
//! wait too. The model only knows weights and a fixed order, so the changes are played, and the
//! weights become the shares of them. Profiles that always follow each other in the same way become a
//! fixed order (docs/porting-followup.md, C-055).

use crate::heights::dice::Dice;
use crate::model::profiles::{Bot, Range};
use crate::settings::Settings;

/// Reason for a movement profile with a cooldown.
const EARLY: &str = "it may come back before the end of its cooldown";

/// Number of changes that are played.
const CHANGES: usize = 20_000;

/// Seed of the dice.
const SEED: u64 = 55;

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

/// Changes how often a bot takes its movement profiles by their cooldowns, or their order. The settings
/// of these profiles are in the order of the patterns.
pub(super) fn apply(bot: &mut Bot, profile: &Settings, dodges: &[Settings]) {
    if bot.patterns_in_order && bot.patterns.len() > 1 {
        return;
    }
    let counts = profile.flag("RepeatDodgeProfileEntries") && bot.patterns.len() > 1;
    let weights: f64 = bot.patterns.iter().map(|it| it.value.weight).sum();
    if !counts || weights <= 0.0 {
        forget(bot);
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
    if let Some(order) = order(&changes, entries.len()) {
        let mut patterns = bot.patterns.clone();
        for (place, index) in patterns.iter_mut().zip(order) {
            place.clone_from(&bot.patterns[index]);
        }
        bot.patterns = patterns;
        bot.patterns_in_order = true;
        forget(bot);
        return;
    }
    for (index, pattern) in bot.patterns.iter_mut().enumerate() {
        let count = changes.iter().filter(|change| **change == index).count();
        pattern.value.weight = weights * count as f64 / changes.len() as f64;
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
    let mut dice = Dice(SEED);
    let mut waits = vec![0.0_f64; entries.len()];
    let mut changes = Vec::with_capacity(CHANGES);
    for _ in 0..CHANGES {
        let index = draw(entries, &waits, &mut dice);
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

/// Draws a movement profile by its weight from those that do not have to wait, or from all if every one
/// has to.
fn draw(entries: &[Entry], waits: &[f64], dice: &mut Dice) -> usize {
    let can_come = |index: usize| waits[index] <= 0.0 && entries[index].weight > 0.0;
    let any = (0..entries.len()).any(can_come);
    let weight = |index: usize| {
        let counts = !any || can_come(index);
        if counts { entries[index].weight } else { 0.0 }
    };
    let sum: f64 = (0..entries.len()).map(weight).sum();
    let mut left = dice.roll() * sum;
    let mut last = 0;
    for index in (0..entries.len()).filter(|index| weight(*index) > 0.0) {
        last = index;
        left -= weight(index);
        if left < 0.0 {
            break;
        }
    }
    last
}

/// Returns the order of movement profiles that follow each other in the same way at every change, from
/// the first one on.
fn order(changes: &[usize], count: usize) -> Option<Vec<usize>> {
    let start = changes.iter().position(|change| *change == 0)?;
    let round = changes.get(start..start + count)?.to_vec();
    let has_all = (0..count).all(|index| round.contains(&index));
    let expected = round.iter().cycle();
    let mut pairs = changes[start..].iter().zip(expected);
    (has_all && pairs.all(|(change, next)| change == next)).then_some(round)
}

#[cfg(test)]
mod tests {
    use super::{Entry, order, play};
    use crate::model::profiles::Range;

    /// Builds a movement profile that lasts from one time to another.
    fn entry(weight: f64, min: f64, max: f64, cooldown: f64) -> Entry {
        Entry {
            weight,
            time: Range::new(min, max),
            cooldown,
        }
    }

    /// Returns the share of the changes to the first of several movement profiles.
    fn first_share(entries: &[Entry]) -> f64 {
        let changes = play(entries);
        changes.iter().filter(|it| **it == 0).count() as f64 / changes.len() as f64
    }

    /// Two profiles whose cooldowns are over just before the other one ends take turns.
    #[test]
    fn long_cooldowns_make_an_order() {
        let entries = [entry(1.0, 10.0, 14.0, 10.0); 2];
        assert_eq!(order(&play(&entries), 2), Some(vec![0, 1]));
        let free = [entry(1.0, 10.0, 14.0, 0.0); 2];
        assert_eq!(order(&play(&free), 2), None);
    }

    /// A profile with a cooldown comes less often, one without comes by its weight, and if all have
    /// to wait, the cooldowns do not count.
    #[test]
    fn cooldowns_make_profiles_rare() {
        let other = entry(1.0, 1.0, 1.0, 0.0);
        let free = first_share(&[other, other]);
        assert!((free - 0.5).abs() < 0.02, "{free}");
        let once = first_share(&[entry(1.0, 1.0, 1.0, 0.5), other]);
        assert!((once - 1.0 / 3.0).abs() < 0.02, "{once}");
        let twice = first_share(&[entry(1.0, 1.0, 1.0, 1.5), other]);
        assert!((twice - 0.25).abs() < 0.02, "{twice}");
        let all = first_share(&[entry(3.0, 1.0, 1.0, 100.0), entry(1.0, 1.0, 1.0, 100.0)]);
        assert!((all - 0.75).abs() < 0.02, "{all}");
    }

    /// A profile without a weight never comes, even if all others have to wait.
    #[test]
    fn profiles_without_a_weight_never_come() {
        let entries = [entry(0.0, 1.0, 1.0, 0.0), entry(1.0, 1.0, 1.0, 9.0)];
        assert_eq!(first_share(&entries), 0.0);
    }
}
