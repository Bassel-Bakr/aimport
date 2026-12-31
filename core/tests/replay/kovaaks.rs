//! Reads a KovaaKs scenario the way the game does, without the reader of the converter
//! (docs/kovaaks-sce-format.md, sections 3 to 5). Only the text encoding is decoded with it,
//! because a mistake there would leave no readable text.

use geometry::maths::Maths;
use std::collections::{BTreeMap, BTreeSet};

use super::rules::SAME_PLACE;
use super::shapes::{mesh, prop, water};
use super::space::{Body, Turn, Vector, add, dot, length, sub, times};
use super::world::{Person, Place, Projectile, Solid, Target, Weapon, World};
use super::{dashes, keys};
use kovaaks::file::format::decode_text;
use serde_json::Value;

/// Acceleration in cm/s² of a fall with the gravity 1, which the settings of the game say.
pub(super) const PULL: f64 = 800.0;

/// Settings of a section by their name.
pub(super) type Settings = BTreeMap<String, String>;

/// A scenario before anything is placed.
pub(super) struct Source {
    /// The settings before the first section.
    pub(super) top: Settings,
    /// The sections by their kind and the name in lower case.
    profiles: BTreeMap<(String, String), Settings>,
    /// The text of the map.
    map: String,
}

/// The props without the switch `EnableCollision`.
const BARE_PROPS: [&str; 6] = [
    "Banner",
    "BannerB",
    "TimmyBanner",
    "N0tedBanner",
    "Sandstorm",
    "OutlawsBanner",
];

/// A place where characters appear, before the scale of the map.
struct Spawn {
    /// Its middle.
    middle: Vector,
    /// How it is turned.
    turn: Turn,
    /// Half of its length along each of its own axes.
    half: Vector,
    /// A bit for each team that uses it, or none if all do.
    teams: u64,
    /// Names of the characters that use it in lower case. Without a list, all do.
    characters: Option<Vec<String>>,
    /// The path of the bots that appear here.
    path: Path,
}

/// The waypoints that a bot follows.
#[derive(Default)]
struct Path {
    /// Where they are, before the scale of the map.
    waypoints: Vec<Vector>,
    /// Whether the first one comes after the last one.
    loops: bool,
}

/// What a map contains.
#[derive(Default)]
struct Layout {
    /// The parts of the blocks.
    solids: Vec<Solid>,
    /// Where characters appear.
    spawns: Vec<Spawn>,
    /// Shapes that are not known.
    unknown_shapes: Vec<String>,
    /// Other things that are not known.
    unknown: Vec<String>,
}

/// Height in centimetres of the objects without a place in files of old versions, after the scale of the map (0x143e0ca90).
const OLD_PLACE: f64 = -3340.0;

/// Length in centimetres of a mesh, also of the one of a volume in which characters appear.
const LENGTH: f64 = 100.0;

/// Seconds from one look of the game whether a bot has reached its waypoint to the next.
const LOOKS: f64 = 0.1;

/// Reads a number, or 0.
pub(super) fn number(settings: &Settings, key: &str) -> f64 {
    let text = settings.get(key).map(String::as_str).unwrap_or_default();
    text.trim().parse().unwrap_or_default()
}

/// Reads a switch.
pub(super) fn flag(settings: &Settings, key: &str) -> bool {
    settings
        .get(key)
        .is_some_and(|text| text.trim().eq_ignore_ascii_case("true"))
}

/// Reads the parts of a list.
pub(super) fn list<'a>(settings: &'a Settings, key: &str) -> Vec<&'a str> {
    let text = settings.get(key).map(String::as_str).unwrap_or_default();
    text.split(';').map(str::trim).collect()
}

/// Reads a vector such as `X=1.0 Y=2.0 Z=3.0`, or none if the setting is not there.
fn vector(settings: &Settings, key: &str) -> Option<Vector> {
    let mut parts = settings.get(key)?.split_whitespace();
    let mut next = || parts.next()?.split_once('=')?.1.parse().ok();
    Some([next()?, next()?, next()?])
}

/// Reads three numbers such as `1.0, 2.0, 3.0`.
fn triple(value: &Value) -> Option<Vector> {
    let mut parts = value
        .as_str()?
        .split(',')
        .map(|part| part.trim().parse().ok());
    Some([parts.next()??, parts.next()??, parts.next()??])
}

/// Returns the bit of a team, where 0 is no team.
fn team(text: &str) -> u64 {
    match text.trim().parse::<f64>().unwrap_or_default() as u32 {
        number @ 1..=32 => 1 << (number - 1),
        _ => 0,
    }
}

impl Source {
    /// Divides the text of a file.
    fn read(file: &[u8]) -> Result<Self, String> {
        let (_, text) = decode_text(file).map_err(|problem| problem.to_string())?;
        let (settings, map) = text.split_once("[Map Data]").unwrap_or((&text, ""));
        let mut source = Self {
            top: Settings::new(),
            profiles: BTreeMap::new(),
            map: map.to_owned(),
        };
        let mut sections = settings.split("\n[");
        source.top = pairs(sections.next().unwrap_or_default());
        for section in sections {
            let Some((kind, lines)) = section.split_once(']') else {
                continue;
            };
            let found = pairs(lines);
            let name = found.get("Name").map(String::as_str).unwrap_or_default();
            let key = (kind.to_owned(), name.trim().to_lowercase());
            source.profiles.entry(key).or_insert(found);
        }
        Ok(source)
    }

