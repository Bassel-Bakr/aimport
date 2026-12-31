//! Builds the objects of a JSON map: brushes, props, water and spawn points
//! (docs/kovaaks-sce-format.md, section 5).

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use std::borrow::Cow;
use std::collections::BTreeMap;

use crate::common::engine::body_scale;
use crate::common::teams::Teams;
use crate::common::waypoints::{Path, Route};
use crate::file::json::{UNUSABLE, any_placement, property, vector};
use crate::file::value::Value;
use crate::map::colours::Tint;
use crate::map::labels::LABEL;
use crate::map::meshes::{is_simplified, parts};
use crate::map::prepared::Name;
use crate::map::read::{Flat, Layout, Mesh, Place};
use crate::map::shells::{self, Side};
use crate::map::turns::turn;
use crate::map::{bodies, drawings, labels, light, props};
use contracts::scenario::map::{Area, Look, Patch};
use geometry::mesh::{Part, Placement};
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::{Point, Rotation};
use physics::obstacles::{Filling, made_scale, taken_lengths, taken_scale};

/// Reason for meshes with more corners than a convex body may have and no triangles.
const TOO_MANY: &str = "its shape has too many corners";

/// Reason for objects whose shape or effect is not known.
pub(crate) const UNKNOWN: &str = "AimPort does not know what this object looks like or does";

/// Reason for objects that only look good.
const DECORATION: &str = "it is only for decoration";

/// Reason for objects of which the game has no kind.
const MARKER: &str = "it is only a mark, because the game has no such object";

/// The corners of a mesh, and the triangles of each of its sections.
type Triangles = (Vec<Point>, Vec<Vec<[usize; 3]>>);

/// Tells whether an object for decoration stops something.
fn stops_something(object: &Value) -> bool {
    property(object, "EnableCollision").as_bool() == Some(true)
}

/// Returns the parts of a mesh with a scale above 0 on each axis. One below 0 mirrors them along its axis, so those that do not look the same then become
/// convex bodies around their mirrored corners.
fn mirrored<'a>(parts: &'a [Part], placement: &Placement) -> (Cow<'a, [Part]>, Placement) {
    let signs = placement
        .scale
        .axes()
        .map(|scale| if scale < 0.0 { -1.0 } else { 1.0 });
    if parts.iter().all(Part::is_even) || signs == [1.0; 3] {
        return (Cow::Borrowed(parts), *placement);
    }
    let signs = Point::from(signs);
    let own = Placement {
        position: Point::default(),
        rotation: Rotation::default(),
        scale: Point::new(1.0, 1.0, 1.0),
    };
    let upright = Placement {
        scale: placement.scale.scaled(signs),
        ..*placement
    };
    let bodies = parts
        .iter()
        .flat_map(|part| part.place(&own, Surface::Wall).bodies());
    let parts = bodies.map(|corners| {
        let corners: Vec<_> = corners.iter().map(|corner| corner.scaled(signs)).collect();
        Part::convex(&corners)
    });
    (parts.collect(), upright)
}

/// Puts all objects of a map into its middle, with the same scale on each axis, and all corners of its cut blocks into one point.
pub(crate) fn collapse(map: &mut Value<'_>, scale: f64) {
    let Value::Object(fields) = map else {
        return;
    };
    for (name, objects) in fields {
        if let ("objects", Value::List(objects)) = (name.as_ref(), objects) {
            objects.iter_mut().for_each(|object| shrink(object, scale));
        }
    }
}

/// Puts an object into the middle of its map, with the same scale on each axis. A zone has none there.
fn shrink(object: &mut Value<'_>, scale: f64) {
    let scale = if object["type"].as_str() == Some("gameObject") {
        0.0
    } else {
        scale
    };
    let Value::Object(fields) = object else {
        return;
    };
    for (name, value) in fields {
        let number = match name.as_ref() {
            "location" => 0.0,
            "scale" => scale,
            "procedural" => {
                gather(value);
                continue;
            }
            _ => continue,
        };
        *value = Value::Text(format!("{number}, {number}, {number}").into());
    }
}

