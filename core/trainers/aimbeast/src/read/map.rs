//! Reads the map of a scenario with everything that is in it: blocks, spawn points, launch pads and teleporters.

use crate::file::files::Files;
use crate::file::schema::MAP;
use crate::map::read::solids;
use crate::read::bots::Entry;
use crate::spawn::heights::{Need, groups, raise_all};
use crate::spawn::read::{player_spawns, points};
use crate::spawn::write::mark;
use crate::zone;
use contracts::scenario::Sourced;
use contracts::scenario::map::{Effect, Exit, Map, Spawn, Zone};
use geometry::solid::Solid;
use geometry::space::Point;
use physics::obstacles::Obstacles;

/// A map before anything is known about the bots.
pub(crate) struct ReadMap {
    /// Where the map comes from.
    source: Sourced<()>,
    /// Everything solid.
    solids: Vec<Solid>,
    /// Where the player can appear.
    pub(super) player_spawns: Vec<Spawn>,
    /// Whether the player appears exactly there, also if that is in the ground, as in the game (`Main_GI` 66677, `AB_C_Trainer` 66240).
    is_exact: bool,
    /// Where bots can appear, with the number of those that do.
    pub(super) points: Vec<(Spawn, i32)>,
    /// The launch pads and teleporters.
    zones: Vec<Zone>,
    /// The ways out of the teleporters, if the scenario is played.
    exits: Vec<Exit>,
    /// The launch pads and teleporters as they are when somebody plays, with the ways out of these.
    gates: (Vec<Zone>, Vec<Exit>),
}

impl ReadMap {
    /// Puts the spawn points of some bots to where teleporters lead them, and takes these teleporters away.
    pub fn lead(&mut self, slots: &[Entry]) {
        let (zones, exits) = &self.gates;
        let mut passed = Vec::new();
        let mut points = Vec::new();
        for (spawn, group) in self.points.drain(..) {
            let is_used = slots.iter().any(|slot| slot.group == group);
            let gate = zones
                .iter()
                .find(|zone| is_used && is_at(zone, spawn.position));
            let ways = gate.and_then(|zone| match zone.effect {
                Effect::Gate(gate) => exits.get(gate.exits[0]..gate.exits.iter().sum()),
                _ => None,
            });
            let Some(ways) = ways.filter(|ways| !ways.is_empty()) else {
                points.push((spawn, group));
                continue;
            };
            passed.extend(gate.map(|zone| zone.position));
            points.extend(ways.iter().map(|way| {
                let rotation = way.rotation.upright();
                let position = way.place;
                (Spawn { position, rotation }, group)
            }));
        }
        self.points = points;
        self.zones.retain(|zone| !passed.contains(&zone.position));
        if self.zones.is_empty() {
            let caveats = &mut self.source.caveats;
            caveats.retain(|caveat| !zone::read::REASONS.contains(caveat));
        }
    }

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
        if !self.is_exact {
            raise_all(&mut map.player_spawns, &obstacles, &mut result.caveats);
        }
        map.spawn_groups = groups(&self.points, bots, &obstacles, &mut result.caveats);
        result.map(|()| map)
    }
}

/// Tells whether a body in the middle of a spawn point touches a zone.
fn is_at(zone: &Zone, place: Point) -> bool {
    let way = zone.rotation.inverse().apply(place - zone.position);
    let mut sides = way.axes().into_iter().zip(zone.size.axes());
    sides.all(|(part, size)| part.abs() <= size / 2.0 + mark())
}

/// Reads a map. One that cannot be read is empty.
pub(crate) fn read(name: &str, files: &mut Files) -> ReadMap {
    let profile = files.load(&MAP, &[], name);
    let (solids, mut caveats) = solids(&profile, files.purpose, files.report);
    let (mut zones, differences) = zone::read::read(&profile);
    let gates = zone::read::played(&profile);
    let mut exits = Vec::new();
    if files.purpose.runs() {
        (zones, exits) = gates.clone();
    }
    caveats.extend(differences);
    ReadMap {
        points: points(&profile),
        player_spawns: player_spawns(&profile, files.purpose),
        is_exact: profile.is_exact(),
        solids,
        zones,
        exits,
        gates,
        source: profile.sourced((), caveats),
    }
}