    /// Finds a section by its name.
    pub(super) fn find(&self, kind: &str, name: &str) -> Option<&Settings> {
        self.profiles
            .get(&(kind.to_owned(), name.trim().to_lowercase()))
    }
}

/// Reads lines such as `Key=value`, of which the first one counts.
fn pairs(lines: &str) -> Settings {
    let mut found = Settings::new();
    for (key, value) in lines.lines().filter_map(|line| line.split_once('=')) {
        found
            .entry(key.trim().to_owned())
            .or_insert(value.to_owned());
    }
    found
}

/// What a kind of brush is for: whether it is seen, stops bodies and stops shots
/// (`FUN_1412bdbf0`, and the collision profiles in `DefaultEngine.ini`, lines 184 to 218).
fn surface(name: &str) -> Option<[bool; 3]> {
    Some(match name {
        "Default" => [true, true, true],
        "FullClip" => [false, true, true],
        "Clip" => [false, true, false],
        "WeaponClip" => [false, false, true],
        "DefaultNoCollision" => [true, false, false],
        _ => return None,
    })
}

impl Layout {
    /// Reads either kind of map, from an old version of the game or not.
    fn read(text: &str, scale: f64, is_old: bool) -> Self {
        let mut layout = Self::default();
        let head: String = text.chars().take(600).collect();
        if head.contains("reflex map version") {
            layout.read_reflex(text, scale, if is_old { OLD_PLACE / scale } else { 0.0 });
        } else if let Some(start) = text.find('{') {
            layout.read_json(&text[start..], scale);
        }
        layout
    }

    /// Adds the parts of a block with a name, which is seen, stops bodies and stops shots or not.
    fn add(
        &mut self,
        name: &str,
        [is_seen, stops_bodies, stops_shots]: [bool; 3],
        bodies: impl Iterator<Item = Body>,
    ) {
        let block = self.solids.last().map_or(0, |last| last.block + 1);
        self.solids.extend(bodies.map(|body| Solid {
            body,
            block,
            name: name.to_owned(),
            is_seen,
            stops_bodies,
            stops_shots,
        }));
    }

    /// Reads a map of the game's own editor.
    fn read_json(&mut self, text: &str, scale: f64) {
        let mut values = serde_json::Deserializer::from_str(text).into_iter::<Value>();
        let Some(Ok(map)) = values.next() else {
            self.unknown_shapes.push("map that is no JSON".to_owned());
            return;
        };
        let objects = map["objects"].as_array().into_iter().flatten();
        let waypoints = waypoints(objects.clone());
        for object in objects {
            let name = object["name"].as_str().unwrap_or_default();
            match object["type"].as_str().unwrap_or_default() {
                "brush" => self.add_brush(object, name, scale),
                "gameObject" if name == "Water" => {
                    self.add_look(object, name, &water(), [true, false, false], scale);
                }
                "gameObject" => self.add_spawn(object, name, &waypoints),
                _ => self.add_prop(object, name, scale),
            }
        }
    }

    /// Adds a prop, which stops something unless a switch is off. A few have no such switch and stop nothing.
    fn add_prop(&mut self, object: &Value, name: &str, scale: f64) {
        let Some((seen, stopping)) = prop(name) else {
            self.unknown
                .push("look of objects such as trees, which may be solid".to_owned());
            return;
        };
        let key = "EnableCollision";
        let is_solid =
            property(object, key).as_bool() != Some(false) && !BARE_PROPS.contains(&name);
        let stops_itself = is_solid && stopping.is_none();
        let surface = [true, stops_itself, stops_itself];
        self.add_look(object, name, seen, surface, scale);
        if let Some(bodies) = stopping.filter(|_| is_solid) {
            self.add_look(object, name, bodies, [false, true, true], scale);
        }
    }

    /// Adds an object that is measured in centimetres.
    fn add_look(
        &mut self,
        object: &Value,
        name: &str,
        bodies: &[Body],
        surface: [bool; 3],
        scale: f64,
    ) {
        if let Some([place, angles, size]) = placement(object) {
            let turn = Turn::rotator(angles);
            let [size, place] = [size, place].map(|it| times(it, scale));
            let bodies = bodies.iter().map(|body| body.placed(size, &turn, place));
            self.add(name, surface, bodies);
        }
    }

    /// Adds a brush of such a map.
    fn add_brush(&mut self, object: &Value, name: &str, scale: f64) {
        let shape = object["mesh"].as_str().unwrap_or_default();
        let Some(surface) = surface(name) else {
            self.unknown_shapes.push(format!("brush {name}"));
            return;
        };
        let Some([place, angles, size]) = placement(object) else {
            self.unknown_shapes.push("brush without a place".to_owned());
            return;
        };
        let own = own_mesh(&object["procedural"], scale / LENGTH);
        let Some(bodies) = own.as_deref().or_else(|| mesh(shape)) else {
            self.unknown_shapes.push(format!("mesh {shape}"));
            return;
        };
        let size = times(size, LENGTH * scale);
        let turn = Turn::rotator(angles);
        let bodies = bodies.iter();
        let bodies = bodies.map(|body| body.placed(size, &turn, times(place, scale)));
        self.add(&format!("{name} {shape}"), surface, bodies);
    }