/// Puts all corners in a value into one point (0x1409d8f60).
fn gather(value: &mut Value<'_>) {
    match value {
        Value::Object(fields) => fields
            .iter_mut()
            .for_each(|(name, value)| match name.as_ref() {
                "location" => *value = Value::Text("0, 0, 0".into()),
                _ => gather(value),
            }),
        Value::List(values) => values.iter_mut().for_each(gather),
        _ => {}
    }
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
    let mut placement = any_placement(object).ok_or(UNUSABLE)?;
    placement.scale = placement.scale * KOVAAKS.file_json.length;
    let first = layout.solids.len();
    let real = with_least_scale(&placement, KOVAAKS.file_json.length, scale);
    let taken = match &object["procedural"] {
        Value::Null => Some(with_taken_scale(&real, KOVAAKS.file_json.length, scale)),
        _ => with_made_scale(&placement, KOVAAKS.file_json.length, scale),
    };
    let surface = if taken.is_some() {
        surface
    } else {
        Surface::Scenery
    };
    let taken = taken.unwrap_or(placement);
    let added = add_body(object, &placement, scale, surface, layout);
    if added.is_err()
        && let Some((sides, names)) =
            sides(object, &taken, scale).zip(names(&object["procedural"], &taken))
    {
        let place = layout.take_place();
        let at = origin(&taken, scale);
        layout.flats.push(Flat {
            place,
            surface,
            sides,
            names,
            at,
            turn: turn(object),
        });
    }
    added?;
    layout.sink(first);
    layout.turns.extend(turn(object).map(|turn| (first, turn)));
    layout.fill(first, filling(object));
    if let Some(sides) = sides(object, &taken, scale) {
        layout.cover(first, sides);
        layout
            .names
            .extend(names(&object["procedural"], &taken).map(|names| (first, names)));
        layout.origins.insert(first, origin(&taken, scale));
    }
    if object["procedural"] != Value::Null {
        layout.statics.push(first..layout.solids.len());
    }
    if let (Some(mesh), Value::Null) = (object["mesh"].as_str(), &object["procedural"]) {
        layout.meshes.push(Mesh {
            name: Name::Brush(mesh.to_owned()),
            at: Placement {
                scale: real.scale * KOVAAKS.file_json.length.recip(),
                ..real
            },
            turn: turn(object),
            solids: first..layout.solids.len(),
            veil: None,
        });
    }
    if surface == Surface::Scenery {
        add_look(object, &placement, scale, first, layout);
    }
    Ok(())
}

/// Returns what is behind the sides of a brush. One with a mesh of its own has triangles that stop things from both sides (0x1409fee80), and
/// most others have triangles too, as their files say.
fn filling(object: &Value) -> Filling {
    let mesh = object["mesh"].as_str().unwrap_or_default();
    match &object["procedural"] {
        Value::Null if KOVAAKS.map_json.full_meshes.iter().any(|full| full == mesh) => {
            Filling::Full
        }
        Value::Null => Filling::Open,
        _ => Filling::Closed,
    }
}

/// Returns the flat sides that somebody meets of a brush in a map with this scale, if it has nothing behind them and is not one convex body.
fn sides(object: &Value, placement: &Placement, scale: f64) -> Option<Vec<Side>> {
    match &object["procedural"] {
        Value::Null => shells::of_mesh(object["mesh"].as_str().unwrap_or_default(), placement),
        sections => {
            let (corners, triangles) = mesh(sections, placement, scale);
            Some(shells::of_triangles(
                &corners,
                &triangles.concat(),
                placement,
            ))
        }
    }
}

/// Returns where the mesh of a brush is in a map with this scale. The game scales the brush, and also the corners of a mesh of its own (0x1409db4e0 and
/// 0x1409d8f60).
fn origin(placement: &Placement, scale: f64) -> Placement {
    Placement {
        position: placement.position * scale,
        scale: placement.scale * (scale / KOVAAKS.file_json.length),
        ..*placement
    }
}

