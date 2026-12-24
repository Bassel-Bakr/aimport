//! Reads the map of a scenario from a `.map` file.

use crate::common::bodies::HALF_PLAYER;
use crate::common::meshes::is_simplified;
use crate::common::meshes::parts;
use crate::common::room::Room;
use crate::file::files::Files;
use crate::file::files::Profile;
use crate::file::format::FString;
use crate::file::format::Tag;
use crate::file::format::TagValue;
use crate::file::format::Value;
use crate::file::schema::MAP;
use crate::spawn::blocked;
use crate::spawn::blocked::MOVED;
use crate::spawn::blocked::NOWHERE;
use crate::zone;
use contracts::model::Sourced;
use contracts::model::map::Area;
use contracts::model::map::Map;
use contracts::model::map::Spawn;
use contracts::model::map::SpawnGroup;
use contracts::model::map::Zone;
use contracts::model::profiles::Range;
use contracts::report::Report;
use geometry::mesh::Placement;
use geometry::solid::Solid;
use geometry::solid::Surface;
use geometry::space::Point;
use geometry::space::Rotation;
use physics::obstacles::Obstacles;
use std::collections::BTreeMap;
use support::settings::shorten;

/// Most places that the bots may have together.
const MOST_PLACES: usize = 100_000;

/// How far in centimetres the game looks for the ground below a spawn point.
const DEEPEST: f64 = 10_000.0;

/// Reason for blocks whose shape or effect is not known.
const UNKNOWN: &str = "AimPort does not know what this block looks like or does";

/// Reason for blocks with a negative size.
const MIRRORED: &str = "a mirrored block is not converted yet";

/// Reason for a player who would be partly in the ground.
const RAISED: &str = "the spawn point is so low that the player is put on top of the ground";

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

/// What a bot needs to appear.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Need {
    /// Number of the spawn points that it uses.
    pub group: i32,
    /// How high its target is.
    pub height: Height,
    /// Its body, if the scenario keeps that out of blocks.
    pub body: Option<blocked::Body>,
}

/// How high the target of a bot is where it appears.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Height {
    /// Whether it depends on the ground below the spawn point, and not on that
    /// point.
    pub is_from_ground: bool,
    /// How far the middle of the target is above that, which can be random.
    pub above: Range,
}

/// Reads a map. One that cannot be read is empty.
pub(crate) fn read(name: &str, files: &mut Files) -> ReadMap {
    let profile = files.load(&MAP, &[], name);
    let mut caveats = Vec::new();
    let mut solids = Vec::new();
    let mut left_out = BTreeMap::new();
    for (objects, surface) in [
        ("Objects", Surface::Wall),
        ("InvisibleWalls", Surface::CharacterClip),
    ] {
        for (kind, place) in blocks(&profile, objects) {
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
    let (zones, differences) = zone::read::read(&profile);
    caveats.extend(differences);
    for (objects, reason) in LEFT_OUT {
        if let Some(Value::Structs(found)) = profile.value(objects)
            && !found.elements.is_empty()
        {
            left_out.insert((objects.to_owned(), reason), found.elements.len());
        }
    }
    report_left_out(&profile.source, &left_out, files.report);
    let groups = match profile.value("AISpawnPointsGroups") {
        Some(Value::Ints(groups)) => groups.as_slice(),
        _ => &[],
    };
    let points = blocks(&profile, "AISpawnPoints").map(|(_, place)| spawn(&place));
    let groups = groups.iter().copied().chain(std::iter::repeat(1));
    ReadMap {
        points: points.zip(groups).collect(),
        player_spawns: blocks(&profile, "PSpawnPoints")
            .map(|(_, place)| spawn(&place))
            .collect(),
        solids,
        zones,
        source: profile.sourced((), caveats),
    }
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

/// Returns the kind of each block in a list, and where it is. Those without a
/// place are left out.
fn blocks<'a>(
    profile: &'a Profile,
    name: &str,
) -> impl Iterator<Item = (String, Placement)> + use<'a> {
    let classes = match profile.value(name) {
        Some(Value::Strs(classes)) => classes.as_slice(),
        _ => &[],
    };
    let transforms = match profile.value(&format!("{name}Transform")) {
        Some(Value::Structs(transforms)) => transforms.elements.as_slice(),
        _ => &[],
    };
    let blocks = classes.iter().zip(transforms);
    blocks.map(|(class, transform)| (kind(class), placement(transform)))
}

/// Returns the name of a kind from the path of its class.
pub(crate) fn kind(class: &FString) -> String {
    let class = class.to_string();
    let name = class.rsplit('/').next().unwrap_or_default();
    name.split('.').next().unwrap_or_default().to_owned()
}

/// Returns the value of a tag with a name.
pub(crate) fn find_tag<'a>(tags: &'a [Tag], name: &str) -> Option<&'a TagValue> {
    let mut tags = tags.iter();
    let tag = tags.find(|tag| tag.name.to_string() == name);
    tag.map(|tag| &tag.value)
}