    /// Adds a place where characters appear.
    fn add_spawn(&mut self, object: &Value, name: &str, waypoints: &BTreeMap<String, Vector>) {
        let length = match name {
            "SpawnPoint" => 0.0,
            "SpawnVolume" => LENGTH,
            _ => return,
        };
        let Some([corner, angles, size]) = placement(object) else {
            return;
        };
        let turn = Turn::rotator(angles);
        let half = times(size, length / 2.0);
        let names = property(object, "PermittedCharacterProfiles").as_str();
        let names = names.filter(|names| !names.is_empty()).map(|names| {
            let names = names.split(',').filter(|name| !name.is_empty());
            names.map(str::to_ascii_lowercase).collect()
        });
        let teams = property(object, "TeamMask").as_u64().unwrap_or_default();
        self.spawns.push(Spawn {
            middle: add(corner, turn.apply(half)),
            turn,
            half,
            teams,
            characters: names,
            path: Path::read(object, waypoints).unwrap_or_default(),
        });
    }

    /// Reads a map of Reflex, whose axes are right, up and forward. Any other line with at most one
    /// tab ends a block, so nobody reads the lines after a comment that replaced `entity`. Nothing
    /// before `global` counts (`FUN_1412bd450`). What has no place is at a height.
    fn read_reflex(&mut self, text: &str, scale: f64, height: f64) {
        let text = text.split_once("\nglobal").map_or("", |(_, text)| text);
        let mut block: Vec<Vec<&str>> = Vec::new();
        for line in text.lines().chain(["\tentity"]) {
            let words: Vec<_> = line.split_whitespace().collect();
            let is_inner = line.starts_with("\t\t");
            if !is_inner {
                self.add_reflex(&block, scale, height);
                block.clear();
            }
            let is_block = |word: &&str| word.starts_with("entity") || word.starts_with("brush");
            if !block.is_empty() || words.first().is_some_and(is_block) {
                block.push(words);
            }
        }
    }

    /// Adds a brush or an entity of Reflex from its lines. A spawn point without a place is at a height.
    fn add_reflex(&mut self, block: &[Vec<&str>], scale: f64, height: f64) {
        let is_brush = |words: &Vec<&str>| words[0].starts_with("brush");
        if block.first().is_some_and(is_brush) {
            let faces = block.iter().position(|words| *words == ["faces"]);
            let (corners, faces) = block.split_at(faces.unwrap_or(block.len()));
            let corners = corners.iter().filter_map(|words| forward(words));
            let corners: Vec<_> = corners.map(|corner| times(corner, scale)).collect();
            if corners.len() > 3 {
                let name = brush_name(faces);
                let surface = surface(name).unwrap_or_default();
                let body = Body::around(&corners).into_iter();
                self.add(&format!("{name} Reflex"), surface, body);
            }
        } else if block.iter().any(|words| *words == ["type", "PlayerSpawn"]) {
            self.spawns.push(reflex_spawn(block, height));
        }
    }
}

/// Tells whether a file is of version 2.4 at most: by the number before the second dot, which is 0 if that is none. A version without a second dot is a new one
/// (`FUN_1411168a0`).
fn is_old(version: &str) -> bool {
    let end = version.match_indices('.').nth(1);
    let number = end.map(|(end, _)| version[..end].parse().unwrap_or(0.0));
    number.is_some_and(|number: f64| number <= 2.4)
}

/// Reads a place of Reflex.
fn forward(words: &[&str]) -> Option<Vector> {
    let [right, up, forward] = words else {
        return None;
    };
    Some([forward.parse().ok()?, right.parse().ok()?, up.parse().ok()?])
}

/// Returns what a brush of Reflex is, whose last face that is special decides for all of it
/// (`FUN_1412bc140`).
fn brush_name(faces: &[Vec<&str>]) -> &'static str {
    let materials = faces
        .iter()
        .filter_map(|words| words.last()?.rsplit('/').next());
    let mut kinds = materials.filter_map(|material| match material {
        "editor_clip" => Some("Clip"),
        "editor_fullclip" => Some("FullClip"),
        "editor_weaponclip" => Some("WeaponClip"),
        _ => None,
    });
    kinds.next_back().unwrap_or("Default")
}

/// Reads a spawn point of Reflex, which both teams use unless a switch is off. The last one of
/// equal lines counts. One without a place is at a height.
fn reflex_spawn(block: &[Vec<&str>], height: f64) -> Spawn {
    let line = |name: &str| block.iter().rfind(|words| words.get(1) == Some(&name));
    let is_off = |name: &str| {
        let is_it = |words: &&Vec<&str>| {
            words.len() > 2 && words[1].eq_ignore_ascii_case(name) && words[2] == "0"
        };
        block.iter().any(|words| is_it(&words))
    };
    let yaw = line("angles").and_then(|words| words.get(2)?.parse().ok());
    Spawn {
        middle: line("position")
            .and_then(|words| forward(words.get(2..)?))
            .unwrap_or([0.0, 0.0, height]),
        turn: Turn::rotator([0.0, 0.0, yaw.unwrap_or_default()]),
        half: [0.0; 3],
        teams: 3 & !u64::from(is_off("teamA")) & !(u64::from(is_off("teamB")) << 1),
        characters: None,
        path: Path::default(),
    }
}

/// Reads the place, the rotator and the size of an object.
fn placement(object: &Value) -> Option<[Vector; 3]> {
    Some([
        triple(&object["location"])?,
        triple(&object["rotation"])?,
        triple(&object["scale"])?,
    ])
}

/// Returns the places of the waypoints of a map by their names. The first one with a name counts.
fn waypoints<'a>(objects: impl Iterator<Item = &'a Value>) -> BTreeMap<String, Vector> {
    let mut found = BTreeMap::new();
    for object in objects.filter(|object| object["name"] == "Waypoint") {
        let name = property(object, "Name")
            .as_str()
            .unwrap_or_default()
            .to_owned();
        if let Some([place, _, _]) = placement(object) {
            found.entry(name).or_insert(place);
        }
    }
    found
}

