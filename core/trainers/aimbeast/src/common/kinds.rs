//! What the kinds of bots of a scenario have in common.

use contracts::scenario::BotKind;
use contracts::scenario::profiles::Bot;

/// Returns what the most common bot says about something that all bots share, and
/// whether others say something else.
pub(crate) fn shared<T: Copy + PartialEq>(
    kinds: &[&BotKind],
    get: impl Fn(&Bot) -> T,
) -> Option<(T, bool)> {
    let known = kinds
        .iter()
        .filter_map(|kind| Some((kind.weight, get(&kind.profile.as_ref()?.value))));
    let known: Vec<_> = known.collect();
    let heavier = |best: (f64, T), next: (f64, T)| if next.0 > best.0 { next } else { best };
    let (_, best) = known.iter().copied().reduce(heavier)?;
    Some((best, known.iter().any(|(_, other)| *other != best)))
}
