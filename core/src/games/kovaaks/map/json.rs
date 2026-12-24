//! Reads the JSON maps of KovaaKs (docs/kovaaks-sce-format.md, section 5).

use crate::obstacles::Obstacles;
use std::collections::{BTreeMap, BTreeSet};

use super::bodies;
use super::drawings;
use super::meshes::{LENGTH, is_simplified, parts};
use super::props;
use super::value::Value;
use super::{Layout, Path, Place, Teams};
use crate::model::map::{Area, Effect, Harm, Passage, Zone};
use crate::model::mesh::{Part, Placement};
use crate::model::solid::{Shape, Surface};
use crate::model::space::{Point, Rotation, bounds};
use crate::settings::parse_signed;

/// Most corners of a convex body. Finding its sides takes too long if it has
/// more, and real ones have at most eight.
pub(super) const MOST_CORNERS: usize = 32;

/// Reason for meshes with more corners than a convex body may have and no triangles.
const TOO_MANY: &str = "its shape has too many corners";

/// Reason for objects without a place or size.
const UNUSABLE: &str = "it has no usable position, rotation or size";

/// Reason for objects whose shape or effect is not known.
pub(super) const UNKNOWN: &str = "AimPort does not know what this object looks like or does";

/// Reason for objects that only look good.
const DECORATION: &str = "it is only for decoration";

/// Reason for objects of which the game has no kind.
const MARKER: &str = "it is only a mark, because the game has no such object";

/// Reason for what moves characters in a map of another kind.
pub(super) const TRANSPORT: &str = "teleporters and jump pads are not converted yet";

/// Reason for what should move characters to a place that the map does not have.
const NO_TARGET: &str = "it does nothing, because the map does not have its target";

/// Length in centimetres of a spawn volume in each direction.
pub(in crate::games::kovaaks) const VOLUME: f64 = 200.0;

/// Half of the length in centimetres of the cube of water in each direction.
pub(super) const WATER: f64 = 100.0;

/// Reads the objects of a map with this scale.
pub(super) fn read(text: &str, scale: f64) -> Layout {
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
pub(super) fn property<'a>(object: &'a Value, name: &str) -> &'a Value<'a> {
    let mut properties = object["properties"].items().iter();
    let property = properties.find(|property| property["name"].as_str() == Some(name));
    property.map_or(&Value::Null, |property| &property["value"])
}

/// Reads three numbers such as `1.0, 2.0, 3.0`.
pub(super) fn vector(text: &Value) -> Option<Point> {
    let mut numbers = text.as_str()?.split(',').map(parse_signed);
    let mut next = || numbers.next().flatten();
    Some(Point::new(next()?, next()?, next()?))
}

