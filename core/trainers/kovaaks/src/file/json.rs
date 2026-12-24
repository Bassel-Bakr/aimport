//! Reads the JSON maps of KovaaKs (docs/kovaaks-sce-format.md, section 5).

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::collections::BTreeSet;

use crate::map::meshes::LENGTH;
use crate::map::meshes::is_simplified;
use crate::map::meshes::parts;
use crate::file::value::Value;
use crate::map::read::Layout;
use crate::map::read::Path;
use crate::map::read::Place;
use crate::map::read::Teams;
use crate::map::bodies;
use crate::map::drawings;
use crate::map::props;
use contracts::model::map::Area;
use contracts::model::map::Effect;
use contracts::model::map::Harm;
use contracts::model::map::Passage;
use contracts::model::map::Zone;
use geometry::mesh::Part;
use geometry::mesh::Placement;
use geometry::solid::Shape;
use geometry::solid::Surface;
use geometry::space::Point;
use geometry::space::Rotation;
use geometry::space::bounds;
use support::settings::parse_signed;

/// Most corners of a convex body. Finding its sides takes too long if it has
/// more, and real ones have at most eight.
pub(crate) const MOST_CORNERS: usize = 32;

/// Reason for meshes with more corners than a convex body may have and no triangles.
const TOO_MANY: &str = "its shape has too many corners";

/// Reason for objects without a place or size.
const UNUSABLE: &str = "it has no usable position, rotation or size";

/// Reason for objects whose shape or effect is not known.
pub(crate) const UNKNOWN: &str = "AimPort does not know what this object looks like or does";

/// Reason for objects that only look good.
const DECORATION: &str = "it is only for decoration";

/// Reason for objects of which the game has no kind.
const MARKER: &str = "it is only a mark, because the game has no such object";

/// Reason for what moves characters in a map of another kind.
pub(crate) const TRANSPORT: &str = "teleporters and jump pads are not converted yet";

/// Reason for what should move characters to a place that the map does not have.
const NO_TARGET: &str = "it does nothing, because the map does not have its target";

/// Length in centimetres of a spawn volume in each direction.
pub(crate) const VOLUME: f64 = 200.0;

/// Half of the length in centimetres of the cube of water in each direction.
pub(crate) const WATER: f64 = 100.0;

/// Reads the objects of a map with this scale.
pub(crate) fn read(text: &str, scale: f64) -> Layout {
    let mut layout = Layout::default();
    let Ok(map) = serde_json::from_str::<Value>(text) else {
        layout.add_caveat("the map cannot be read, so nothing of it is kept");
        return layout;
    };
    let common = Common::of(&map);
    for object in map["objects"].items() {
        let name = object["name"].as_str().unwrap_or("object without a name");
        let result = match object["type"].as_str() {
            Some("brush") => add_brush(object, name, scale, &mut layout),
            Some("gameObject") if common.is_used(object) => Ok(()),
            Some("gameObject") => add_game_object(object, name, &common, &mut layout),
            Some("prop") => add_prop(object, name, &mut layout),
            _ => Err(UNKNOWN),
        };
        if let Err(reason) = result {
            let mesh = object["mesh"].as_str();
            let mesh = mesh.map(|mesh| format!("{name} {mesh}"));
            layout.leave_out(mesh.as_deref().unwrap_or(name), reason);
        }
    }
    layout
}

/// What the objects of a map have to know about the whole map.
struct Common<'a> {
    /// Its waypoints with their names, to which other objects can move characters.
    waypoints: BTreeMap<&'a str, Placement>,
    /// The names of those that other objects use.
    targets: BTreeSet<&'a str>,
    /// Where the place of a zone is in it, as a share of its size from its middle. Maps before version
    /// 1.0.0 have it in the middle, and newer ones in the first corner.
    origin: f64,
}

impl<'a> Common<'a> {
    /// Reads a map. The first waypoint with a name counts.
    fn of(map: &'a Value<'a>) -> Self {
        let version = map["version"].as_str().unwrap_or_default();
        let is_old = version.starts_with("0.");
        let mut common = Self {
            waypoints: BTreeMap::new(),
            targets: BTreeSet::new(),
            origin: if is_old { 0.0 } else { -0.5 },
        };
        for object in map["objects"].items() {
            if let Some(target) = property(object, "Target").as_str() {
                common.targets.insert(target);
            }
            if let Some((name, place)) = waypoint(object).zip(placement(object)) {
                common.waypoints.entry(name).or_insert(place);
            }
        }
        common
    }

