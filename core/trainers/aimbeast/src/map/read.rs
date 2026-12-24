//! Reads the map of a scenario from a `.map` file.

use crate::common::meshes::is_simplified;
use crate::common::meshes::parts;
use crate::common::places;
use crate::file::files::Files;
use crate::file::files::Profile;
use crate::file::format::Value;
use crate::file::schema::MAP;
use crate::spawn::heights;
use crate::spawn::heights::Need;
use crate::spawn::heights::RAISED;
use crate::spawn::heights::areas;
use crate::zone;
use contracts::model::Sourced;
use contracts::model::map::Map;
use contracts::model::map::Spawn;
use contracts::model::map::SpawnGroup;
use contracts::model::map::Zone;
use contracts::report::Report;
use geometry::mesh::Placement;
use geometry::solid::Solid;
use geometry::solid::Surface;
use physics::obstacles::Obstacles;
use std::collections::BTreeMap;
use support::settings::shorten;

/// Most places that the bots may have together.
const MOST_PLACES: usize = 100_000;

/// Reason for blocks whose shape or effect is not known.
const UNKNOWN: &str = "AimPort does not know what this block looks like or does";

/// Reason for blocks with a negative size.
const MIRRORED: &str = "a mirrored block is not converted yet";

/// Things of a map that are not converted, with the reason.
const LEFT_OUT: [(&str, &str); 2] = [
    ("Containers", "containers of blocks are not converted yet"),
    ("Image Planes", "it is only for decoration"),
];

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
}

/// Reads a map. One that cannot be read is empty.
pub(crate) fn read(name: &str, files: &mut Files) -> ReadMap {
    let profile = files.load(&MAP, &[], name);
    let (solids, mut caveats) = solids(&profile, files.report);
    let (zones, differences) = zone::read::read(&profile);
    caveats.extend(differences);
    ReadMap {
        points: points(&profile),
        player_spawns: player_spawns(&profile),
        solids,
        zones,
        source: profile.sourced((), caveats),
    }
}

/// Reads everything solid in a map, and what differs about it. Reports what is left out.
fn solids(profile: &Profile, report: &mut Report) -> (Vec<Solid>, Vec<&'static str>) {
    let mut caveats = Vec::new();
    let mut solids = Vec::new();
    let mut left_out = BTreeMap::new();
    for (objects, surface) in [
        ("Objects", Surface::Wall),
        ("InvisibleWalls", Surface::CharacterClip),
    ] {
        for (kind, place) in places::blocks(profile, objects) {
            match build(&kind, &place, surface) {
                Ok(parts) => solids.extend(parts),
                Err(reason) => *left_out.entry((shorten(&kind), reason)).or_default() += 1,
            }
            if is_simplified(&kind) {
                caveats.push("some blocks become simpler ones that differ a little");
            }
        }
    }
    caveats.dedup();
    for (objects, reason) in LEFT_OUT {
        if let Some(Value::Structs(found)) = profile.value(objects)
            && !found.elements.is_empty()
        {
            left_out.insert((objects.to_owned(), reason), found.elements.len());
        }
    }
    report_left_out(&profile.source, &left_out, report);
    (solids, caveats)
}

/// Reads where bots can appear in a map, with the number of those that do.
fn points(profile: &Profile) -> Vec<(Spawn, i32)> {
    let groups = match profile.value("AISpawnPointsGroups") {
        Some(Value::Ints(groups)) => groups.as_slice(),
        _ => &[],
    };
    let points = places::blocks(profile, "AISpawnPoints").map(|(_, place)| spawn(&place));
    let groups = groups.iter().copied().chain(std::iter::repeat(1));
    points.zip(groups).collect()
}

/// Reads where the player can appear in a map.
fn player_spawns(profile: &Profile) -> Vec<Spawn> {
    let places = places::blocks(profile, "PSpawnPoints");
    places.map(|(_, place)| spawn(&place)).collect()
}

/// Reports the things that are left out, with their number.
fn report_left_out(
    source: &str,
    left_out: &BTreeMap<(String, &'static str), usize>,
    report: &mut Report,
) {
    for ((name, reason), count) in left_out {
        report.add(&[format!("{source}: {count} x {name}")], None, &[reason]);
    }
}

/// Returns where a spawn point is, and where it looks.
fn spawn(place: &Placement) -> Spawn {
    Spawn {
        position: place.position,
        rotation: place.rotation.upright(),
    }
}

/// Builds the solids of a block.
fn build(kind: &str, place: &Placement, surface: Surface) -> Result<Vec<Solid>, &'static str> {
    let parts = parts(kind).ok_or(UNKNOWN)?;
    if place.scale.axes().iter().any(|length| *length < 0.0) {
        return Err(MIRRORED);
    }
    Ok(parts
        .iter()
        .map(|part| part.place(place, surface))
        .collect())
}

impl ReadMap {
    /// Builds the map for some bots. Those with the same needs share their
    /// places, and bots without a spawn point of their own use all of them.
    pub fn convert(self, bots: &[(String, Need)], uses_all: bool) -> Sourced<Map> {
        let mut map = Map {
            solids: self.solids,
            player_spawns: self.player_spawns,
            zones: self.zones,
            ..Map::default()
        };
        if !uses_all {
            map.player_spawns.truncate(1);
        }
        let mut result = self.source;
        let obstacles = Obstacles::of(&map);
        raise_all(&mut map.player_spawns, &obstacles, &mut result.caveats);
        map.spawn_groups = groups(&self.points, bots, &obstacles, &mut result.caveats);
        result.map(|()| map)
    }
}

/// Puts a player on top of the ground who would be partly in it at some spawn points.
fn raise_all(spawns: &mut [Spawn], obstacles: &Obstacles, caveats: &mut Vec<&'static str>) {
    for spawn in spawns {
        let raised = heights::raise(*spawn, obstacles);
        if raised != *spawn && !caveats.contains(&RAISED) {
            caveats.push(RAISED);
        }
        *spawn = raised;
    }
}

/// Returns the places of some bots at the points of a map. Those with the same needs share them, and bots
/// without a spawn point of their own use all of them.
fn groups(
    all: &[(Spawn, i32)],
    bots: &[(String, Need)],
    obstacles: &Obstacles,
    caveats: &mut Vec<&'static str>,
) -> Vec<SpawnGroup> {
    let mut needs: Vec<(Need, SpawnGroup)> = Vec::new();
    let mut left = MOST_PLACES;
    for (name, need) in bots {
        if let Some((_, group)) = needs.iter_mut().find(|(other, _)| other == need) {
            if !group.bots.contains(name) {
                group.bots.push(name.clone());
            }
            continue;
        }
        let mut points = heights::find(all, |group| group == need.group);
        if points.is_empty() && !all.is_empty() {
            points = heights::find(all, |_| true);
            caveats.push("some bots have no spawn point, so they use all of them");
        }
        if points.len() > left {
            points.truncate(left);
            caveats.push("the bots have too many spawn points, so some are left out");
        }
        left -= points.len();
        if points.is_empty() {
            continue;
        }
        let (areas, reason) = areas(&points, need, obstacles);
        caveats.extend(reason);
        let group = SpawnGroup {
            bots: vec![name.clone()],
            areas,
            path: None,
        };
        needs.push((*need, group));
    }
    needs.into_iter().map(|(_, group)| group).collect()
}
