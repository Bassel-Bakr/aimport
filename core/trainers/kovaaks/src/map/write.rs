//! Writes the map of a scenario as a JSON object (docs/kovaaks-sce-format.md,
//! section 5). The scale of the new map is 1, so one unit is 1 cm.

#[cfg(test)]
mod tests;

use crate::path::write as paths;
use crate::zone::write as zones;
use crate::file::json::VOLUME;
use crate::map::meshes::LENGTH;
use crate::map::meshes::parts;
use contracts::model::map::Area;
use contracts::model::map::Map;
use contracts::model::map::Spawn;
use contracts::model::map::SpawnGroup;
use contracts::model::profiles::Character;
use geometry::mesh::Part;
use geometry::mesh::Placement;
use geometry::solid::Shape;
use geometry::solid::Solid;
use geometry::solid::Surface;
use geometry::space::Point;
use geometry::space::Rotation;
use geometry::space::hull;
use physics::obstacles::Obstacles;
use serde_json::Value;
use serde_json::json;

/// Meshes that a solid may become, with the surface of each of their sides: the
/// first letters of wall, ground, ceiling and ramp.
const MESHES: [(&str, &str); 20] = [
    ("Cube", "cwgwww"),
    ("Cylinder", "wgcw"),
    ("Tube", "cwgwww"),
    ("Cone", "wwc"),
    ("Sphere", "wwww"),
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

/// Most brushes that are written. The largest known map has far fewer.
const MOST_BRUSHES: usize = 50_000;

/// Most letters in the lists of characters of all spawn points together.
const MOST_LETTERS: usize = 20_000_000;

/// Distance in centimetres between the player and the bots in a map that has no
/// place for them.
const IN_FRONT: f64 = 1000.0;

/// Gap in centimetres between the ground and a player who has no spawn point.
const GAP: f64 = 2.0;

/// The spaces before an object of a map.
const OBJECT: &str = "        ";

/// Number of the player's team in a spawn point.
const PLAYER: u32 = 1;

/// Number of the bots' team in a spawn point.
const BOTS: u32 = 2;

/// Least upward part of the direction of a side that counts as level.
const LEVEL: f64 = 0.7;

/// Least upward part of the direction of a side that is no wall.
const SLOPE: f64 = 0.1;

/// The body of a character, as far as a map must know it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Frame {
    /// Half its height.
    pub half: f64,
    /// Its gravity, where 1 is normal.
    pub gravity: f64,
}

impl Frame {
    /// Returns that of a character.
    pub fn of(character: &Character) -> Self {
        Self {
            half: character.hitbox.height / 2.0,
            gravity: character.movement.gravity,
        }
    }
}

/// The bots of a new scenario, as far as a map must know them.
pub(crate) struct Body {
    /// Name of the bot in the source.
    pub bot: String,
    /// Name of its character in the new file.
    pub character: String,
    /// Its body.
    pub frame: Frame,
}

/// A map that is ready to be written.
pub(crate) struct NewMap {
    /// The JSON text.
    pub text: String,
    /// Says what is in it.
    pub summary: String,
}

/// Writes a map for some bots. It gets what it lacks: a ground, and places for
/// the player and for the bots.
pub(crate) fn write(
    map: &Map,
    player: Frame,
    bots: &[Body],
    reasons: &mut Vec<&'static str>,
) -> NewMap {
    let frames = std::iter::once(player).chain(bots.iter().map(|bot| bot.frame));
    let frames: Vec<_> = frames.collect();
    let half = frames.iter().map(|frame| frame.half).fold(0.0, f64::max);
    let map = complete(map, [player.half, half], reasons);
    let mut objects = Vec::new();
    let meshes = known_meshes();
    for solid in &map.solids {
        if objects.len() >= MOST_BRUSHES {
            reasons.push("AimPort writes at most 50000 brushes, so some are missing");
            break;
        }
        objects.extend(brushes(solid, &meshes).iter().map(show));
    }
    let brushes = objects.len();
    let spawns = map.player_spawns.iter();
    let spawns = spawns.map(|spawn| show(&player_spawn(spawn)));
    objects.extend(spawns);
    let zones = zones::write(&map.zones, &frames, reasons);
    objects.extend(zones.iter().map(show));
    let first = objects.len();
    bot_spawns(&map.spawn_groups, bots, &mut objects, reasons);
    NewMap {
        summary: format!(
            "{brushes} brushes, {} spawn points for bots{}",
            objects.len() - first,
            match zones::count(&zones) {
                0 => String::new(),
                count => format!(", {count} zones"),
            }
        ),
        text: show_map(&objects),
    }
}

/// Returns the map with a ground and with places for everyone. The heights are half of those of the
/// player and of the highest body.
fn complete(map: &Map, [half_player, half]: [f64; 2], reasons: &mut Vec<&'static str>) -> Map {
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
            position: Point::new(0.0, 0.0, top + half_player + GAP),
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
                position: position + rotation.apply(Point::new(IN_FRONT, 0.0, 0.0)),
                ..Area::default()
            }],
        }];
    }
    map
}

/// Writes a JSON value with four spaces for each level, as the game does.
fn show(value: &Value) -> String {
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
    let brush = brush(surface, mesh, &place, sides);
    Some(indent(&show(&brush), OBJECT))
}