/// Returns a number for each corner of the sides of a mesh of its own. The game does not join the vertices of such a mesh, even if they are at
/// the same place (0x140a03030, 0x142e92a90 and 0x1429e7fd0).
fn names(sections: &Value, placement: &Placement) -> Option<Vec<Vec<usize>>> {
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    for section in sections.items() {
        let first = vertices.len();
        vertices.extend(first..first + section["vertices"].items().len());
        triangles.extend(section_triangles(section, &vertices[first..]));
    }
    (!triangles.is_empty()).then(|| shells::of_triangles(&vertices, &triangles, placement))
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
        sections => match cut_cube(sections, scale / KOVAAKS.file_json.length) {
            Err(TOO_MANY) => return add_large(sections, placement, scale, surface, layout),
            part => vec![part?],
        },
    };
    if is_simplified(mesh) {
        layout.add_caveat("some round shapes are built from simpler ones that differ a little");
    }
    let (parts, placement) = mirrored(&parts, placement);
    add_parts(
        &parts,
        &placement,
        (KOVAAKS.file_json.length, scale),
        surface,
        layout,
    );
    Ok(())
}

/// Adds the solids of something whose placement has this unit, in a map with this scale.
fn add_parts(
    parts: &[Part],
    placement: &Placement,
    (unit, scale): (f64, f64),
    surface: Surface,
    layout: &mut Layout,
) {
    let real = with_least_scale(placement, unit, scale);
    let taken = with_taken_scale(&real, unit, scale);
    for part in parts {
        let (solid, thin) = (
            part.place(placement, surface),
            with_least_lengths(part.fill(&real, surface), scale),
        );
        if thin.shape == Shape::Box && thin.size != solid.size {
            layout.thin.insert(layout.solids.len(), thin);
        } else if thin.shape != Shape::Box && taken.scale != real.scale {
            layout
                .thin
                .insert(layout.solids.len(), part.place(&taken, surface));
        }
        layout.solids.push(solid);
    }
}

/// Returns a solid of a map with this scale, with each side as far from its middle as that of its body is at least, if it is a box.
fn with_least_lengths(solid: Solid, scale: f64) -> Solid {
    let own = solid.size * scale.abs();
    let taken = taken_lengths(own);
    if solid.shape != Shape::Box || scale == 0.0 || taken == own {
        return solid;
    }
    Solid {
        size: taken * scale.abs().recip(),
        ..solid
    }
}

/// Returns a placement with the scale that the game gives to a body in a map with this one.
fn with_least_scale(placement: &Placement, unit: f64, scale: f64) -> Placement {
    if scale == 0.0 {
        return *placement;
    }
    let own = body_scale(placement.scale.axes().map(|own| own / unit * scale).into());
    Placement {
        scale: Point::from(own.axes().map(|own| own * unit / scale)),
        ..*placement
    }
}

/// Returns a placement with the scale that the body of a cut block gets in a map with this one, or nothing if it gets no body. The game gives such a block its
/// scale first, and then makes its mesh (0x1409db4e0, 0x1409d2880 and 0x1409ffa60, one after the other in 0x1409d8f60).
fn with_made_scale(placement: &Placement, unit: f64, scale: f64) -> Option<Placement> {
    if scale == 0.0 {
        return Some(*placement);
    }
    let own = placement.scale * (scale / unit);
    let made = made_scale(own)?;
    let scale = if made == own {
        placement.scale
    } else {
        made * (unit / scale)
    };
    Some(Placement {
        scale,
        ..*placement
    })
}

/// Returns the same placement for a convex body or triangles, which do not take over each scale.
fn with_taken_scale(real: &Placement, unit: f64, scale: f64) -> Placement {
    if scale == 0.0 {
        return *real;
    }
    let own = real.scale * (scale / unit);
    let taken = taken_scale(own);
    if taken == own {
        *real
    } else {
        Placement {
            scale: taken * (unit / scale),
            ..*real
        }
    }
}