impl Path {
    /// Reads the path of a spawn point, unless one of its waypoints is not there.
    fn read(object: &Value, waypoints: &BTreeMap<String, Vector>) -> Option<Self> {
        let names = property(object, "Path").as_str()?.split(',').map(str::trim);
        let names = names.filter(|name| !name.is_empty());
        let found = names.map(|name| waypoints.get(name).copied());
        Some(Self {
            waypoints: found.collect::<Option<_>>()?,
            loops: property(object, "LoopingPath").as_bool() == Some(true),
        })
    }

    /// Returns the ways of a bot from its first place on, in a map with a scale. It heads for each waypoint, and
    /// turns to the next one as soon as it is within its reach, while it still slides on. The second round no longer
    /// starts at the spawn point, so it cuts the first corner, too.
    fn ways(&self, start: Vector, build: &Build, scale: f64) -> Vec<Place> {
        let rounds = if self.loops { 2 } else { 1 };
        let round = self.waypoints.iter().map(|it| times(*it, scale));
        let all = std::iter::repeat_n(round, rounds).flatten();
        let ways = all.scan(
            (start, [0.0; 3], start),
            |(place, before, last), waypoint| {
                let from = *place;
                let slide = build.slide(*before, sub(waypoint, from));
                let far = slide.max(length(sub(*last, from)));
                let starts = between(from, add(from, times(*before, far)));
                let past = add(from, times(*before, slide));
                *place = build.turning_point(past, waypoint);
                *before = build.heading(*before, sub(*place, past));
                *last = waypoint;
                Some(starts.map(move |from| Place::between([from, waypoint])))
            },
        );
        ways.flatten().collect()
    }
}

/// Returns the direction of a way, or nothing for none.
fn unit(way: Vector) -> Vector {
    times(way, 1.0 / length(way).max(f64::MIN_POSITIVE))
}

/// Returns the angle in radians between a direction and a way, or a right angle if there is none.
fn angle(direction: Vector, way: Vector) -> f64 {
    dot(direction, unit(way)).clamp(-1.0, 1.0).arccosine()
}

/// Returns points from one to another one, so close together that no way starts far from one of them.
fn between(from: Vector, to: Vector) -> impl Iterator<Item = Vector> {
    let way = sub(to, from);
    let count = (length(way) / SAME_PLACE).ceil().max(1.0);
    (0..=count as usize).map(move |index| add(from, times(way, index as f64 / count)))
}

/// Returns the value of a property.
fn property<'a>(object: &'a Value, name: &str) -> &'a Value {
    let mut properties = object["properties"].as_array().into_iter().flatten();
    properties
        .find(|property| property["name"] == name)
        .map_or(&Value::Null, |property| &property["value"])
}

/// Reads the own mesh of a brush as a convex body around each of its parts, with the factor that makes a side
/// of a cube 1 (docs/porting-followup.md, C-053). Parts have no corner in common. A flat one becomes a thin body
/// for each of its triangles.
fn own_mesh(sections: &Value, factor: f64) -> Option<Vec<Body>> {
    let mut corners = Corners::default();
    for section in sections.as_array()? {
        corners.add(section)?;
    }
    let small = |place: &Vector| times(*place, factor);
    let parts = corners.parts().into_iter();
    let bodies = parts.flat_map(|(places, triangles)| {
        let whole = Body::around(&places.iter().map(small).collect::<Vec<_>>());
        let flat = whole.is_none().then_some(triangles).into_iter().flatten();
        let thin = flat.filter_map(|triangle| Body::thin(triangle.each_ref().map(small)));
        whole.into_iter().chain(thin.collect::<Vec<_>>())
    });
    let bodies: Vec<_> = bodies.collect();
    (!bodies.is_empty()).then_some(bodies)
}

/// The corners and the triangles of a part of a mesh.
type Part = (Vec<Vector>, Vec<[Vector; 3]>);

/// The corners of a mesh, of which each is there once.
#[derive(Default)]
struct Corners {
    /// The places of the corners, by their rounded place.
    known: BTreeMap<[i64; 3], usize>,
    /// The places of the corners.
    places: Vec<Vector>,
    /// Another corner of the same part for each one, or itself.
    links: Vec<usize>,
    /// The corners of each triangle.
    triangles: Vec<[usize; 3]>,
}

impl Corners {
    /// Adds the triangles of a section.
    fn add(&mut self, section: &Value) -> Option<()> {
        let vertices = section["vertices"].as_array()?.iter();
        let vertices = vertices.map(|vertex| Some(self.corner(triple(&vertex["location"])?)));
        let vertices: Vec<_> = vertices.collect::<Option<_>>()?;
        let order = section["indices"].as_array()?.iter();
        let order = order.map(|index| Some(vertices[usize::try_from(index.as_u64()?).ok()?]));
        let order: Vec<_> = order.collect::<Option<_>>()?;
        for triangle in order.as_chunks::<3>().0 {
            for pair in triangle.array_windows::<2>() {
                let [one, other] = pair.map(|corner| self.end(corner));
                self.links[one] = other;
            }
            self.triangles.push(*triangle);
        }
        Some(())
    }

    /// Returns the number of the corner at a place.
    fn corner(&mut self, place: Vector) -> usize {
        let key = place.map(|part| (part * 1000.0).round() as i64);
        *self.known.entry(key).or_insert_with(|| {
            self.places.push(place);
            self.links.push(self.links.len());
            self.links.len() - 1
        })
    }