/// Reads where an object is. Its rotation has the roll first.
pub(super) fn placement(object: &Value) -> Option<Placement> {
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

/// Tests for JSON maps.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::kovaaks::recorded::{Table, compare_equal};
    use crate::model::map::Map;

    /// Reads a map with one object, which has these fields.
    fn read_object(fields: &str) -> Layout {
        read(&format!(r#"{{"objects":[{{{fields}}}]}}"#), 1.0)
    }

    /// Returns the fields of a brush with some more ones.
    fn brush(name: &str, location: &str, scale: &str, more: &str) -> String {
        format!(
            r#""type":"brush","name":"{name}","mesh":"Cube","location":"{location}",
            "rotation":"0.0, 0.0, 0.0","scale":"{scale}"{more}"#
        )
    }

    /// Reads a spawn point with a list of names, which has quotes around it.
    fn spawn_point(names: &str) -> Place {
        let mut layout = read_object(&format!(
            r#""type":"gameObject","name":"SpawnPoint","location":"0.0, 0.0, 0.0",
            "rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0","properties":[
            {{"name":"PermittedCharacterProfiles","value":{names}}}]"#
        ));
        layout.places.remove(0)
    }

    /// A list of names at a spawn point decides who may appear there.
    #[test]
    fn spawn_points_are_for_some_characters() {
        Table::read("spawn_point_names").check(&[], 0, |row| {
            let place = spawn_point(row.text("PermittedCharacterProfiles"));
            let is_for = place.is_for(&row.quoted("Name"));
            compare_equal(is_for, row.text("may spawn there") == "yes")
        });
    }

    /// Nothing of the names at a spawn point is trimmed.
    #[test]
    fn names_at_spawn_points_are_kept() {
        Table::read("spawn_point_text").check(&[], 0, |row| {
            let place = spawn_point(row.text("value"));
            compare_equal(place.characters, row.quoted("text in the point"))
        });
    }

    /// The name of a brush says what it stops, and its place is that of a corner.
    #[test]
    fn brushes_are_read() {
        for (name, surface) in [
            ("Default", Surface::Wall),
            ("FullClip", Surface::Glass),
            ("Clip", Surface::CharacterClip),
            ("WeaponClip", Surface::ShotClip),
            ("DefaultNoCollision", Surface::Scenery),
        ] {
            let layout = read_object(&brush(name, "10.0, 20.0, 30.0", "1.0, 2.0, 4.0", ""));
            assert_eq!(layout.solids.len(), 1, "{:?}", layout.left_out);
            let solid = &layout.solids[0];
            assert_eq!(solid.surface, surface);
            assert_eq!(solid.shape, Shape::Box);
            assert_eq!(solid.position, Point::new(60.0, 120.0, 230.0));
            assert_eq!(solid.size, Point::new(100.0, 200.0, 400.0));
        }
    }

    /// The corners of a cut cube are made as long as a cube again.
    #[test]
    fn cut_cubes_are_read() {
        let outline = ["0.0, 0.0", "25.0, 0.0", "0.0, 25.0"];
        let corners = outline.map(|corner| [0, 25].map(|z| format!("{corner}, {z}.0")));
        let vertices = corners.as_flattened().iter();
        let vertices: Vec<_> = vertices
            .map(|corner| format!(r#"{{"location":"{corner}"}}"#))
            .collect();
        let more = format!(r#","procedural":[{{"vertices":[{}]}}]"#, vertices.join(","));
        let layout = read_object(&brush("Default", "0.0, 0.0, 0.0", "3.0, 1.0, 2.0", &more));
        let map = Map {
            solids: layout.solids,
            ..Map::default()
        };
        let obstacles = Obstacles::of(&map);
        let top = |x, y| {
            obstacles
                .column(x, y)
                .first()
                .map(|found| found.max.round())
        };
        assert_eq!(top(190.0, 30.0), Some(200.0));
        assert_eq!(top(220.0, 30.0), None);
        assert_eq!(top(30.0, 190.0), None);
    }

    /// Returns the procedural mesh of a strip of quads in the plane at x 0, each 10 long and 2
    /// high, whose corners may be moved out of that plane.
    fn strip(quads: usize, bend: impl Fn(usize) -> f64) -> String {
        let ends = (0..=quads).flat_map(|it| [0, 2].map(move |z| (it, z)));
        let vertices = ends.enumerate().map(|(index, (it, z))| {
            format!(r#"{{"location":"{}, {}.0, {z}.0"}}"#, bend(index), 10 * it)
        });
        let triangles = (0..quads).flat_map(|it| {
            let a = 2 * it;
            [a, a + 1, a + 3, a, a + 3, a + 2]
        });
        let indices = triangles.map(|it| it.to_string());
        format!(
            r#","procedural":[{{"vertices":[{}],"indices":[{}]}}]"#,
            vertices.collect::<Vec<_>>().join(","),
            indices.collect::<Vec<_>>().join(",")
        )
    }

    /// A flat mesh with more corners than a convex body may have is a drawing of thin boxes, whose
    /// corners are times the scale of the map. One that is not flat is cut into boxes.
    #[test]
    fn drawings_are_read() {
        let flat = brush(
            "DefaultNoCollision",
            "100.0, 0.0, 0.0",
            "1.0, 1.0, 1.0",
            &strip(17, |_| 0.0),
        );
        let layout = read(&format!(r#"{{"objects":[{{{flat}}}]}}"#), 2.0);
        assert!(layout.left_out.is_empty(), "{:?}", layout.left_out);
        assert_eq!(layout.solids.len(), 17);
        assert!(layout.solids.iter().all(|it| it.shape == Shape::Box));
        let first = &layout.solids[0];
        assert!((first.position - Point::new(100.0, 10.0, 2.0)).length() < 1e-9);
        assert_eq!(first.surface, Surface::Scenery);
        let bent = strip(17, |index| [0.0, 5.0][index % 4 / 2]);
        let layout = read_object(&brush("Default", "0.0, 0.0, 0.0", "1.0, 1.0, 1.0", &bent));
        assert!(layout.left_out.is_empty(), "{:?}", layout.left_out);
        assert_eq!(layout.solids.len(), 8);
        assert!(layout.solids.iter().all(|it| it.shape == Shape::Box));
    }

    /// A prop that stops something is built where its mesh is, in centimetres of the mesh times its
    /// scale.
    #[test]
    fn props_are_read() {
        let floor = r#""type":"prop","name":"PixelWoodenStrut","location":"10.0, 0.0, 32.0",
            "rotation":"0.0, 90.0, 0.0","scale":"2.0, 1.0, 0.5",
            "properties":[{"name":"EnableCollision","value":true}]"#;
        let layout = read_object(floor);
        assert!(layout.left_out.is_empty(), "{:?}", layout.left_out);
        assert_eq!(layout.solids.len(), 1);
        assert_eq!(layout.solids[0].size, Point::new(64.0, 32.0, 128.0));
        assert_eq!(layout.solids[0].surface, Surface::Wall);
        assert_eq!(layout.caveats.len(), 1);
    }

    /// A prop that stops nothing is scenery, and one without a shape is only decoration.
    #[test]
    fn props_without_collision_are_scenery() {
        let prop = |name: &str| {
            format!(
                r#""type":"prop","name":"{name}","location":"0.0, 0.0, 0.0",
                "rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0""#
            )
        };
        let layout = read_object(&prop("Tree"));
        assert_eq!(layout.props[0].len(), 10);
        let mut surfaces = layout.props[0].iter().map(|solid| solid.surface);
        assert!(surfaces.all(|surface| surface == Surface::Scenery));
        let layout = read_object(&prop("SomethingElse"));
        assert_eq!(
            layout.left_out.keys().next().map(|it| it.1),
            Some(DECORATION)
        );
    }

    /// The trunk of a solid tall tree is a wall, and its leaves are scenery.
    #[test]
    fn leaves_of_solid_trees_are_scenery() {
        let tree = r#""type":"prop","name":"TallTree","location":"0.0, 0.0, 0.0",
            "rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0","EnableCollision":true"#;
        let layout = read_object(tree);
        assert_eq!(layout.solids.len(), 2);
        assert!(layout.solids.iter().all(|it| it.surface == Surface::Wall));
        assert_eq!(layout.props.len(), 1);
        assert_eq!(layout.props[0][0].surface, Surface::Scenery);
    }

    /// Water is a block around its place, 200 cm times its scale long.
    #[test]
    fn water_is_scenery() {
        let water = r#""type":"gameObject","name":"Water","location":"10.0, 20.0, 30.0",
            "rotation":"0.0, 0.0, 0.0","scale":"0.1, 6.5, 5.5""#;
        let layout = read_object(water);
        assert_eq!(layout.solids, []);
        let block = &layout.props[0][0];
        assert_eq!(block.size, Point::new(20.0, 1300.0, 1100.0));
        assert_eq!(block.position, Point::new(10.0, 20.0, 30.0));
        assert_eq!(block.surface, Surface::Scenery);
    }

    /// Returns the fields of an object with some properties, which is 100 cm long at 0.
    fn game_object(name: &str, properties: &str) -> String {
        format!(
            r#""type":"gameObject","name":"{name}","location":"0.0, 0.0, 0.0",
            "rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0","properties":[{properties}]"#
        )
    }

    /// Zones know how they hurt, and where their waypoints are. Such a waypoint is not left out.
    #[test]
    fn zones_are_read() {
        let target = r#"{"name":"Target","value":"a"}"#;
        let objects = [
            game_object(
                "Hurt",
                r#"{"name":"Damage","value":5.0},{"name":"Cooldown","value":2.0}"#,
            ),
            game_object(
                "Hurt",
                r#"{"name":"Damage","value":5.0},{"name":"Kill","value":true}"#,
            ),
            game_object("JumpPad", target),
            game_object("Teleporter", target),
            game_object("Waypoint", r#"{"name":"Name","value":"a"}"#)
                .replace("\"0.0, 0.0, 0.0\"", "\"0.0, 0.0, 90.0\""),
        ];
        let layout = read(
            &format!(r#"{{"objects":[{{{}}}]}}"#, objects.join("},{")),
            1.0,
        );
        assert!(layout.left_out.is_empty(), "{:?}", layout.left_out);
        let middle = Point::new(50.0, 50.0, 50.0);
        assert!(layout.zones.iter().all(|zone| zone.position == middle));
        let place = Point::new(0.0, 0.0, 90.0);
        let harm = |damage, pause| {
            Effect::Hurt(Harm {
                damage,
                pause,
                spares_player: false,
            })
        };
        let passage = Passage {
            place,
            rise: 1.0,
            rotation: Rotation::from_degrees(0.0, 0.0, 90.0),
            delay: 0.0,
        };
        let expected = [
            harm(5.0, 2.0),
            harm(f64::INFINITY, 0.0),
            Effect::Throw(place),
            Effect::Move(passage),
        ];
        let effects: Vec<_> = layout.zones.iter().map(|zone| zone.effect).collect();
        assert_eq!(effects, expected);
    }

    /// The game itself moves the zones of maps before version 1.0.0 back by half of their size.
    #[test]
    fn old_zones_have_their_place_in_the_middle() {
        let zone = game_object("Hurt", r#"{"name":"Kill","value":true}"#)
            .replace(
                r#""location":"0.0, 0.0, 0.0""#,
                r#""location":"10.0, 20.0, 30.0""#,
            )
            .replace(
                r#""rotation":"0.0, 0.0, 0.0""#,
                r#""rotation":"0.0, 0.0, 90.0""#,
            )
            .replace("1.0, 1.0, 1.0", "2.0, 4.0, 6.0");
        for (version, middle) in [
            ("0.0.7", Point::new(10.0, 20.0, 30.0)),
            ("1.0.0", Point::new(-190.0, 120.0, 330.0)),
        ] {
            let map = format!(r#"{{"version":"{version}","objects":[{{{zone}}}]}}"#);
            let found = read(&map, 1.0).zones[0].position;
            assert!((found - middle).length() < 1e-9, "{version}: {found:?}");
        }
    }

    /// What is not converted is counted with its reason, and nothing in a file
    /// makes the reader fail.
    #[test]
    fn odd_objects_are_left_out() {
        let one = "1.0, 1.0, 1.0";
        for (fields, reason) in [
            (r#""type":"gameObject","name":"Hurt""#, "damage"),
            (r#""type":"gameObject","name":"JumpPad""#, "target"),
            (r#""type":"gameObject","name":"Teleporter""#, "target"),
            (r#""type":"gameObject","name":"SpawnPoint""#, "usable"),
            (r#""type":"gameObject","name":"Eye""#, "no such object"),
            (r#""type":"gameObject","name":"Water""#, "usable"),
            (r#""type":"gameObject","name":"TextLabel""#, "decoration"),
            (r#""type":"gameObject","name":"Flag""#, "does not know"),
            (r#""type":"prop","name":"Nothing""#, "decoration"),
            (
                r#""type":"prop","name":"Nothing","EnableCollision":true"#,
                "does not know",
            ),
            (r#""type":"brush","name":"Water""#, "does not know"),
            (r#""type":"brush","name":"Default","mesh":"Cube""#, "usable"),
            (&brush("Default", "1.0, nan, 1.0", one, ""), "usable"),
            (&brush("Default", one, "1.0, 1.0, -1.0", ""), "usable"),
            (&brush("Default", one, one, r#","procedural":[]"#), "usable"),
            (r#""type":7"#, "does not know"),
        ] {
            let layout = read_object(fields);
            assert_eq!(layout.solids, [], "{fields}");
            assert_eq!(layout.places, [], "{fields}");
            let left_out: Vec<_> = layout.left_out.iter().collect();
            assert_eq!(left_out.len(), 1, "{fields}");
            assert!(left_out[0].0.1.contains(reason), "{fields}: {left_out:?}");
        }
        assert_eq!(read("{}", 1.0), Layout::default());
        assert_eq!(read(r#"{"objects":7}"#, 1.0), Layout::default());
        let nested = format!("{}{}", "[".repeat(10_000), "]".repeat(10_000));
        assert_eq!(read(&nested, 1.0).caveats.len(), 1);
    }
}
