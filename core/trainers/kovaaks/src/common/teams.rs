//! Reads the teams of the player and the bots, which decide where they appear and whom they hurt.

use crate::common::slots;
use crate::file::profiles::Profiles;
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
    pub(crate) fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Tells whether one of the teams may use a place that is for these ones. Who has no team may use
    /// all, and nobody else uses those without a team (docs/porting-followup.md, C-082).
    pub(crate) fn may_use(self, place: Self) -> bool {
        self.0 == 0 || place.0 & self.0 != 0
    }
}

/// Returns the team of a bot in each of its slots.
pub(crate) fn slot_teams(top: &Settings, profiles: &Profiles, name: &str) -> Vec<Teams> {
    let teams = top.text("BotTeams").split(';').chain(std::iter::repeat(""));
    let slots = top.text("AddedBots").split(';').zip(teams);
    let slots = slots.filter(|(slot, _)| {
        let mut names = slots::slot_bots(profiles, slot).into_iter();
        names.any(|found| found.eq_ignore_ascii_case(name))
    });
    slots.map(|(_, team)| Teams::of(team)).collect()
}
