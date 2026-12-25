//! Reads a KovaaKs scenario the way the game does, without the reader of the converter
//! (docs/kovaaks-sce-format.md, sections 3 to 5). Only the text encoding is decoded with it,
//! because a mistake there would leave no readable text.

use std::collections::{BTreeMap, BTreeSet};

use super::shapes::mesh;
use super::space::{Body, Turn, Vector, add, length, sub, times};
use super::world::{Person, Place, Projectile, Solid, Target, Weapon, World};
use super::{dashes, keys};
use kovaaks::file::format::decode_text;
use serde_json::Value;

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
    /// Whether it is a leg of a path, along which the middle of a body moves.
    is_leg: bool,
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

/// Length in centimetres of a mesh, and of a volume in which characters appear.
const LENGTHS: [f64; 2] = [100.0, 200.0];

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
    /// Reads either kind of map.
    fn read(text: &str, scale: f64) -> Self {
        let mut layout = Self::default();
        let head: String = text.chars().take(600).collect();
        if head.contains("reflex map version") {
            layout.read_reflex(text, scale);
        } else if let Some(start) = text.find('{') {
            layout.read_json(&text[start..], scale);
        }
        layout
    }

    /// Adds the parts of a brush.
    fn add(&mut self, [name, mesh]: [&str; 2], bodies: impl Iterator<Item = Body>) {
        let [is_seen, stops_bodies, stops_shots] = surface(name).unwrap_or_default();
        let block = self.solids.last().map_or(0, |last| last.block + 1);
        self.solids.extend(bodies.map(|body| Solid {
            body,
            block,
            name: format!("{name} {mesh}"),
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
                "gameObject" => self.add_spawn(object, name, &waypoints),
                _ => self
                    .unknown
                    .push("look of objects such as trees, which may be solid".to_owned()),
            }
        }
    }

    /// Adds a brush of such a map.
    fn add_brush(&mut self, object: &Value, name: &str, scale: f64) {
        let shape = object["mesh"].as_str().unwrap_or_default();
        if surface(name).is_none() {
            self.unknown_shapes.push(format!("brush {name}"));
            return;
        }
        let Some([place, angles, size]) = placement(object) else {
            self.unknown_shapes.push("brush without a place".to_owned());
            return;
        };
        let own = cut_cube(&object["procedural"]);
        let Some(bodies) = own.as_deref().or_else(|| mesh(shape)) else {
            self.unknown_shapes.push(format!("mesh {shape}"));
            return;
        };
        let size = times(size, LENGTHS[0] * scale);
        let turn = Turn::rotator(angles);
        let bodies = bodies.iter();
        let bodies = bodies.map(|body| body.placed(size, &turn, times(place, scale)));
        self.add([name, shape], bodies);
    }

    /// Adds a place where characters appear. A bot that follows the path of a spawn point is on each
    /// leg of it right after it appears, so each leg is a place too.
    fn add_spawn(&mut self, object: &Value, name: &str, waypoints: &BTreeMap<String, Vector>) {
        let length = match name {
            "SpawnPoint" => 0.0,
            "SpawnVolume" => LENGTHS[1],
            _ => return,
        };
        let Some([middle, angles, size]) = placement(object) else {
            return;
        };
        let names = property(object, "PermittedCharacterProfiles").as_str();
        let names = names.filter(|names| !names.is_empty()).map(|names| {
            let names = names.split(',').filter(|name| !name.is_empty());
            names.map(str::to_ascii_lowercase).collect()
        });
        let teams = property(object, "TeamMask").as_u64().unwrap_or_default();
        for (middle, turn, half) in legs(object, middle, waypoints) {
            self.spawns.push(Spawn {
                middle,
                turn,
                half,
                teams,
                characters: names.clone(),
                is_leg: true,
            });
        }
        self.spawns.push(Spawn {
            middle,
            turn: Turn::rotator(angles),
            half: times(size, length / 2.0),
            teams,
            characters: names,
            is_leg: false,
        });
    }

    /// Reads a map of Reflex, whose axes are right, up and forward. Any other line with at most one
    /// tab ends a block, so nobody reads the lines after a comment that replaced `entity`. Nothing
    /// before `global` counts (`FUN_1412bd450`).
    fn read_reflex(&mut self, text: &str, scale: f64) {
        let text = text.split_once("\nglobal").map_or("", |(_, text)| text);
        let mut block: Vec<Vec<&str>> = Vec::new();
        for line in text.lines().chain(["\tentity"]) {
            let words: Vec<_> = line.split_whitespace().collect();
            let is_inner = line.starts_with("\t\t");
            if !is_inner {
                self.add_reflex(&block, scale);
                block.clear();
            }
            let is_block = |word: &&str| word.starts_with("entity") || word.starts_with("brush");
            if !block.is_empty() || words.first().is_some_and(is_block) {
                block.push(words);
            }
        }
    }

    /// Adds a brush or an entity of Reflex from its lines.
    fn add_reflex(&mut self, block: &[Vec<&str>], scale: f64) {
        let is_brush = |words: &Vec<&str>| words[0].starts_with("brush");
        if block.first().is_some_and(is_brush) {
            let faces = block.iter().position(|words| *words == ["faces"]);
            let (corners, faces) = block.split_at(faces.unwrap_or(block.len()));
            let corners = corners.iter().filter_map(|words| forward(words));
            let corners: Vec<_> = corners.map(|corner| times(corner, scale)).collect();
            if corners.len() > 3 {
                self.add(
                    [brush_name(faces), "Reflex"],
                    Body::around(&corners).into_iter(),
                );
            }
        } else if block.iter().any(|words| *words == ["type", "PlayerSpawn"]) {
            self.spawns.push(reflex_spawn(block));
        }
    }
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
/// equal lines counts.
fn reflex_spawn(block: &[Vec<&str>]) -> Spawn {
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
            .unwrap_or_default(),
        turn: Turn::rotator([0.0, 0.0, yaw.unwrap_or_default()]),
        half: [0.0; 3],
        teams: 3 & !u64::from(is_off("teamA")) & !(u64::from(is_off("teamB")) << 1),
        characters: None,
        is_leg: false,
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

/// Returns the legs of the path of a spawn point at a place: the middle of each, the turn whose first
/// axis leads along it, and half its length along that axis.
fn legs(
    object: &Value,
    start: Vector,
    waypoints: &BTreeMap<String, Vector>,
) -> Vec<(Vector, Turn, Vector)> {
    let names = property(object, "Path").as_str().unwrap_or_default();
    let names = names
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty());
    let Some(points) = names
        .map(|name| waypoints.get(name).copied())
        .collect::<Option<Vec<_>>>()
    else {
        return Vec::new();
    };
    let mut corners = vec![start];
    corners.extend(&points);
    if property(object, "LoopingPath").as_bool() == Some(true) {
        corners.extend(points.first());
    }
    let legs = corners.windows(2).map(|pair| {
        let way = sub(pair[1], pair[0]);
        let level = way[0].hypot(way[1]);
        let angles = [
            0.0,
            way[2].atan2(level).to_degrees(),
            way[1].atan2(way[0]).to_degrees(),
        ];
        let middle = add(pair[0], times(way, 0.5));
        (middle, Turn::rotator(angles), [length(way) / 2.0, 0.0, 0.0])
    });
    legs.collect()
}

/// Returns the value of a property.
fn property<'a>(object: &'a Value, name: &str) -> &'a Value {
    let mut properties = object["properties"].as_array().into_iter().flatten();
    properties
        .find(|property| property["name"] == name)
        .map_or(&Value::Null, |property| &property["value"])
}