/// Reads a transform. Numbers that are missing or not usable are those of a
/// block that is not moved, turned or stretched.
pub(crate) fn placement(transform: &[Tag]) -> Placement {
    let vector = |name: &str, default: f64| {
        let axes = match find_tag(transform, name) {
            Some(TagValue::Vector(axes)) if axes.iter().all(|axis| axis.is_finite()) => {
                axes.map(f64::from)
            }
            _ => [default; 3],
        };
        Point::from(axes)
    };
    Placement {
        position: vector("Translation", 0.0),
        rotation: match find_tag(transform, "Rotation") {
            Some(TagValue::Quat(parts)) => rotation(parts.map(f64::from)),
            _ => Rotation::default(),
        },
        scale: vector("Scale3D", 1.0),
    }
}

/// Builds a turn from a quaternion of any length.
fn rotation(parts: [f64; 4]) -> Rotation {
    let length = parts.iter().map(|part| part * part).sum::<f64>().sqrt();
    if !(length.is_finite() && length > 1e-6) {
        return Rotation::default();
    }
    let [x, y, z, w] = parts.map(|part| part / length);
    Rotation { x, y, z, w }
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
        for spawn in &mut map.player_spawns {
            let raised = raise(*spawn, &obstacles);
            if raised != *spawn && !result.caveats.contains(&RAISED) {
                result = result.caveat(RAISED);
            }
            *spawn = raised;
        }
        let mut needs: Vec<(Need, SpawnGroup)> = Vec::new();
        let mut left = MOST_PLACES;
        for (name, need) in bots {
            if let Some((_, group)) = needs.iter_mut().find(|(other, _)| other == need) {
                if !group.bots.contains(name) {
                    group.bots.push(name.clone());
                }
                continue;
            }
            let mut points = find(&self.points, |group| group == need.group);
            if points.is_empty() && !self.points.is_empty() {
                points = find(&self.points, |_| true);
                result = result.caveat("some bots have no spawn point, so they use all of them");
            }
            if points.len() > left {
                points.truncate(left);
                result = result.caveat("the bots have too many spawn points, so some are left out");
            }
            left -= points.len();
            if points.is_empty() {
                continue;
            }
            let (areas, reason) = areas(&points, need, &obstacles);
            result.caveats.extend(reason);
            let group = SpawnGroup {
                bots: vec![name.clone()],
                areas,
                path: None,
            };
            needs.push((*need, group));
        }
        map.spawn_groups = needs.into_iter().map(|(_, group)| group).collect();
        result.map(|()| map)
    }
}

/// Returns the spawn points of some groups.
fn find(points: &[(Spawn, i32)], is_wanted: impl Fn(i32) -> bool) -> Vec<Spawn> {
    let points = points.iter().filter(|(_, group)| is_wanted(*group));
    points.map(|(spawn, _)| *spawn).collect()
}

/// Moves a spawn point so far up that the player is not in the ground, if there is
/// room.
fn raise(mut spawn: Spawn, obstacles: &Obstacles) -> Spawn {
    let Point { x, y, z } = spawn.position;
    let room = Room::find(&obstacles.column(x, y), z, HALF_PLAYER);
    if let Some((height, true)) = room.map(|room| room.fit(z, HALF_PLAYER)) {
        spawn.position.z = height;
    }
    spawn
}

/// Returns where the target of a bot appears at some spawn points, and what is not as in Aimbeast
/// because a block is there.
fn areas(
    points: &[Spawn],
    need: &Need,
    obstacles: &Obstacles,
) -> (Vec<Area>, Option<&'static str>) {
    let place = |spawn: &Spawn, step: Point| {
        let mut area = area(spawn, need.height, obstacles);
        area.position = area.position + step;
        area
    };
    let step = |spawn: &Spawn| match need.body {
        Some(body) => body.step(spawn.position, obstacles),
        None => Some(Point::default()),
    };
    let steps = points.iter().map(|spawn| (spawn, step(spawn)));
    let found = steps.filter_map(|(spawn, step)| Some((spawn, step?)));
    let found = Vec::from_iter(found);
    if found.is_empty() {
        let all = points.iter().map(|spawn| place(spawn, Point::default()));
        return (all.collect(), Some(NOWHERE));
    }
    let is_moved = found.iter().any(|(_, step)| *step != Point::default());
    let areas = found.into_iter().map(|(spawn, step)| place(spawn, step));
    (areas.collect(), is_moved.then_some(MOVED))
}

/// Returns where the target of a bot appears at a spawn point.
fn area(
    spawn: &Spawn,
    Height {
        is_from_ground,
        above,
    }: Height,
    obstacles: &Obstacles,
) -> Area {
    let mut position = spawn.position;
    if is_from_ground {
        position.z = ground(position, obstacles);
    }
    position.z += above.mean();
    Area {
        position,
        rotation: spawn.rotation,
        size: Point::new(0.0, 0.0, above.max - above.min),
        ..Area::default()
    }
}

/// Returns the height of the ground below a spawn point. Without any, the game
/// uses the point itself.
pub(crate) fn ground(point: Point, obstacles: &Obstacles) -> f64 {
    let column = obstacles.column(point.x, point.y);
    let below = column.iter().rev().find(|solid| solid.min <= point.z);
    let ground = below.map(|solid| solid.max.min(point.z));
    let near = ground.filter(|ground| point.z - ground <= DEEPEST);
    near.unwrap_or(point.z)
}