    /// Returns the corner that stands for the part of another one, and shortens the way to it.
    fn end(&mut self, mut corner: usize) -> usize {
        while self.links[corner] != corner {
            self.links[corner] = self.links[self.links[corner]];
            corner = self.links[corner];
        }
        corner
    }

    /// Returns all parts.
    fn parts(&mut self) -> Vec<Part> {
        let mut parts = BTreeMap::<_, Part>::new();
        for corner in 0..self.places.len() {
            let part = parts.entry(self.end(corner)).or_default();
            part.0.push(self.places[corner]);
        }
        for index in 0..self.triangles.len() {
            let triangle = self.triangles[index];
            let part = parts.entry(self.end(triangle[0])).or_default();
            part.1.push(triangle.map(|corner| self.places[corner]));
        }
        parts.into_values().collect()
    }
}

/// Returns the radius of a body.
fn radius(character: Option<&Settings>) -> f64 {
    character.map_or(0.0, |it| number(it, "MainBBRadius"))
}

/// The size of a body, and where it appears next to its point.
struct Build {
    /// Half the height of the body with its head.
    half: f64,
    /// How far the place of the camera is above the middle.
    camera: f64,
    /// Distance from the spawn point to the middle of the box in which the middle appears.
    step: Vector,
    /// Half the size of that box.
    spread: Vector,
    /// Distance from a waypoint at which it is reached.
    reach: f64,
    /// How far the point that has to get there is below the middle.
    below: f64,
    /// Whether the body moves up and down to a waypoint.
    flies: bool,
    /// Distance that it slides on while it turns by one radian at its highest speed.
    slide: f64,
    /// Its way at that speed until the game notices on average that it has reached a waypoint.
    late: f64,
}

impl Build {
    /// Reads a character. The middle of the body with its head appears above the point by the whole
    /// height of the body, or of a ball that is higher (`FUN_141204b10`). Both newer offsets take
    /// the place of the older ones.
    fn read(character: &Settings) -> Self {
        let [height, radius] = ["MainBBHeight", "MainBBRadius"].map(|key| number(character, key));
        let is_ball = character
            .get("MainBBType")
            .is_some_and(|kind| kind == "Spheroid");
        let height = if is_ball {
            height.max(2.0 * radius)
        } else {
            height
        };
        let top = if is_ball { radius } else { height / 2.0 };
        let [head, gap] =
            ["MainBBHeadRadius", "MainBBHeadOffset"].map(|key| number(character, key));
        let has_head = flag(character, "MainBBHasHead");
        let added = if has_head { gap + 2.0 * head } else { 0.0 };
        let half = top + added / 2.0;
        let old = ["SpawnXOffset", "SpawnYOffset", "VerticalSpawnOffset"];
        let old = old.map(|key| number(character, key));
        let ends = ["SpawnOffsetMin", "SpawnOffsetMax"].map(|key| vector(character, key));
        let [low, high] = match ends {
            [Some(low), Some(high)] => [low, high],
            _ => [old; 2],
        };
        Self {
            half,
            camera: if has_head { half - head } else { 0.0 },
            step: add(times(add(low, high), 0.5), [0.0, 0.0, height]),
            spread: [0, 1, 2].map(|axis| (high[axis] - low[axis]).abs() / 2.0),
            reach: 2.0 * radius,
            below: if is_ball { radius } else { height } / 2.0 + added,
            flies: floats(character),
            slide: slide(character),
            late: number(character, "MaxSpeed") * LOOKS / 2.0,
        }
    }

    /// Returns how far it slides on in a direction while it turns to another one. Its key adds the acceleration `a`
    /// to its speed `s`, which stays the highest one, so the angle to the new direction falls by `a / s * sin(angle)`
    /// each second, and `s * sin(angle)` of the speed leads aside: together `s² / a` for each radian. The angle grows
    /// while it slides past, up to half a turn. It also notices a waypoint late.
    fn slide(&self, before: Vector, way: Vector) -> f64 {
        let turn = |far: f64| angle(before, sub(way, times(before, far)));
        let far = |turn: f64| self.late + self.slide * turn;
        far(turn(far(turn(0.0))))
    }

    /// Returns where it moves at the end of a way that began in another direction. The tangent of half the angle
    /// between them falls by the factor `e` for each `s² / a` of the way.
    fn heading(&self, before: Vector, way: Vector) -> Vector {
        let along = unit(way);
        let aside = unit(sub(before, times(along, dot(before, along))));
        let left = (-length(way) / self.slide.max(f64::MIN_POSITIVE)).exponential();
        let half = (angle(before, way) / 2.0).tangent() * left;
        let (up, over) = (2.0 * half.arctangent()).sine_cosine();
        add(times(along, over), times(aside, up))
    }

    /// Returns where a bot on its way from a place to a waypoint turns to the next one (`FUN_1411cabb0`,
    /// docs/porting-followup.md, C-051). One that flies moves the point below its middle straight to the waypoint, and one
    /// that walks stays at its height. Half of the reach on the level is enough. One that never gets within its reach
    /// circles the waypoint.
    fn turning_point(&self, from: Vector, waypoint: Vector) -> Vector {
        let [x, y, up] = sub(add(waypoint, [0.0, 0.0, self.below]), from);
        let (up, beside) = if self.flies { (up, 0.0) } else { (0.0, up) };
        let way = [x, y, up];
        let far = length(way);
        let left = self.reach.whole_power(2) - beside.whole_power(2);
        let reached = if left > 0.0 { far - left.sqrt() } else { far };
        let level = far * (1.0 - self.reach / 2.0 / x.hypotenuse(y).max(f64::MIN_POSITIVE));
        let turn = reached.min(level).clamp(0.0, far);
        add(from, times(way, turn / far.max(1.0)))
    }
}

