//! Builds the objects of a JSON map: brushes, props, water and spawn points
//! (docs/kovaaks-sce-format.md, section 5).

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use crate::common::teams::Teams;
use crate::common::waypoints::Path;
use crate::file::json::{LENGTH, UNUSABLE, any_placement, placement, property, vector};
use crate::file::value::Value;
use crate::map::colours::Tint;
use crate::map::labels::LABEL;
use crate::map::meshes::{is_simplified, parts};
use crate::map::read::{Layout, Place};
use crate::map::{bodies, drawings, labels, light, props};
use contracts::scenario::map::{Area, Look, Patch};
use geometry::mesh::{Part, Placement};
use geometry::solid::{Shape, Surface};
use geometry::space::{Point, Rotation, bounds};

/// Most corners of a convex body. Finding its sides takes too long if it has
/// more, and real ones have at most eight.
pub(crate) const MOST_CORNERS: usize = 32;

/// Reason for meshes with more corners than a convex body may have and no triangles.
const TOO_MANY: &str = "its shape has too many corners";

/// Reason for objects whose shape or effect is not known.
pub(crate) const UNKNOWN: &str = "AimPort does not know what this object looks like or does";

/// Reason for objects that only look good.
const DECORATION: &str = "it is only for decoration";

/// Reason for objects of which the game has no kind.
const MARKER: &str = "it is only a mark, because the game has no such object";

/// Reason for what moves characters in a map of another kind.
pub(crate) const TRANSPORT: &str = "teleporters and jump pads are not converted yet";

/// Length in centimetres of a spawn volume in each direction.
pub(crate) const VOLUME: f64 = 200.0;

/// Half of the length in centimetres of the cube of water in each direction.
pub(crate) const WATER: f64 = 100.0;

/// Degrees between two shades that are shown as one.
const SHADE: f64 = 1.5;

/// The corners of a mesh, and the triangles of each of its sections.
type Mesh = (Vec<Point>, Vec<Vec<[usize; 3]>>);

/// Tells whether an object for decoration stops something.
fn stops_something(object: &Value) -> bool {
    let key = "EnableCollision";
    [&object[key], property(object, key)]
        .iter()
        .any(|value| value.as_bool() == Some(true))
}

/// Adds a brush in a map with this scale. Its name says what it stops.
pub(crate) fn add_brush(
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
    let first = layout.solids.len();
    add_body(object, &placement, scale, surface, layout)?;
    if surface == Surface::Scenery {
        add_look(object, &placement, scale, first, layout);
    }
    Ok(())
}

/// Adds the solids of a brush in a map with this scale.
fn add_body(
    object: &Value,
    placement: &Placement,
    scale: f64,
    surface: Surface,
    layout: &mut Layout,
) -> Result<(), &'static str> {
    let mesh = object["mesh"].as_str().unwrap_or_default();
    let parts = match &object["procedural"] {
        Value::Null => parts(mesh).ok_or(UNKNOWN)?,
        sections if is_flat(sections) => {
            return add_large(sections, placement, scale, surface, layout);
        }
        sections => match cut_cube(sections) {
            Err(TOO_MANY) => return add_large(sections, placement, scale, surface, layout),
            part => vec![part?],
        },
    };
    if is_simplified(mesh) {
        layout.add_caveat("some round shapes are built from simpler ones that differ a little");
    }
    let solids = parts.iter().map(|part| part.place(placement, surface));
    layout.solids.extend(solids);
    Ok(())
}

/// Adds a prop. What stops nothing is scenery, which can also be a part of a prop that stops something.
pub(crate) fn add_prop(
    object: &Value,
    name: &str,
    layout: &mut Layout,
) -> Result<(), &'static str> {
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

/// Lets everybody see the mesh of a brush in a map with this scale instead of the solids from a number on, which stand for
/// it.
fn add_look(
    object: &Value,
    placement: &Placement,
    scale: f64,
    first: usize,
    layout: &mut Layout,
) -> Option<()> {
    let (corners, triangles) = mesh(&object["procedural"], placement, scale)?;
    let sections = object["procedural"].items().iter().zip(&triangles);
    let parts = sections.enumerate().flat_map(|(at, (section, triangles))| {
        let tint = layout.colours.find(&object["materialSets"], at);
        let triangles = triangles.iter().map(|it| it.map(|index| corners[index]));
        patches(section, tint, placement.rotation, triangles.collect())
    });
    let parts: Vec<_> = parts.collect();
    let solids = first..layout.solids.len();
    let is_seen = parts.iter().any(|part| !part.triangles.is_empty());
    is_seen.then(|| layout.looks.push(Look { solids, parts }))
}