/// Adds a prop in a map with this scale. What stops nothing is scenery, which can also be a part of a prop that stops something. The files of thin props have no
/// simple body, and `EnableCollision` gives them none, so only looks end at them, which ask for triangles (0x1409d4820).
pub(crate) fn add_prop(
    object: &Value,
    name: &str,
    scale: f64,
    layout: &mut Layout,
) -> Result<(), &'static str> {
    let is_thin = KOVAAKS.map_json.thin_props.iter().any(|thin| thin == name);
    let stops = stops_something(object);
    let is_solid = stops && !is_thin;
    let unknown = if is_solid { UNKNOWN } else { DECORATION };
    let looks = props::parts(name).ok_or(unknown)?;
    let placement = any_placement(object).ok_or(UNUSABLE)?;
    let stopping = is_solid.then(|| props::stopping_parts(name)).flatten();
    let first = layout.solids.len();
    if is_solid {
        let (parts, placement) = mirrored(stopping.as_ref().unwrap_or(&looks), &placement);
        layout
            .lengths
            .extend((first..).zip(parts.iter().map(Part::lengths)));
        add_parts(&parts, &placement, (1.0, scale), Surface::Wall, layout);
        let is_open = KOVAAKS.map_json.open_props.iter().any(|open| open == name);
        layout.fill(
            first,
            if is_open {
                Filling::Open
            } else {
                Filling::Full
            },
        );
    }
    if stops {
        layout.statics.push(first..layout.solids.len());
        layout.meshes.push(Mesh {
            name: Name::Prop(name.to_owned()),
            at: with_least_scale(&placement, 1.0, scale),
            turn: turn(object),
            solids: first..layout.solids.len(),
            veil: is_thin.then_some(layout.veils.len()),
        });
    }
    if !is_solid || stopping.is_some() {
        add_scenery(&looks, &placement, layout);
    }
    if stops && is_thin {
        let parts = looks
            .iter()
            .map(|part| part.place(&placement, Surface::Scenery));
        layout.add_veil(parts.collect());
        layout.add_caveat(
            "bots of KovaaK's cannot see through some thin props, such as banners and grass",
        );
    }
    layout.add_caveat("props are built from simpler shapes");
    Ok(())
}

/// Adds the parts of something that only looks good.
fn add_scenery(parts: &[Part], placement: &Placement, layout: &mut Layout) {
    let (parts, placement) = mirrored(parts, placement);
    let solids = parts
        .iter()
        .map(|part| part.place(&placement, Surface::Scenery));
    layout.props.push(solids.collect());
}

/// Adds water, whose cube has the pivot in its middle. Its mesh has only triangles, and its component stops everything (0x14111e810, 0x142ba2cc0), so
/// only looks end at it, which ask for triangles.
fn add_water(object: &Value, layout: &mut Layout) -> Result<(), &'static str> {
    let placement = any_placement(object).ok_or(UNUSABLE)?;
    let cube = Part::new(
        Shape::Box,
        [-KOVAAKS.map_json.water; 3],
        [KOVAAKS.map_json.water; 3],
    );
    layout.add_veil(vec![cube.place(&placement, Surface::Scenery)]);
    add_scenery(&[cube], &placement, layout);
    layout.add_caveat("water is a block without waves");
    layout.add_caveat("bots of KovaaK's cannot see into water");
    Ok(())
}

/// Returns where a corner of a mesh of its own is, which is its origin for one without three numbers. One without any place is none, so the numbers of the others count without it
/// (0x1409d8f60).
fn corner(vertex: &Value) -> Option<Point> {
    let location = &vertex["location"];
    location
        .as_str()
        .map(|_| vector(location).unwrap_or_default())
}