/// Reads a cube of which corners are cut off. Its longest side is 1.
fn cut_cube(sections: &Value) -> Option<Vec<Body>> {
    let sections = sections.as_array().into_iter().flatten();
    let vertices =
        sections.flat_map(|section| section["vertices"].as_array().into_iter().flatten());
    let mut corners: Vec<Vector> = vertices
        .filter_map(|vertex| triple(&vertex["location"]))
        .collect();
    corners.sort_by(|one, other| one.partial_cmp(other).expect("the corners are numbers"));
    corners.dedup();
    let longest = corners.iter().flatten().copied().fold(0.0, f64::max);
    let corners: Vec<_> = corners
        .iter()
        .map(|corner| times(*corner, 1.0 / longest))
        .collect();
    (longest > 0.0).then(|| Body::around(&corners).into_iter().collect())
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
        }
    }
}

/// Tells whether nothing pulls a character down.
pub(super) fn floats(character: &Settings) -> bool {
    character.contains_key("Gravity") && number(character, "Gravity") == 0.0
        || flag(character, "IsFlyer")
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
}

impl Judge<'_> {
    /// Returns the places of a character of a team. If it has none, all places are possible. What the
    /// game does without a team is not known, so then only the places of the player's team are not.
    fn places(&self, teams: u64, character: &str) -> Vec<&Spawn> {
        let name = character.to_ascii_lowercase();
        let is_for = |spawn: &&Spawn| {
            let names = spawn.characters.as_ref();
            let is_open = names.is_none_or(|names| names.contains(&name));
            let is_free = teams == 0 && spawn.teams != self.team;
            is_open && (is_free || spawn.teams == 0 || spawn.teams & teams != 0)
        };
        let found: Vec<_> = self.spawns.iter().filter(is_for).collect();
        if found.is_empty() {
            self.spawns.iter().collect()
        } else {
            found
        }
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
            .filter(|spawn| !spawn.is_leg)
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

    /// Reads the bots of a slot. A slot with several bots has a rotation.
    fn slot(&self, entry: &str, team: u64) -> Vec<Target> {
        let rotation = entry.strip_suffix(".rot");
        let rotation = rotation.and_then(|name| self.source.find("Bot Rotation Profile", name));
        let names = rotation.map_or_else(|| vec![entry], |it| list(it, "ProfileNames"));
        let names = names.iter().filter(|name| !name.is_empty());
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
        let places = self.places(team, body).into_iter().map(|spawn| Place {
            middle: if spawn.is_leg {
                times(spawn.middle, self.scale)
            } else {
                add(times(spawn.middle, self.scale), build.step)
            },
            turn: spawn.turn,
            half: times(spawn.half, self.scale),
            spread: build.spread,
        });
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
            places: places.collect(),
            push: push.map(|speed| if survives { speed * factor } else { 0.0 }),
            hovers: floats(character)
                && (flag(bot, "StandStillUntilHurt") || !can_steer(character)),
            dashes: dashes::read(self.source, bot, character),
            contact: radius(Some(character)) + radius(self.player()),
            growth: None,
            climber: keys::read(self.source, bot, character),
            half: build.half,
            shoves: dashes::shoves(self.source, bot, character),
            hits: hits(damage),
            head_hits: hits(self.damage[1]),
            hit_points: points(number(top, "ScorePerHit") + per_damage * damage),
            kill_points: points(number(top, "ScorePerKill")),
        })
    }

    /// Reads all bots. If all are helpers, they are targets.
    fn targets(&self) -> (Vec<Target>, f64) {
        let teams = list(&self.source.top, "BotTeams").into_iter();
        let teams = teams.map(team).chain(std::iter::repeat(0));
        let slots = list(&self.source.top, "AddedBots").into_iter().zip(teams);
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
        gravity: number(weapon, "GravityScale"),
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
    let layout = Layout::read(&source.map, scale);
    let weapon = weapon(&source);
    let damage = weapon.map_or([1.0; 2], |(_, damage)| damage);
    let judge = Judge {
        source: &source,
        spawns: &layout.spawns,
        scale,
        team: team(source.top.get("PlayerTeam").map_or("1", String::as_str)),
        damage,
        push: push(&source, damage[0]),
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
