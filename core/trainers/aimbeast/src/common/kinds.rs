//! What the kinds of bots of a scenario have in common.

#[cfg(test)]
mod tests;

use contracts::scenario::BotKind;
use contracts::scenario::profiles::Bot;

/// Returns what is most common among the bots for something that all of them share, and whether others say something else. The weights of all bots
/// that say the same count together. Of several that are equally common, it is the one of the first bot.
pub(crate) fn shared<T: Copy + PartialEq>(
    kinds: &[&BotKind],
    get: impl Fn(&Bot) -> T,
) -> Option<(T, bool)> {
    let known = kinds
        .iter()
        .filter_map(|kind| Some((kind.weight, get(&kind.profile.as_ref()?.value))));
    let known: Vec<_> = known.collect();
    let weight = |value: T| {
        known
            .iter()
            .filter(|(_, other)| *other == value)
            .map(|(weight, _)| weight)
            .sum::<f64>()
    };
    let all = known.iter().map(|(_, value)| (weight(*value), *value));
    let heavier = |best: (f64, T), next: (f64, T)| if next.0 > best.0 { next } else { best };
    let (_, best) = all.reduce(heavier)?;
    Some((best, known.iter().any(|(_, other)| *other != best)))
}
