//! Reads the map of a scenario from a `.map` file.

use crate::common::meshes::is_simplified;
use crate::common::meshes::parts;
use crate::common::places;
use crate::file::files::Files;
use crate::file::files::Profile;
use crate::file::format::Value;
use crate::file::schema::MAP;
use crate::spawn::heights::Need;
use crate::spawn::heights::groups;
use crate::spawn::heights::raise_all;
use crate::spawn::read::player_spawns;
use crate::spawn::read::points;
use crate::zone;
use contracts::model::Sourced;
use contracts::model::map::Map;
use contracts::model::map::Spawn;
use contracts::model::map::Zone;
use contracts::report::Report;
use geometry::mesh::Placement;
use geometry::solid::Solid;
use geometry::solid::Surface;
use physics::obstacles::Obstacles;
use std::collections::BTreeMap;
use support::settings::shorten;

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
