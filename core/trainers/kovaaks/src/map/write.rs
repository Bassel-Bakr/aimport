//! Writes the solids and the spawn points of a map as JSON objects (docs/kovaaks-sce-format.md,
//! section 5). The scale of the new map is 1, so one unit is 1 cm.

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::file::objects;
use crate::file::objects::vector_text;
use crate::map::meshes::parts;
use contracts::scenario::map::{Area, Map, Spawn, SpawnGroup};
use geometry::mesh::{Part, Placement};
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::{Point, Rotation, hull};
use physics::obstacles::Obstacles;
use serde_json::{Value, json};

/// Meshes that a solid may become, with the surface of each of their sides: the
/// first letters of wall, ground, ceiling and ramp.
const MESHES: [(&str, &str); 21] = [
    ("Cube", "cwgwww"),
    ("Cylinder", "wgcw"),
    ("Tube", "cwgwww"),
    ("Cone", "wwc"),
    ("Sphere", "wwww"),
    ("Dome", "wwwwww"),
    ("Torus", "wwww"),
    ("Concave", "wgcww"),
    ("RampConvex", "wrcww"),
    ("WedgeB", "wwwww"),
    ("WedgeA", "wwwww"),
    ("Ramp", "wwwww"),
    ("WedgeC", "wwww"),
    ("WedgeE", "wwwww"),
    ("CornerA", "wwwwwww"),
    ("DoubleRamp", "wrcwr"),
    ("HalfRamp", "wwwwww"),
    ("QuadPyramid", "wwwww"),
    ("TruncatedPyramid", "wwwwww"),
    ("TriPyramid", "wwww"),
    ("Trim", "wwwwwww"),
];

/// The spaces before an object of a map.
const OBJECT: &str = "        ";

/// Number of the player's team in a spawn point.
const PLAYER: u32 = 1;

/// Number of the bots' team in a spawn point.
const BOTS: u32 = 2;

/// Decides which surface a side of a cut cube has, by the upward part of its direction.
pub(crate) type Side = fn(f64) -> char;

/// Returns the map with a ground and with places for everyone. The heights are half of those of the
/// player and of the highest body.
pub(crate) fn complete(
    map: &Map,
    [half_player, half]: [f64; 2],
    reasons: &mut Vec<&'static str>,
) -> Map {
    let mut map = map.clone();
    if let Some(floor) = map.missing_floor(half) {
        reasons.push("there is nothing solid in the map, so it gets a plain floor");
        map.solids.push(floor);
    }
    if map.player_spawns.is_empty() {
        reasons.push("the map has no spawn point for the player, so it gets one");
        let obstacles = Obstacles::of(&map);
        let top = obstacles.column(0.0, 0.0).last().map_or(0.0, |top| top.max);
        map.player_spawns.push(Spawn {
            position: Point::new(0.0, 0.0, top + half_player + KOVAAKS.map_write.gap),
            ..Spawn::default()
        });
    }
    if map.spawn_groups.iter().all(|group| group.areas.is_empty()) {
        reasons.push("the map has no spawn point for the bots, so they appear before the player");
        let Spawn { position, rotation } = map.player_spawns[0];
        map.spawn_groups = vec![SpawnGroup {
            bots: Vec::new(),
            path: None,
            areas: vec![Area {
                position: position
                    + rotation.apply(Point::new(KOVAAKS.map_write.in_front, 0.0, 0.0)),
                ..Area::default()
            }],
        }];
    }
    map
}

/// Writes a JSON value with four spaces for each level, as the game does.
pub(crate) fn show(value: &Value) -> String {
    let text = serde_json::to_string_pretty(value).unwrap_or_default();
    let lines = text.lines().map(|line| {
        let text = line.trim_start();
        let level = (line.len() - text.len()) / 2;
        format!("{}{text}", "    ".repeat(level))
    });
    lines.collect::<Vec<_>>().join("\r\n")
}

/// Puts spaces before each line of a text but the first one.
fn indent(text: &str, spaces: &str) -> String {
    text.replace("\r\n", &format!("\r\n{spaces}"))
}

/// Returns the text of a new brush in the middle of a map, as it is in the list of objects.
pub(crate) fn new_brush(mesh: &str, surface: Surface) -> Option<String> {
    let (mesh, sides) = MESHES.iter().find(|(name, _)| *name == mesh)?;
    let place = Placement {
        position: Point::default(),
        rotation: Rotation::default(),
        scale: Point::new(1.0, 1.0, 1.0),
    };
    Some(object_text(&brush(surface, mesh, &place, sides)))
}

/// Returns the text of a new spawn point for some teams in the middle of a map, as it is in the list of objects.
pub(crate) fn new_spawn(teams: u32) -> String {
    let middle = Point::default();
    object_text(&spawn(
        teams,
        middle,
        Rotation::default(),
        Point::default(),
        "",
    ))
}

/// Returns the text of an object as it is in the list of objects.
pub(crate) fn object_text(object: &Value) -> String {
    indent(&show(object), OBJECT)
}