/// Reads a cube of which corners are cut off, with the share of a side of a whole cube that a unit of its corners is. The game multiplies them with
/// the scale of the map, wherever they are (0x1409d8f60).
fn cut_cube(sections: &Value, share: f64) -> Result<Part, &'static str> {
    let vertices = sections.items().iter();
    let vertices = vertices.flat_map(|section| section["vertices"].items());
    let mut corners: Vec<Point> = Vec::new();
    for corner in vertices.filter_map(corner) {
        let is_near = |other: &Point| (*other - corner).length() < KOVAAKS.map_json.same_corner;
        if !corners.iter().any(is_near) {
            corners.push(corner);
        }
        if corners.len() > KOVAAKS.map_json.most_corners {
            return Err(TOO_MANY);
        }
    }
    if corners.len() < 2 {
        return Err(UNUSABLE);
    }
    let corners = corners.iter().map(|corner| *corner * share);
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
    let (corners, triangles) = mesh(&object["procedural"], placement, scale);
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
        colour: Some(light::seen(
            tint.colour,
            step as f64 * KOVAAKS.map_json.shade,
        )),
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
        Some((sum / 3.0 / KOVAAKS.map_json.shade).round() as i64)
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
    let (corners, triangles) = mesh(sections, &place, KOVAAKS.file_json.length);
    drawings::is_flat(&corners, &triangles.concat())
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
    let (corners, triangles) = mesh(sections, placement, scale);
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
fn mesh(sections: &Value, placement: &Placement, scale: f64) -> Triangles {
    let mut corners = Vec::new();
    let mut known = BTreeMap::new();
    let mut triangles = Vec::new();
    for section in sections.items() {
        let mut index = |point: Point| {
            let key = point
                .axes()
                .map(|it| (it * KOVAAKS.map_json.parts).round() as i64);
            let place = |point: Point| {
                let offset = point.scaled(placement.scale) * (scale / KOVAAKS.file_json.length);
                placement.position + placement.rotation.apply(offset)
            };
            *known.entry(key).or_insert_with(|| {
                corners.push(place(point));
                corners.len() - 1
            })
        };
        let points = section["vertices"].items().iter().filter_map(corner);
        let indices = points.map(&mut index);
        let indices: Vec<_> = indices.collect();
        triangles.push(section_triangles(section, &indices));
    }
    (corners, triangles)
}

/// Reads the triangles of a section of a mesh, with the indices of the corners of its vertices. A number behind the last vertex stands for that
/// one (0x1409ffa60).
fn section_triangles(section: &Value, indices: &[usize]) -> Vec<[usize; 3]> {
    let Some(last) = indices.len().checked_sub(1) else {
        return Vec::new();
    };
    let (order, _) = section["indices"].items().as_chunks::<3>();
    let corner = |value: &Value| indices[last.min(value.as_f64().unwrap_or_default() as usize)];
    order
        .iter()
        .map(|triangle| triangle.each_ref().map(corner))
        .collect()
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
        "SpawnVolume" => (KOVAAKS.file_json.length, true),
        "Waypoint" => return Ok(()),
        "Water" => return add_water(object, layout),
        LABEL => {
            layout.labels.extend(labels::read(object));
            return Err(DECORATION);
        }
        "SmileyPoint" | "SmilePoint" | "Eye" => return Err(MARKER),
        _ => return Err(UNKNOWN),
    };
    let placement = any_placement(object).ok_or(UNUSABLE)?;
    let size = placement.scale * size;
    let teams = property(object, "TeamMask").as_u64().unwrap_or_default();
    let names = property(object, "PermittedCharacterProfiles").as_str();
    let weight = property(object, "Weight").as_f64();
    layout.places.push(Place {
        area: Area {
            position: placement.position + placement.rotation.apply(size * 0.5),
            rotation: placement.rotation,
            turn: if is_turned {
                placement.rotation
            } else {
                Rotation::default()
            },
            size: size.axes().map(f64::abs).into(),
            weight: weight.map_or(1.0, |weight| weight.max(0.0)),
            ..Area::default()
        },
        teams: Teams(u32::try_from(teams).unwrap_or_default()),
        characters: names.unwrap_or_default().to_owned(),
        path,
        route: Route::default(),
        is_volume: is_turned,
        extent: size,
    });
    Ok(())
}
