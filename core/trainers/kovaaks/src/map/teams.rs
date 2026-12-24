//! Reads the teams of the player and the bots, which decide where they appear and whom they hurt.

use crate::common::slots;
use crate::file::profiles::Profiles;
use crate::map::read::Place;
use support::settings::{Settings, parse_number};

/// Some teams, with a bit for each one. The first team has the lowest bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Teams(pub(crate) u32);

impl Teams {
    /// Reads the number of a team, where 0 is no team.
    pub(crate) fn of(number: &str) -> Self {
        match parse_number(number).unwrap_or_default() as u32 {
            number @ 1..=32 => Self(1 << (number - 1)),
            _ => Self(0),
        }
    }

    /// Adds other teams.
    fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Tells whether one of the teams may use a place. Who has no team may use all, and nobody else uses
    /// those without a team (docs/porting-followup.md, C-082).
    pub(crate) fn may_use(self, place: &Place) -> bool {
        self.0 == 0 || place.teams.0 & self.0 != 0
    }
}

/// Returns the team of a bot in each of its slots.
fn slot_teams(top: &Settings, profiles: &Profiles, name: &str) -> Vec<Teams> {
    let teams = top.text("BotTeams").split(';').chain(std::iter::repeat(""));
    let slots = top.text("AddedBots").split(';').zip(teams);
    let slots = slots.filter(|(slot, _)| {
        let mut names = slots::slot_bots(profiles, slot).into_iter();
        names.any(|found| found.eq_ignore_ascii_case(name))
    });
    slots.map(|(_, team)| Teams::of(team)).collect()
}

/// Returns the teams of a bot in all of its slots.
pub(crate) fn bot_teams(top: &Settings, profiles: &Profiles, name: &str) -> Teams {
    let teams = slot_teams(top, profiles, name).into_iter();
    teams.fold(Teams(0), Teams::with)
}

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
