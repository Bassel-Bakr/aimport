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

/// The bots that can be in each slot, with its team.
pub(crate) struct Roster(Vec<(Vec<String>, Teams)>);

impl Roster {
    /// Reads the slots of a scenario.
    pub(crate) fn read(top: &Settings, profiles: &Profiles) -> Self {
        let teams = top.text("BotTeams").split(';').chain(std::iter::repeat(""));
        let slots = top.text("AddedBots").split(';').zip(teams);
        let slots = slots.map(|(slot, team)| (slots::slot_bots(profiles, slot), Teams::of(team)));
        Self(slots.collect())
    }

    /// Returns the team of a bot in each of its slots.
    pub(crate) fn teams(&self, name: &str) -> impl Iterator<Item = Teams> + Clone {
        let slots = self.0.iter().filter(move |(names, _)| {
            let mut names = names.iter();
            names.any(|found| found.eq_ignore_ascii_case(name))
        });
        slots.map(|(_, team)| *team)
    }

    /// Returns the number of a bot's team, if it is the same in all of its slots and another slot has it too.
    pub(crate) fn shared(&self, name: &str) -> Option<i32> {
        let mut teams = self.teams(name);
        let team = teams.next().filter(|team| *team != Teams(0))?;
        let is_used = |names: &[String]| names.iter().any(|name| !name.is_empty());
        let slots = self.0.iter();
        let slots = slots.filter(|(names, other)| *other == team && is_used(names));
        let is_shared = teams.all(|other| other == team) && slots.count() > 1;
        is_shared.then(|| team.0.trailing_zeros() as i32 + 1)
    }
}