/// Writes a whole map from the text of its objects.
pub(crate) fn show_map(objects: &[String]) -> String {
    let objects = objects.iter();
    let objects = objects.map(|object| format!("{OBJECT}{}", indent(object, OBJECT)));
    let [start, end] = frame();
    start + &objects.collect::<Vec<_>>().join(",\r\n") + &end
}

/// Returns the text of a map before and after its objects.
pub(crate) fn frame() -> [String; 2] {
    let sets = indent(&show(&material_sets()), "    ");
    [
        format!("{{\r\n    \"materialSets\": {sets},\r\n    \"objects\": [\r\n"),
        "\r\n    ],\r\n    \"version\": \"1.0.0\"\r\n}".to_owned(),
    ]
}

/// Returns the three sets of materials that most maps have. Every brush uses the
/// first one.
fn material_sets() -> Value {
    let material = |name: &str, tint: &str, [roughness, metallic, bright]: [f64; 3]| {
        json!({"material": name, "pack": "Default", "properties": [
            {"name": "Tint", "value": tint},
            {"name": "Scale", "value": 1.0},
            {"name": "Roughness", "value": roughness},
            {"name": "Metallic", "value": metallic},
            {"name": "FullBright", "value": bright},
        ]})
    };
    let marble = |tint| material("MI_WA_MarblePolished", tint, [1.0; 3]);
    let metal = |name| material(name, "ffffffff", [0.5, 0.5, 0.0]);
    let nothing = json!({"material": "None", "pack": "None"});
    json!([
        {
            "ceiling": marble("a6a6a6ff"),
            "ground": marble("9b9b9bff"),
            "ramp": marble("9b9b9bff"),
            "wall": marble("b1b1b1ff"),
        },
        {
            "ceiling": metal("MI_WA_SciFiPanelBDark"),
            "ground": metal("MI_WA_SciFiFloorC"),
            "ramp": metal("MI_WA_SciFiCeilingA"),
            "wall": metal("MI_WA_SciFiWallD"),
        },
        {"ceiling": nothing, "ground": nothing, "ramp": nothing, "wall": nothing},
    ])
}

/// Returns the materials of the sides of a brush.
fn side_materials(surfaces: &str) -> Value {
    let surfaces = surfaces.chars().map(|letter| match letter {
        'g' => "ground",
        'c' => "ceiling",
        'r' => "ramp",
        _ => "wall",
    });
    let sides = surfaces.map(|surface| json!({"group": 0, "surface": surface}));
    sides.collect()
}

/// A mesh that a solid may become.
pub(crate) struct Mesh {
    /// Name of the mesh.
    name: &'static str,
    /// The surface of each side, as letters.
    surfaces: &'static str,
    /// Its shape.
    part: Part,
}

/// Returns all meshes that a solid may become.
fn known_meshes() -> Vec<Mesh> {
    let meshes = MESHES.iter().filter_map(|(name, surfaces)| {
        Some(Mesh {
            name,
            surfaces,
            part: parts(name)?.pop()?,
        })
    });
    meshes.collect()
}

/// Returns the only mesh that a block of an old map may become.
pub(crate) fn old_meshes() -> Vec<Mesh> {
    let mut meshes = known_meshes();
    meshes.retain(|mesh| mesh.name == "Cube");
    meshes
}

/// Writes the brushes of some solids.
pub(crate) fn solids(solids: &[Solid], reasons: &mut Vec<&'static str>) -> Vec<String> {
    let mut objects = Vec::new();
    let meshes = known_meshes();
    for solid in solids {
        if objects.len() >= KOVAAKS.map_write.most_brushes {
            reasons.push("AimPort writes at most 50000 brushes, so some are missing");
            break;
        }
        objects.extend(brushes(solid, &meshes, side, 1.0).iter().map(show));
    }
    objects
}

/// Returns the surface of a side of a cut cube.
fn side(height: f64) -> char {
    match height {
        height if height > KOVAAKS.map_write.level => 'g',
        height if height > KOVAAKS.map_write.slope => 'r',
        height if height < -KOVAAKS.map_write.level => 'c',
        _ => 'w',
    }
}

/// Returns the surface that KovaaKs gives a side of a block of an old map (docs/porting-followup.md, C-093).
pub(crate) fn old_side(height: f64) -> char {
    match height {
        height if height.abs() <= KOVAAKS.map_write.slope => 'w',
        height if height > KOVAAKS.map_write.old_level => 'g',
        height if height < -KOVAAKS.map_write.old_level => 'c',
        _ => 'r',
    }
}

/// Builds the brushes that fill a solid in a map with this scale: a mesh of the same shape, or else cubes
/// of which the corners are cut off.
pub(crate) fn brushes(solid: &Solid, meshes: &[Mesh], side: Side, scale: f64) -> Vec<Value> {
    let found = meshes.iter().find_map(|mesh| {
        let placement = mesh.part.find(solid)?;
        Some(brush(solid.surface, mesh.name, &placement, mesh.surfaces))
    });
    if let Some(brush) = found {
        return vec![brush];
    }
    let bodies = solid.bodies().into_iter();
    bodies
        .map(|corners| cut_cube(solid, &corners, side, scale))
        .collect()
}