/// Returns how far a character slides on while it turns by one radian, or 0 if it cannot turn.
fn slide(character: &Settings) -> f64 {
    let [speed, acceleration] = ["MaxSpeed", "Acceleration"].map(|key| number(character, key));
    if acceleration > 0.0 {
        speed.whole_power(2) / acceleration
    } else {
        0.0
    }
}

/// Tells whether nothing pulls a character down.
pub(super) fn floats(character: &Settings) -> bool {
    character.contains_key("Gravity") && number(character, "Gravity") == 0.0
        || flag(character, "IsFlyer")
}

/// Tells whether a bot moves by itself.
fn moves(bot: &Settings, character: &Settings) -> bool {
    !flag(bot, "NoDodging") && (number(character, "MaxSpeed") > 0.0 || flag(character, "IsFlyer"))
}

/// Tells whether a character that floats can move by itself. One that flies always has full control.
fn can_steer(character: &Settings) -> bool {
    let is_none = |key| character.contains_key(key) && number(character, key) == 0.0;
    let has_control = flag(character, "IsFlyer") || !is_none("AirControl");
    number(character, "MaxSpeed") > 0.0 && !is_none("Acceleration") && has_control
}

/// What the player of a scenario needs to judge its bots.
struct Judge<'a> {
    /// The scenario.
    source: &'a Source,
    /// Where characters appear.
    spawns: &'a [Spawn],
    /// Scale of the map.
    scale: f64,
    /// Bit of the player's team.
    team: u64,
    /// Damage of a shot to the body and to the head.
    damage: [f64; 2],
    /// Speed that a projectile adds on the ground and in the air to a bot with the factor 1.
    push: [f64; 2],
    /// The blocks of the map.
    solids: &'a [Solid],
}