    /// Returns the target of an object.
    fn target(&self, object: &Value) -> Result<&Placement, &'static str> {
        let name = property(object, "Target").as_str().unwrap_or_default();
        self.waypoints.get(name).ok_or(NO_TARGET)
    }

    /// Tells whether an object is a waypoint to which others move characters.
    fn is_used(&self, object: &Value) -> bool {
        waypoint(object).is_some_and(|name| self.targets.contains(name))
    }

    /// Builds the zone of an object.
    fn zone(&self, object: &Value, effect: Effect) -> Result<Zone, &'static str> {
        let Placement {
            position,
            rotation,
            scale,
        } = placement(object).ok_or(UNUSABLE)?;
        let size = scale * LENGTH;
        Ok(Zone {
            position: position - rotation.apply(size * self.origin),
            rotation,
            size,
            effect,
        })
    }
}

/// Returns the name of a waypoint.
fn waypoint<'a>(object: &'a Value<'a>) -> Option<&'a str> {
    let is_waypoint = object["name"].as_str() == Some("Waypoint");
    is_waypoint
        .then(|| property(object, "Name").as_str())
        .flatten()
}

/// Tells whether an object for decoration stops something.
fn stops_something(object: &Value) -> bool {
    let key = "EnableCollision";
    [&object[key], property(object, key)]
        .iter()
        .any(|value| value.as_bool() == Some(true))
}

/// Returns the value of a property, or null if there is none.
pub(crate) fn property<'a>(object: &'a Value, name: &str) -> &'a Value<'a> {
    let mut properties = object["properties"].items().iter();
    let property = properties.find(|property| property["name"].as_str() == Some(name));
    property.map_or(&Value::Null, |property| &property["value"])
}

/// Reads three numbers such as `1.0, 2.0, 3.0`.
pub(crate) fn vector(text: &Value) -> Option<Point> {
    let mut numbers = text.as_str()?.split(',').map(parse_signed);
    let mut next = || numbers.next().flatten();
    Some(Point::new(next()?, next()?, next()?))
}

/// Reads where an object is. Its rotation has the roll first.
pub(crate) fn placement(object: &Value) -> Option<Placement> {
    let angles = vector(&object["rotation"])?;
    let scale = vector(&object["scale"])?;
    let is_usable = scale.axes().iter().all(|length| *length >= 0.0);
    is_usable.then_some(Placement {
        position: vector(&object["location"])?,
        rotation: Rotation::from_degrees(angles.x, angles.y, angles.z),
        scale,
    })
}

/// Adds a brush in a map with this scale. Its name says what it stops.
fn add_brush(
    object: &Value,
    name: &str,
    scale: f64,
    layout: &mut Layout,
) -> Result<(), &'static str> {
    let surface = match name {
        "Default" => Surface::Wall,
        "FullClip" => Surface::Glass,
        "Clip" => Surface::CharacterClip,
        "WeaponClip" => Surface::ShotClip,
        "DefaultNoCollision" => Surface::Scenery,
        _ => return Err(UNKNOWN),
    };
    let mut placement = placement(object).ok_or(UNUSABLE)?;
    placement.scale = placement.scale * LENGTH;
    let mesh = object["mesh"].as_str().unwrap_or_default();
    let parts = match &object["procedural"] {
        Value::Null => parts(mesh).ok_or(UNKNOWN)?,
        sections => match cut_cube(sections) {
            Err(TOO_MANY) => return add_large(sections, &placement, scale, surface, layout),
            part => vec![part?],
        },
    };
    if is_simplified(mesh) {
        layout.add_caveat("some round shapes are built from simpler ones that differ a little");
    }
    let solids = parts.iter().map(|part| part.place(&placement, surface));
    layout.solids.extend(solids);
    Ok(())
}

