//! Tells who plays with whom, and so whom somebody can hurt.

use crate::common::teams::{Teams, slot_teams};
use crate::file::profiles::Profiles;
use support::settings::Settings;

/// Tells whether a bot is in the player's team in all of its slots.
pub(crate) fn is_mate(top: &Settings, profiles: &Profiles, name: &str) -> bool {
    let player = Teams::of(top.text("PlayerTeam"));
    let mut teams = slot_teams(top, profiles, name).into_iter();
    player != Teams(0) && teams.all(|team| team == player)
}

/// Tells whether a bot has another team than one of the others, whom it can only hurt and push then. One
/// without a team is nobody's mate.
pub(crate) fn has_enemies<'a>(
    top: &Settings,
    profiles: &Profiles,
    name: &str,
    mut others: impl Iterator<Item = &'a str>,
) -> bool {
    let own = slot_teams(top, profiles, name);
    others.any(|other| {
        let mut teams = slot_teams(top, profiles, other).into_iter();
        teams.any(|team| own.iter().any(|own| *own == Teams(0) || *own != team))
    })
}