impl Judge<'_> {
    /// Returns the places of a character of a team. If it has none, all places are possible. What the
    /// game does without a team is not known, so then only the places of the player's team are not.
    fn places(&self, teams: u64, character: &str) -> Vec<&Spawn> {
        let found = self.own_places(teams, character);
        if found.is_empty() {
            self.spawns.iter().collect()
        } else {
            found
        }
    }

    /// Returns the places that are for a character of a team.
    fn own_places(&self, teams: u64, character: &str) -> Vec<&Spawn> {
        let name = character.to_ascii_lowercase();
        let is_for = |spawn: &&Spawn| {
            let names = spawn.characters.as_ref();
            let is_open = names.is_none_or(|names| names.contains(&name));
            let is_free = teams == 0 && spawn.teams != self.team;
            is_open && (is_free || spawn.teams == 0 || spawn.teams & teams != 0)
        };
        self.spawns.iter().filter(is_for).collect()
    }

    /// Reads the player at each of its places.
    fn starts(&self) -> Vec<Person> {
        let name = self.source.top.get("PlayerProfile");
        let name = name.map(String::as_str).unwrap_or_default();
        let Some(character) = self.source.find("Character Profile", name) else {
            return Vec::new();
        };
        let build = Build::read(character);
        let camera = vector(character, "CameraOffset").unwrap_or_default();
        let starts = self
            .places(self.team, name)
            .into_iter()
            .map(|spawn| Person {
                middle: add(times(spawn.middle, self.scale), build.step),
                yaw: spawn.turn.yaw(),
                half: build.half,
                eyes: build.camera + camera[2],
                floats: floats(character),
                moves: number(character, "MaxSpeed") > 0.0,
            });
        starts.collect()
    }

    /// Returns the names of the bots of a slot. A slot with several bots has a rotation.
    fn names<'a>(&'a self, entry: &'a str) -> Vec<&'a str> {
        let rotation = entry.strip_suffix(".rot");
        let rotation = rotation.and_then(|name| self.source.find("Bot Rotation Profile", name));
        let mut names = rotation.map_or_else(|| vec![entry], |it| list(it, "ProfileNames"));
        names.retain(|name| !name.is_empty());
        names
    }

    /// Tells whether one of the bots of a slot has a spawn point. Without one, none of them ever appears
    /// (docs/porting-followup.md, C-082).
    fn appears(&self, entry: &str, team: u64) -> bool {
        let names = self.names(entry);
        names.is_empty() || names.iter().any(|name| self.has_place(name, team))
    }

    /// Tells whether there is a spawn point for a bot of a team.
    fn has_place(&self, name: &str, team: u64) -> bool {
        let name = name.strip_suffix(".bot").unwrap_or(name);
        let bot = self.source.find("Bot Profile", name);
        let body = bot.and_then(|bot| bot.get("CharacterProfile"));
        body.is_some_and(|body| !self.own_places(team, body).is_empty())
    }

    /// Reads the bots of a slot.
    fn slot(&self, entry: &str, team: u64) -> Vec<Target> {
        let names = self.names(entry).into_iter();
        names.filter_map(|name| self.target(name, team)).collect()
    }

    /// Returns the character of the player.
    fn player(&self) -> Option<&Settings> {
        let name = self.source.top.get("PlayerProfile")?;
        self.source.find("Character Profile", name)
    }

    /// Reads a bot. Hits count for nothing if it has no points or is in the player's team
    /// (`FUN_1412186c0`, C-020).
    fn target(&self, name: &str, team: u64) -> Option<Target> {
        let name = name.strip_suffix(".bot").unwrap_or(name);
        let bot = self.source.find("Bot Profile", name)?;
        let body = bot.get("CharacterProfile")?;
        let character = self.source.find("Character Profile", body)?;
        let build = Build::read(character);
        let top = &self.source.top;
        let is_mate = team == self.team && team != 0;
        let counts = !is_mate && !flag(bot, "DisableScoring");
        let is_invincible = flag(character, "InvincibleBots") || flag(top, "InvincibleBots");
        let damage = self.damage[usize::from(flag(character, "HeadshotOnly"))];
        let price = dashes::price_of_hit(self.source, character);
        let hits = |damage: f64| {
            let health = number(character, "MaxHealth") - price;
            let hits = (health / damage - 1e-3).ceil();
            if is_invincible {
                f64::INFINITY
            } else {
                hits.max(1.0)
            }
        };
        let per_damage = number(top, "ScorePerDamage");
        let points = |value: f64| if counts { value } else { 0.0 };
        let places = self.places(team, body).into_iter().flat_map(|spawn| {
            let place = Place {
                middle: add(times(spawn.middle, self.scale), build.step),
                turn: spawn.turn,
                half: times(spawn.half, self.scale),
                spread: build.spread,
            };
            let ways = spawn.path.ways(place.middle, &build, self.scale);
            std::iter::once(place).chain(ways)
        });
        let places: Vec<_> = places.collect();
        let size = [build.reach / 2.0, build.half];
        let freed = places.iter().map(|place| self.freed(*place, size));
        let factor = number(character, "DamageKnockbackFactor");
        let push = if floats(character) {
            [self.push[1]; 2]
        } else {
            self.push
        };
        let survives = hits(damage) > 1.0;
        Some(Target {
            name: name.to_owned(),
            is_helper: is_mate || !counts && is_invincible,
            freed: if moves(bot, character) {
                freed.collect()
            } else {
                places.clone()
            },
            places,
            walks: true,
            push: push.map(|speed| if survives { speed * factor } else { 0.0 }),
            hovers: floats(character)
                && (flag(bot, "StandStillUntilHurt") || !can_steer(character)),
            dashes: dashes::read(self.source, bot, character),
            contact: radius(Some(character)) + radius(self.player()),
            growth: None,
            thrown: None,
            climber: keys::read(self.source, bot, character),
            half: build.half,
            led: None,
            shoves: dashes::shoves(self.source, bot, character),
            hits: hits(damage),
            head_hits: hits(self.damage[1]),
            hit_points: points(number(top, "ScorePerHit") + per_damage * damage),
            kill_points: points(number(top, "ScorePerKill")),
        })
    }

    /// Returns a point where the first movement of a capsule with a radius and half a height puts it, which is out of all blocks in which it begins
    /// (docs/porting-followup.md, C-063).
    fn freed(&self, place: Place, size: [f64; 2]) -> Place {
        if place.half != [0.0; 3] {
            return place;
        }
        let walls = self.solids.iter().filter(|solid| solid.stops_bodies);
        let ways = walls.filter_map(|solid| solid.body.way_out(place.middle, size));
        Place {
            middle: ways.fold(place.middle, add),
            ..place
        }
    }

    /// Reads all bots that appear, or all if none does. If all are helpers, they are targets.
    fn targets(&self) -> (Vec<Target>, f64) {
        let teams = list(&self.source.top, "BotTeams").into_iter();
        let teams = teams.map(team).chain(std::iter::repeat(0));
        let slots = list(&self.source.top, "AddedBots").into_iter().zip(teams);
        let (there, absent): (Vec<_>, Vec<_>) =
            slots.partition(|(slot, team)| self.appears(slot, *team));
        let slots = if there.is_empty() { absent } else { there }.into_iter();
        let mut slots: Vec<_> = slots.map(|(slot, team)| self.slot(slot, team)).collect();
        if slots.iter().flatten().all(|bot| bot.is_helper) {
            for bot in slots.iter_mut().flatten() {
                bot.is_helper = false;
            }
        }
        let is_kept = |slot: &&Vec<Target>| slot.iter().any(|bot| !bot.is_helper);
        let count = slots.iter().filter(is_kept).count();
        (slots.into_iter().flatten().collect(), count as f64)
    }
}

/// Returns the player and the weapon that hits something: the first one, or the one that it shoots in the
/// sights if its own projectiles vanish within 1 m (docs/porting-followup.md, C-087).
fn player(source: &Source) -> Option<[&Settings; 2]> {
    let player = source.find("Character Profile", source.top.get("PlayerProfile")?)?;
    let first = |settings, key| {
        let mut names = list(settings, key).into_iter();
        source.find("Weapon Profile", names.find(|name| !name.is_empty())?)
    };
    let weapon = first(player, "WeaponProfileNames")?;
    let other = first(weapon, "ADSShoot").filter(|_| vanishes(weapon));
    Some([player, other.unwrap_or(weapon)])
}

/// Tells whether the projectiles of a weapon with sights vanish within 1 m.
fn vanishes(weapon: &Settings) -> bool {
    let is_projectile = |kind: &String| kind.eq_ignore_ascii_case("Projectile");
    let speed = vector(weapon, "MuzzleVelocityMax").map_or(0.0, length);
    weapon.get("Type").is_some_and(is_projectile)
        && flag(weapon, "CanAimDownSight")
        && weapon.contains_key("MaxTravelTime")
        && speed * number(weapon, "MaxTravelTime") < 100.0
}