/// Returns what somebody sees of a section of a mesh: one part, or one for each shade that the light makes.
fn patches(
    section: &Value,
    tint: Option<Tint>,
    turn: Rotation,
    triangles: Vec<[Point; 3]>,
) -> Vec<Patch> {
    let colour = tint.map(|tint| tint.colour);
    let lit = tint.filter(|tint| tint.is_lit);
    let Some((tint, steps)) = lit.zip(shades(section, turn)) else {
        return vec![Patch { colour, triangles }];
    };
    let mut parts: BTreeMap<i64, Vec<[Point; 3]>> = BTreeMap::new();
    for (step, triangle) in steps.into_iter().zip(triangles) {
        parts.entry(step).or_default().push(triangle);
    }
    let parts = parts.into_iter().map(|(step, triangles)| Patch {
        colour: Some(light::seen(tint.colour, step as f64 * SHADE)),
        triangles,
    });
    parts.collect()
}

/// Returns how the light falls on each triangle of a section of a mesh with this turn, as a number of steps, if all of its
/// corners face up or down towards the sun.
fn shades(section: &Value, turn: Rotation) -> Option<Vec<i64>> {
    let vertices = section["vertices"].items().iter();
    let angles = vertices.map(|vertex| light::angle(turn.apply(vector(&vertex["normal"])?)));
    let angles = angles.collect::<Option<Vec<_>>>()?;
    let (order, _) = section["indices"].items().as_chunks::<3>();
    let steps = order.iter().map(|triangle| {
        let corners = triangle.iter();
        let own = corners.map(|index| angles.get(usize::try_from(index.as_u64()?).ok()?));
        let sum: f64 = own.sum::<Option<f64>>()?;
        Some((sum / 3.0 / SHADE).round() as i64)
    });
    steps.collect()
}

/// Tells whether a mesh is a drawing.
fn is_flat(sections: &Value) -> bool {
    let place = Placement {
        position: Point::default(),
        rotation: Rotation::default(),
        scale: Point::new(1.0, 1.0, 1.0),
    };
    let mesh = mesh(sections, &place, LENGTH);
    mesh.is_some_and(|(corners, triangles)| drawings::is_flat(&corners, &triangles.concat()))
}

/// Adds a mesh that is flat or has more corners than a convex body may have in a map with this scale: a flat one as a
/// drawing (C-053), and another one as boxes around its parts (C-060).
fn add_large(
    sections: &Value,
    placement: &Placement,
    scale: f64,
    surface: Surface,
    layout: &mut Layout,
) -> Result<(), &'static str> {
    let (corners, triangles) = mesh(sections, placement, scale).ok_or(UNUSABLE)?;
    let triangles = triangles.concat();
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

/// Reads the corners of a mesh where they are in a map with this scale, and the triangles of each of its sections with
/// the indices of their corners. Vertices at the same place are one corner.
fn mesh(sections: &Value, placement: &Placement, scale: f64) -> Option<Mesh> {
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
        triangles.push(section_triangles(section, &indices)?);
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

/// Adds an object that does something but is no zone, such as a spawn point with this path.
pub(crate) fn add_game_object(
    object: &Value,
    name: &str,
    path: Option<Path>,
    layout: &mut Layout,
) -> Result<(), &'static str> {
    let (size, is_turned) = match name {
        "SpawnPoint" => (0.0, false),
        "SpawnVolume" => (VOLUME, true),
        "Waypoint" => return Ok(()),
        "Water" => return add_water(object, layout),
        LABEL => {
            layout.labels.extend(labels::read(object));
            return Err(DECORATION);
        }
        "SmileyPoint" | "SmilePoint" | "Eye" => return Err(MARKER),
        _ => return Err(UNKNOWN),
    };
    let found = if is_turned {
        placement(object)
    } else {
        any_placement(object)
    };
    let placement = found.ok_or(UNUSABLE)?;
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
        path,
    });
    Ok(())
}
