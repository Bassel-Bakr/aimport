//! Reads the map of a scenario with everything that is in it: blocks, spawn points, launch pads and teleporters.

use crate::file::files::{Files, Purpose};
use crate::file::schema::MAP;
use crate::map::read::solids;
use crate::spawn::heights::{Need, groups, raise_all};
use crate::spawn::read::{player_spawns, points};
use crate::zone;
use contracts::scenario::Sourced;
use contracts::scenario::map::{Exit, Map, Spawn, Zone};
use geometry::solid::Solid;
use physics::obstacles::Obstacles;

/// A map before anything is known about the bots.
pub(crate) struct ReadMap {
    /// Where the map comes from.
    source: Sourced<()>,
    /// Everything solid.
    solids: Vec<Solid>,
    /// Where the player can appear.
    player_spawns: Vec<Spawn>,
    /// Where bots can appear, with the number of those that do.
    points: Vec<(Spawn, i32)>,
    /// The launch pads and teleporters.
    zones: Vec<Zone>,
    /// The ways out of the teleporters, if the scenario is played.
    exits: Vec<Exit>,
}

impl ReadMap {
    /// Builds the map for some bots. Those with the same needs share their
    /// places, and bots without a spawn point of their own use all of them.
    pub fn convert(self, bots: &[(String, Need)], uses_all: bool) -> Sourced<Map> {
        let mut map = Map {
            solids: self.solids,
            player_spawns: self.player_spawns,
            zones: self.zones,
            exits: self.exits,
            ..Map::default()
        };
        if !uses_all {
            map.player_spawns.truncate(1);
        }
        let mut result = self.source;
        let obstacles = Obstacles::of(&map).joined();
        raise_all(&mut map.player_spawns, &obstacles, &mut result.caveats);
        map.spawn_groups = groups(&self.points, bots, &obstacles, &mut result.caveats);
        result.map(|()| map)
    }
}

/// Reads a map. One that cannot be read is empty.
pub(crate) fn read(name: &str, files: &mut Files) -> ReadMap {
    let profile = files.load(&MAP, &[], name);
    let (solids, mut caveats) = solids(&profile, files.purpose, files.report);
    let (mut zones, differences) = zone::read::read(&profile);
    let mut exits = Vec::new();
    if files.purpose == Purpose::Play {
        (zones, exits) = zone::read::played(&profile);
    }
    caveats.extend(differences);
    ReadMap {
        points: points(&profile),
        player_spawns: player_spawns(&profile, files.purpose),
        solids,
        zones,
        exits,
        source: profile.sourced((), caveats),
    }
}