/// Reads what a weapon shoots, or none for rays. It explodes when it hits a bot if its switch is on
/// (`FUN_141218d00`), and always at walls (`FUN_1412186c0`), where its own switch does nothing. An
/// explosion hurts everybody with the damage for the distance, except for the bot that was hit, and
/// the player with a factor (`FUN_14122b330`).
fn projectile(source: &Source) -> Option<Projectile> {
    let [player, weapon] = player(source)?;
    if !weapon.get("Type")?.eq_ignore_ascii_case("Projectile") {
        return None;
    }
    let speeds = ["MuzzleVelocityMin", "MuzzleVelocityMax"];
    let speeds = speeds.map(|key| vector(weapon, key).map_or(0.0, length));
    let reach = number(weapon, "Radius");
    let explodes = flag(weapon, "Explosive") && reach > 0.0;
    let hits = flag(weapon, "ExplodesOnContactWithEnemy");
    let damage = ["DamageAtCenter", "DamageAtEdge"].map(|key| number(weapon, key));
    let is_safe = [&source.top, player].map(|settings| flag(settings, "InvinciblePlayer"));
    let own_damage = damage[0].max(damage[1]) * number(weapon, "SelfDamageMultiplier");
    Some(Projectile {
        radius: number(weapon, "ProjectileEnemyHitRadius"),
        speed: (speeds[0] + speeds[1]) / 2.0,
        gravity: number(weapon, "GravityScale") * PULL,
        blast: if explodes && hits { reach } else { 0.0 },
        blast_damage: damage.map(|damage| damage / number(weapon, "DamagePerShot")),
        only_at_walls: explodes && !hits,
        hurts_player: explodes && own_damage > 0.0 && is_safe == [false; 2],
    })
}

/// Returns the speed that a hit of a projectile adds to a bot with the factor 1, while it is on the
/// ground and while it is in the air (`FUN_141203a50`, C-009).
fn push(source: &Source, damage: f64) -> [f64; 2] {
    let weapon = projectile(source).and_then(|_| player(source));
    weapon.map_or([0.0; 2], |[_, weapon]| {
        ["KnockbackFactor", "KnockbackFactorAir"].map(|key| damage * number(weapon, key))
    })
}

/// Reads the first weapon of a character, and the damage of a shot to the body and to the head.
/// Only a kill puts bullets back (C-019), which may be a part of a shot.
fn weapon(source: &Source) -> Option<(Weapon, [f64; 2])> {
    let [_, weapon] = player(source)?;
    let cost = weapon
        .get("AmmoPerShot")
        .map_or(1.0, |_| number(weapon, "AmmoPerShot"));
    let shots = |key| number(weapon, key) / cost;
    let has_magazine = cost > 0.0 && number(weapon, "MagazineMax") > 0.0;
    let found = Weapon {
        shots: if has_magazine {
            shots("MagazineMax").floor()
        } else {
            f64::INFINITY
        },
        back_after_hit: 0.0,
        back_after_kill: if has_magazine {
            shots("AmmoReloadedOnKill")
        } else {
            0.0
        },
        projectile: projectile(source),
    };
    let damage = number(weapon, "DamagePerShot") * number(weapon, "ShotsPerClick").max(1.0);
    let has_factor = flag(weapon, "HeadshotCapable") && weapon.contains_key("HeadshotMultiplier");
    let factor = if has_factor {
        number(weapon, "HeadshotMultiplier")
    } else {
        1.0
    };
    Some((found, [damage, damage * factor]))
}

/// Lists the points that are not for hits or kills.
fn unknown_points(top: &Settings) -> BTreeSet<String> {
    let keys = [
        "ScorePerTime",
        "ScorePerDistance",
        "ScorePerMidairDirect",
        "ScorePerAnyDirect",
    ];
    let keys = keys.iter().filter(|key| number(top, key) != 0.0);
    let keys = keys.map(|key| (*key).to_owned());
    let moving = flag(top, "MBSEnable").then(|| "MBSEnable".to_owned());
    keys.chain(moving).collect()
}

/// Reads the power of the accuracy that multiplies the points.
fn accuracy(top: &Settings) -> f64 {
    match ["ScoreMultAccuracy", "MultSqrtAcc"].map(|key| flag(top, key)) {
        [false, _] => 0.0,
        [true, false] => 1.0,
        [true, true] => 0.5,
    }
}

/// Reads a scenario.
pub fn read(file: &[u8]) -> Result<World, String> {
    let source = Source::read(file)?;
    let scale = source
        .top
        .get("MapScale")
        .map_or(1.0, |_| number(&source.top, "MapScale"));
    let version = source.top.get("GameVersion").map(String::as_str);
    let layout = Layout::read(&source.map, scale, is_old(version.unwrap_or_default()));
    let weapon = weapon(&source);
    let damage = weapon.map_or([1.0; 2], |(_, damage)| damage);
    let judge = Judge {
        source: &source,
        spawns: &layout.spawns,
        scale,
        team: team(source.top.get("PlayerTeam").map_or("1", String::as_str)),
        damage,
        push: push(&source, damage[0]),
        solids: &layout.solids,
    };
    let (targets, count) = judge.targets();
    let mut world = World {
        starts: judge.starts(),
        count,
        weapon: weapon.map(|(weapon, _)| weapon),
        accuracy: accuracy(&source.top),
        solids: layout.solids,
        unknown: layout.unknown.into_iter().collect(),
        unknown_points: unknown_points(&source.top),
        unknown_shapes: layout.unknown_shapes.into_iter().collect(),
        ..World::default()
    };
    for target in targets {
        world.add_target(target);
    }
    Ok(world)
}