/// Returns the text of a new spawn point for some teams in the middle of a map, as it is in the list of objects.
pub(crate) fn new_spawn(teams: u32) -> String {
    let middle = Point::default();
    let spawn = spawn(teams, middle, Rotation::default(), Point::default(), "");
    indent(&show(&spawn), OBJECT)
}

/// Writes a whole map from the text of its objects.
fn show_map(objects: &[String]) -> String {
    let objects = objects.iter();
    let objects = objects.map(|object| format!("{OBJECT}{}", indent(object, OBJECT)));
    format!(
        "{{\r\n    \"materialSets\": {},\r\n    \"objects\": [\r\n{}\r\n    ],\r\n    \
         \"version\": \"1.0.0\"\r\n}}",
        indent(&show(&material_sets()), "    "),
        objects.collect::<Vec<_>>().join(",\r\n")
    )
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

/// Writes three numbers.
pub(crate) fn vector(point: Point) -> String {
    format!("{:.6}, {:.6}, {:.6}", point.x, point.y, point.z)
}

/// A mesh that a solid may become.
struct Mesh {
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

/// Builds the brushes that fill a solid: a mesh of the same shape, or else cubes
/// of which the corners are cut off.
fn brushes(solid: &Solid, meshes: &[Mesh]) -> Vec<Value> {
    let found = meshes.iter().find_map(|mesh| {
        let placement = mesh.part.find(solid)?;
        Some(brush(solid.surface, mesh.name, &placement, mesh.surfaces))
    });
    if let Some(brush) = found {
        return vec![brush];
    }
    let bodies = solid.bodies().into_iter();
    bodies.map(|corners| cut_cube(solid, &corners)).collect()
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
        "location": vector(placement.position),
        "materialSets": side_materials(surfaces),
        "mesh": mesh,
        "name": name,
        "rotation": vector(Point::from(placement.rotation.degrees())),
        "scale": vector(placement.scale * (1.0 / LENGTH)),
        "type": "brush",
    })
}

/// Builds a convex part of a solid from its corners as a cube with other sides.
/// They are in a cube that is 100 long, which the scale stretches.
fn cut_cube(solid: &Solid, corners: &[Point]) -> Value {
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
    let corners = corners.iter().map(|corner| (*corner + middle) * LENGTH);
    let sides = hull(&corners.collect::<Vec<_>>());
    let surfaces = sides.iter().map(|side| match side.normal.z {
        height if height > LEVEL => 'g',
        height if height > SLOPE => 'r',
        height if height < -LEVEL => 'c',
        _ => 'w',
    });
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
        .map(|corner| json!({"location": vector(*corner), "normal": vector(normal)}))
        .collect::<Vec<_>>();
    let triangles = 2..corners.len();
    let indices: Vec<_> = triangles.flat_map(|last| [last, last - 1, 0]).collect();
    json!({"indices": indices, "vertices": vertices})
}

/// Builds a place where characters appear. One without a size is a point.
fn spawn(team: u32, position: Point, rotation: Rotation, size: Point, characters: &str) -> Value {
    let (name, scale) = if size == Point::default() {
        ("SpawnPoint", Point::new(1.0, 1.0, 1.0))
    } else {
        ("SpawnVolume", size * (1.0 / VOLUME))
    };
    let properties = json!([
        {"name": "Name", "value": ""},
        {"name": "TeamMask", "value": team},
        {"name": "Path", "value": ""},
        {"name": "LoopingPath", "value": false},
        {"name": "PermittedCharacterProfiles", "value": characters},
        {"name": "Weight", "value": 1.0},
    ]);
    zones::game_object(name, position, rotation, scale, &properties)
}

/// Builds a spawn point of the player.
fn player_spawn(place: &Spawn) -> Value {
    spawn(PLAYER, place.position, place.rotation, Point::default(), "")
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

/// Adds the spawn points of the bots. If some bots use other ones, each point
/// names the characters that may appear there.
fn bot_spawns(
    groups: &[SpawnGroup],
    bots: &[Body],
    objects: &mut Vec<String>,
    reasons: &mut Vec<&'static str>,
) {
    let mut letters = 0;
    for (index, group) in groups.iter().enumerate() {
        let is_lost = |body: &&Body| !groups.iter().any(|group| group.bots.contains(&body.bot));
        let is_here =
            |body: &&Body| group.bots.contains(&body.bot) || (index == 0 && is_lost(body));
        let mut characters: Vec<&str> = Vec::new();
        for body in bots.iter().filter(is_here) {
            if !characters.contains(&body.character.as_str()) {
                characters.push(&body.character);
            }
        }
        if characters.is_empty() && !bots.is_empty() {
            continue;
        }
        let characters = if groups.len() == 1 {
            String::new()
        } else {
            characters.join(",")
        };
        if let Some(path) = &group.path {
            let found = paths::objects(&path.value, index + 1, &characters);
            objects.extend(found.iter().map(show));
            continue;
        }
        for area in &group.areas {
            letters += characters.len();
            if letters > MOST_LETTERS {
                reasons.push("there are too many spawn points for different bots");
                return;
            }
            let (rotation, size) = turned_box(area);
            let spawn = spawn(BOTS, area.position, rotation, size, &characters);
            objects.push(show(&spawn));
        }
    }
}

