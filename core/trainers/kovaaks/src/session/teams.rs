//! Tells who plays with whom, and so whom somebody can hurt.

use crate::common::teams::{Roster, Teams};
use support::settings::Settings;

/// Tells whether a bot is in the player's team in all of its slots.
pub(crate) fn is_mate(top: &Settings, roster: &Roster, name: &str) -> bool {
    let player = Teams::of(top.text("PlayerTeam"));
    player != Teams(0) && roster.teams(name).all(|team| team == player)
}

/// Tells whether a bot has another team than one of the others, whom it can only hurt and push then. One
/// without a team is nobody's mate.
pub(crate) fn has_enemies<'a>(
    roster: &Roster,
    name: &str,
    mut others: impl Iterator<Item = &'a str>,
) -> bool {
    let own = roster.teams(name);
    others.any(|other| {
        let mut teams = roster.teams(other);
        teams.any(|team| own.clone().any(|own| own == Teams(0) || own != team))
    })
}