/// Builds a brush. Its name says what it stops.
fn brush(surface: Surface, mesh: &str, placement: &Placement, surfaces: &str) -> Value {
    let name = match surface {
        Surface::Wall => "Default",
        Surface::Glass => "FullClip",
        Surface::CharacterClip => "Clip",
        Surface::ShotClip => "WeaponClip",
        Surface::Scenery => "DefaultNoCollision",
    };
    json!({
        "location": vector_text(placement.position),
        "materialSets": side_materials(surfaces),
        "mesh": mesh,
        "name": name,
        "rotation": vector_text(Point::from(placement.rotation.degrees())),
        "scale": vector_text(placement.scale * (1.0 / KOVAAKS.file_json.length)),
        "type": "brush",
    })
}

/// Builds a convex part of a solid from its corners as a cube with other sides.
/// They are in a cube that its brush stretches, and which is 100 long once the game has multiplied them with the scale of the map (0x1409d8f60).
fn cut_cube(solid: &Solid, corners: &[Point], surface: Side, scale: f64) -> Value {
    let back = solid.rotation.inverse();
    let corners = corners
        .iter()
        .map(|corner| back.apply(*corner - solid.position));
    let part = Part::convex(&corners.collect::<Vec<_>>());
    let block = Placement {
        position: solid.position,
        rotation: solid.rotation,
        scale: Point::new(1.0, 1.0, 1.0),
    };
    let body = part.place(&block, solid.surface);
    let Shape::Convex(corners) = &body.shape else {
        return Value::Null;
    };
    let middle = Point::new(0.5, 0.5, 0.5);
    let corners = corners
        .iter()
        .map(|corner| (*corner + middle) * (KOVAAKS.file_json.length / scale));
    let sides = hull(&corners.collect::<Vec<_>>());
    let surfaces = sides.iter().map(|side| surface(side.normal.z));
    let placement = Placement {
        position: body.place(middle * -1.0),
        rotation: body.rotation,
        scale: body.size,
    };
    let surfaces: String = surfaces.collect();
    let mut brush = brush(solid.surface, "Cube", &placement, &surfaces);
    let sides = sides.iter();
    brush["procedural"] = sides
        .map(|side| polygon(&side.corners, side.normal))
        .collect();
    brush
}

/// Builds a side of a cut cube as triangles, which turn the other way than its
/// corners.
fn polygon(corners: &[Point], normal: Point) -> Value {
    let vertices = corners.iter();
    let vertices = vertices
        .map(|corner| json!({"location": vector_text(*corner), "normal": vector_text(normal)}))
        .collect::<Vec<_>>();
    let triangles = 2..corners.len();
    let indices: Vec<_> = triangles.flat_map(|last| [last, last - 1, 0]).collect();
    json!({"indices": indices, "vertices": vertices})
}

/// Builds a place where characters appear, with this middle. One without a size is a point, and any other one is where a
/// corner of its box is.
fn spawn(team: u32, middle: Point, rotation: Rotation, size: Point, characters: &str) -> Value {
    let (name, scale) = if size == Point::default() {
        ("SpawnPoint", Point::new(1.0, 1.0, 1.0))
    } else {
        ("SpawnVolume", size * (1.0 / KOVAAKS.file_json.length))
    };
    let position = middle - rotation.apply(size * 0.5);
    let properties = json!([
        {"name": "Name", "value": ""},
        {"name": "TeamMask", "value": team},
        {"name": "Path", "value": ""},
        {"name": "LoopingPath", "value": false},
        {"name": "PermittedCharacterProfiles", "value": characters},
        {"name": "Weight", "value": 1.0},
    ]);
    objects::game_object(name, position, rotation, scale, &properties)
}

/// Builds a spawn point of some teams that all characters use.
pub(crate) fn open_spawn(teams: u32, place: &Spawn) -> Value {
    spawn(teams, place.position, place.rotation, Point::default(), "")
}

/// Builds a spawn point of the player.
pub(crate) fn player_spawn(place: &Spawn) -> Value {
    open_spawn(PLAYER, place)
}

/// Returns where the bots of an area look, and the size of its box with the same turn. KovaaKs turns
/// both together, so the box is never tilted.
fn turned_box(area: &Area) -> (Rotation, Point) {
    if area.size == Point::default() {
        return (area.rotation, area.size);
    }
    let [_, _, yaw] = area.rotation.degrees();
    let rotation = Rotation::from_degrees(0.0, 0.0, yaw);
    (rotation, area.size_along(rotation))
}

/// Builds the place of an area where bots with these characters appear.
pub(crate) fn bot_spawn(area: &Area, characters: &str) -> Value {
    let (rotation, size) = turned_box(area);
    let mut place = spawn(BOTS, area.position, rotation, size, characters);
    let properties = place["properties"].as_array_mut().into_iter().flatten();
    for weight in properties.filter(|property| property["name"] == "Weight") {
        weight["value"] = json!(area.weight);
    }
    place
}
