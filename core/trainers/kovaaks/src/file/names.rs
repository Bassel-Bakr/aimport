//! Lists of names, and what kind of file a name leads to.

use support::settings::{Settings, parse_signed};

/// Returns the items of a list that are not empty.
pub(crate) fn split_names(list: &str) -> Vec<&str> {
    list.split(';').filter(|name| !name.is_empty()).collect()
}

/// Splits a name from its extension, if it has one of the given ones.
pub(crate) fn split_extension<'a>(name: &'a str, extensions: &[&str]) -> (&'a str, &'a str) {
    name.rsplit_once('.')
        .filter(|(_, found)| extensions.iter().any(|e| e.eq_ignore_ascii_case(found)))
        .unwrap_or((name, ""))
}

/// Gives each entry of a list the chance with which the game takes it, if some weights are below 0. The game takes the weights from a random part
/// of their sum, and stops at the first entry after which 0 or less is left (0x1410a63e0).
fn share(entries: &mut [(&str, f64)]) {
    if entries.iter().all(|(_, weight)| *weight >= 0.0) {
        return;
    }
    let sum: f64 = entries.iter().map(|(_, weight)| weight).sum();
    let (least, most) = (sum.min(0.0), sum.max(0.0));
    let (mut taken, mut before) = (0.0, least);
    for (_, weight) in entries {
        taken += *weight;
        let until = before.max(taken.min(most));
        *weight = until - before;
        before = until;
    }
}

/// Returns the names in a list with their weights. Names without a usable
/// weight have the weight 1, and those with the weight 0 are left out, unless
/// that leaves none.
pub(crate) fn weighted<'a>(
    profile: &'a Settings,
    names: &str,
    weights: &str,
) -> Vec<(&'a str, f64)> {
    let weights = profile.text(weights).split(';');
    let weights = weights.map(|weight| parse_signed(weight).unwrap_or(1.0));
    let names = profile.text(names).split(';');
    let names = names.zip(weights.chain(std::iter::repeat(1.0)));
    let mut entries: Vec<_> = names.filter(|(name, _)| !name.is_empty()).collect();
    share(&mut entries);
    if entries.iter().all(|(_, weight)| *weight == 0.0) {
        entries.iter_mut().for_each(|(_, weight)| *weight = 1.0);
    }
    entries.retain(|(_, weight)| *weight > 0.0);
    entries
}