/// Adds a prop. What stops nothing is scenery, which can also be a part of a prop that stops something.
fn add_prop(object: &Value, name: &str, layout: &mut Layout) -> Result<(), &'static str> {
    let is_solid = stops_something(object);
    let unknown = if is_solid { UNKNOWN } else { DECORATION };
    let looks = props::parts(name).ok_or(unknown)?;
    let placement = placement(object).ok_or(UNUSABLE)?;
    let stopping = is_solid.then(|| props::stopping_parts(name)).flatten();
    if is_solid {
        let walls = stopping.as_ref().unwrap_or(&looks).iter();
        let walls = walls.map(|part| part.place(&placement, Surface::Wall));
        layout.solids.extend(walls);
    }
    if !is_solid || stopping.is_some() {
        add_scenery(&looks, &placement, layout);
    }
    layout.add_caveat("props are built from simpler shapes");
    Ok(())
}

/// Adds the parts of something that only looks good.
fn add_scenery(parts: &[Part], placement: &Placement, layout: &mut Layout) {
    let parts = parts.iter();
    let solids = parts.map(|part| part.place(placement, Surface::Scenery));
    layout.props.push(solids.collect());
}

/// Adds water, whose cube has the pivot in its middle.
fn add_water(object: &Value, layout: &mut Layout) -> Result<(), &'static str> {
    let placement = placement(object).ok_or(UNUSABLE)?;
    let cube = Part::new(Shape::Box, [-WATER; 3], [WATER; 3]);
    add_scenery(&[cube], &placement, layout);
    layout.add_caveat("water is a block without waves");
    Ok(())
}

/// Reads a cube of which corners are cut off. Its corners are divided by the
/// scale of the map, so the longest side must become 1 again.
fn cut_cube(sections: &Value) -> Result<Part, &'static str> {
    let vertices = sections.items().iter();
    let vertices = vertices.flat_map(|section| section["vertices"].items());
    let mut corners: Vec<Point> = Vec::new();
    for vertex in vertices {
        let corner = vector(&vertex["location"]).ok_or(UNUSABLE)?;
        let is_near = |other: &Point| (*other - corner).length() < 0.01;
        if !corners.iter().any(is_near) {
            corners.push(corner);
        }
        if corners.len() > MOST_CORNERS {
            return Err(TOO_MANY);
        }
    }
    let (_, high) = bounds(&corners);
    let longest = high.axes().into_iter().fold(0.0, f64::max);
    if longest <= 0.0 {
        return Err(UNUSABLE);
    }
    let corners = corners.iter().map(|corner| *corner * (1.0 / longest));
    Ok(Part::convex(&corners.collect::<Vec<_>>()))
}

/// Adds a mesh with more corners than a convex body may have in a map with this scale: a flat one as a
/// drawing (C-053), and another one as boxes around its parts (C-060).
fn add_large(
    sections: &Value,
    placement: &Placement,
    scale: f64,
    surface: Surface,
    layout: &mut Layout,
) -> Result<(), &'static str> {
    let (corners, triangles) = mesh(sections, placement, scale).ok_or(UNUSABLE)?;
    if let Some(solids) = drawings::build(&corners, &triangles, scale, surface) {
        layout.solids.extend(solids);
        layout.add_caveat(
            "flat drawings are built from thin boxes, which stick out a little where a line bends",
        );
        return Ok(());
    }
    let solids = bodies::build(&corners, &triangles, scale, surface);
    if solids.is_empty() {
        return Err(TOO_MANY);
    }
    layout.solids.extend(solids);
    layout.add_caveat("bodies with many corners are built from a box around each of their parts");
    Ok(())
}

/// Reads the corners of a mesh where they are in a map with this scale, and its triangles, each with
/// the indices of its corners. Vertices at the same place are one corner.
fn mesh(
    sections: &Value,
    placement: &Placement,
    scale: f64,
) -> Option<(Vec<Point>, Vec<[usize; 3]>)> {
    let mut corners = Vec::new();
    let mut known = BTreeMap::new();
    let mut triangles = Vec::new();
    for section in sections.items() {
        let mut index = |vertex: &Value| {
            let point = vector(&vertex["location"])?;
            let key = point.axes().map(|it| (it * 1000.0).round() as i64);
            let place = |point: Point| {
                let offset = point.scaled(placement.scale) * (scale / LENGTH);
                placement.position + placement.rotation.apply(offset)
            };
            Some(*known.entry(key).or_insert_with(|| {
                corners.push(place(point));
                corners.len() - 1
            }))
        };
        let indices = section["vertices"].items().iter().map(&mut index);
        let indices = indices.collect::<Option<Vec<_>>>()?;
        triangles.extend(section_triangles(section, &indices)?);
    }
    Some((corners, triangles))
}

/// Reads the triangles of a section of a mesh, with the indices of the corners of its vertices.
fn section_triangles(section: &Value, indices: &[usize]) -> Option<Vec<[usize; 3]>> {
    let (order, _) = section["indices"].items().as_chunks::<3>();
    let triangles = order.iter().map(|[a, b, c]| {
        let corner = |value: &Value| indices.get(usize::try_from(value.as_u64()?).ok()?).copied();
        Some([corner(a)?, corner(b)?, corner(c)?])
    });
    triangles.collect()
}

/// Reads how a zone hurts.
fn harm(object: &Value) -> Result<Harm, &'static str> {
    let number = |name| property(object, name).as_f64().unwrap_or_default();
    let kills = property(object, "Kill").as_bool() == Some(true);
    let damage = if kills {
        f64::INFINITY
    } else {
        number("Damage")
    };
    let harm = Harm {
        damage,
        pause: number("Cooldown").max(0.0),
        spares_player: property(object, "DoNotKillPlayer").as_bool() == Some(true),
    };
    (damage > 0.0)
        .then_some(harm)
        .ok_or("it does nothing, because it has no damage")
}

/// Reads what a zone does, or nothing if an object is no zone.
fn effect(object: &Value, name: &str, common: &Common) -> Result<Option<Effect>, &'static str> {
    Ok(Some(match name {
        "Hurt" => Effect::Hurt(harm(object)?),
        "Teleporter" => {
            let target = common.target(object)?;
            let delay = property(object, "TeleportDelay").as_f64();
            Effect::Move(Passage {
                place: target.position,
                rise: 1.0,
                rotation: target.rotation,
                delay: delay.unwrap_or_default().max(0.0),
            })
        }
        "JumpPad" => Effect::Throw(common.target(object)?.position),
        _ => return Ok(None),
    }))
}

/// Adds an object that does something: a spawn point or a zone.
fn add_game_object(
    object: &Value,
    name: &str,
    common: &Common,
    layout: &mut Layout,
) -> Result<(), &'static str> {
    if let Some(effect) = effect(object, name, common)? {
        layout.zones.push(common.zone(object, effect)?);
        return Ok(());
    }
    let (size, is_turned) = match name {
        "SpawnPoint" => (0.0, false),
        "SpawnVolume" => (VOLUME, true),
        "Waypoint" => return Ok(()),
        "Water" => return add_water(object, layout),
        "TextLabel" => return Err(DECORATION),
        "SmileyPoint" | "SmilePoint" | "Eye" => return Err(MARKER),
        _ => return Err(UNKNOWN),
    };
    let placement = placement(object).ok_or(UNUSABLE)?;
    let teams = property(object, "TeamMask").as_u64().unwrap_or_default();
    let names = property(object, "PermittedCharacterProfiles").as_str();
    let weight = property(object, "Weight").as_f64();
    if weight.is_some_and(|weight| weight != 1.0) {
        layout.add_caveat("every spawn point is equally likely");
    }
    layout.places.push(Place {
        area: Area {
            position: placement.position,
            rotation: placement.rotation,
            turn: if is_turned {
                placement.rotation
            } else {
                Rotation::default()
            },
            size: placement.scale * size,
            ..Area::default()
        },
        teams: Teams(u32::try_from(teams).unwrap_or_default()),
        characters: names.unwrap_or_default().to_owned(),
        path: path(object, common),
    });
    Ok(())
}

/// Reads the path of a spawn point, if it has one whose waypoints are all there.
fn path(object: &Value, common: &Common) -> Option<Path> {
    let names = property(object, "Path").as_str().unwrap_or_default();
    let names = names
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty());
    let points: Option<Vec<_>> = names
        .map(|name| common.waypoints.get(name).map(|place| place.position))
        .collect();
    let points = points.filter(|points| !points.is_empty())?;
    Some(Path {
        points,
        looping: property(object, "LoopingPath")
            .as_bool()
            .unwrap_or_default(),
    })
}

