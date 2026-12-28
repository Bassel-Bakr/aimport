//! Reads an Aimbeast scenario the way the game does, without the reader of the converter
//! (docs/aimbeast-semantics.md). Only the save format is parsed with it. A mistake there would not
//! stay hidden, because the names of the records are in the files and all installed files survive
//! reading and writing.

use std::collections::BTreeMap;

use super::growth::Growth;
use super::shapes::block;
use super::space::{Turn, Vector};
use super::tries;
use super::world::{Dash, Heading, Person, Place, Projectile, Solid, Target, Weapon, World};
use aimbeast::file::format::{Container, SaveObject, TagValue, Value};
use aimbeast::file::schema::{BOT, CHARACTER, Class, MAP, MOVEMENT, SCENARIO, WEAPON};
use contracts::trainer::{FileName, FindFile};

/// Acceleration in cm/s² of a fall with the gravity 1, which the settings of the game say.
pub(super) const PULL: f64 = 1350.0;

/// Half the height of every player.
pub const HALF: f64 = 85.0;

/// How far the eyes of every player are above the middle of the body.
pub const EYES: f64 = 75.0;

/// Radius in centimetres at which a projectile with the scale 1 hits something.
const PROJECTILE: f64 = 50.0;

/// Speed in centimetres per second that a push of 1 adds.
const PUSH: f64 = 100.0;

/// Distance in centimetres before the end of its way at which a blink ends (`AB_M_BOT`, the place
/// behind a hit is also added without one).
const BLINK_END: f64 = 2.0;

/// Life time in seconds below which a bot seems to move from one spawn point to the next.
const LONGEST_HOP: f64 = 0.1;

/// Where something is, how it is turned, and its scale.
struct Transform {
    /// Its place.
    place: Vector,
    /// How it is turned.
    turn: Turn,
    /// Scale along each of its own axes.
    scale: Vector,
}

/// The values of a file by their name.
pub(super) struct Records(BTreeMap<String, Value>);

impl Records {
    /// Reads a file.
    fn read(file: &[u8], class: &Class) -> Result<Self, String> {
        let container = Container::read(file).map_err(|problem| problem.to_string())?;
        let object = SaveObject::decode(&container.payload, class);
        let records = object.map_err(|problem| problem.to_string())?.records;
        let records = records.into_iter();
        Ok(Self(
            records.map(|it| (it.name.to_string(), it.value)).collect(),
        ))
    }

    /// Finds the file with a name and reads it.
    fn find(name: &str, class: &Class, find_file: FindFile) -> Option<Self> {
        let file = find_file(&FileName::new(name, class.extension)?)?;
        Self::read(&file, class).ok()
    }

    /// Returns a number, or another one if the file does not have it.
    pub(super) fn number(&self, name: &str, other: f64) -> f64 {
        match self.0.get(name) {
            Some(Value::Float(number)) => f64::from(*number),
            Some(Value::Int(number)) => f64::from(*number),
            _ => other,
        }
    }

    /// Returns a switch.
    pub(super) fn flag(&self, name: &str) -> bool {
        matches!(self.0.get(name), Some(Value::Bool(true)))
    }

    /// Returns a text.
    pub(super) fn text(&self, name: &str) -> String {
        match self.0.get(name) {
            Some(Value::Str(text)) => text.to_string(),
            _ => String::new(),
        }
    }

    /// Returns a list of texts.
    fn texts(&self, name: &str) -> Vec<String> {
        match self.0.get(name) {
            Some(Value::Strs(texts)) => texts.iter().map(ToString::to_string).collect(),
            _ => Vec::new(),
        }
    }

    /// Returns a list of whole numbers.
    fn numbers(&self, name: &str) -> Vec<i32> {
        match self.0.get(name) {
            Some(Value::Ints(numbers)) => numbers.clone(),
            _ => Vec::new(),
        }
    }

    /// Returns a list of places.
    fn transforms(&self, name: &str) -> Vec<Transform> {
        let Some(Value::Structs(array)) = self.0.get(name) else {
            return Vec::new();
        };
        let elements = array.elements.iter().map(|tags| {
            let mut found = Transform {
                place: [0.0; 3],
                turn: Turn::NONE,
                scale: [1.0; 3],
            };
            for tag in tags {
                let name = tag.name.to_string();
                match (&tag.value, name.split('_').next()) {
                    (TagValue::Quat(parts), _) => {
                        found.turn = Turn::quaternion(parts.map(f64::from));
                    }
                    (TagValue::Vector(parts), Some("Translation")) => {
                        found.place = parts.map(f64::from);
                    }
                    (TagValue::Vector(parts), Some("Scale3D")) => {
                        found.scale = parts.map(f64::from);
                    }
                    _ => {}
                }
            }
            found
        });
        elements.collect()
    }

    /// Tells whether a list has anything.
    fn has_any(&self, name: &str) -> bool {
        matches!(self.0.get(name), Some(Value::Structs(array)) if !array.elements.is_empty())
    }
}

/// Adds the blocks of a map. Everybody sees the objects. Nobody sees the others, and shots pass
/// them (docs/porting-followup.md, C-010).
fn add_blocks(world: &mut World, map: &Records) {
    for (list, is_seen) in [("Objects", true), ("InvisibleWalls", false)] {
        let places = map.transforms(&format!("{list}Transform"));
        for (path, at) in map.texts(list).iter().zip(places) {
            let name = path.rsplit('.').next().unwrap_or_default();
            let name = name.strip_suffix("_C").unwrap_or(name);
            let Some(bodies) = block(name) else {
                world.unknown_shapes.insert(format!("block {name}"));
                continue;
            };
            let block = world.solids.last().map_or(0, |last| last.block + 1);
            let bodies = bodies.iter();
            let bodies = bodies.map(|body| body.placed(at.scale, &at.turn, at.place));
            world.solids.extend(bodies.map(|body| Solid {
                body,
                block,
                name: format!("{list} {name}"),
                is_seen,
                stops_bodies: true,
                stops_shots: is_seen,
            }));
        }
    }
    for list in ["JumpPads", "Teleporters", "Containers"] {
        if map.has_any(list) {
            world.unknown.insert(format!("{list} in the map"));
        }
    }
}

/// Reads what a weapon shoots, or none for rays. An explosion does the whole damage to every bot
/// that it reaches, and none to the player who shot (the own function of AB_Projectile for what it
/// touches, steps 74 to 99).
fn projectile(weapon: &Records) -> Option<Projectile> {
    let is_one = weapon.text("WeaponType").eq_ignore_ascii_case("PROJECTILE");
    is_one.then(|| Projectile {
        radius: PROJECTILE * weapon.number("ProjectileBulletRenderScale", 1.0),
        speed: weapon.number("ProjectileVelocity", 0.0),
        gravity: weapon.number("ProjectileGravityScale", 0.0) * PULL,
        blast: weapon.number("ProjectileSplashRange", 0.0),
        blast_damage: [1.0; 2],
        only_at_walls: false,
        hurts_player: false,
    })
}

/// Returns the bullets of one shot: some for each point of the recoil pattern if every one has a place
/// of its own (docs/porting-followup.md, C-058).
fn bullets(weapon: &Records) -> f64 {
    let bullets = weapon.number("BulletsPerShot", 1.0).max(1.0);
    match weapon.0.get("RecoilPattern") {
        Some(Value::Structs(points)) if has_places(weapon) => {
            bullets * points.elements.len() as f64
        }
        _ => bullets,
    }
}

/// Tells whether every bullet of one shot has a place of its own.
fn has_places(weapon: &Records) -> bool {
    weapon.flag("EnableRecoil?") && weapon.text("RecoilType") == "PREDICTIVE (Multishot)"
}

/// Returns the rounds that a shot takes from the magazine. Automatic weapons only shoot one bullet,
/// unless each has a place of its own.
fn rounds(weapon: &Records) -> f64 {
    let is_automatic = weapon
        .text("WeaponCategory")
        .eq_ignore_ascii_case("FULL AUTO");
    if is_automatic && !has_places(weapon) {
        1.0
    } else {
        bullets(weapon)
    }
}

/// Returns the speed that a hit of a projectile adds to a bot on the ground and in the air.
fn push(weapon: &Records) -> [f64; 2] {
    projectile(weapon).map_or([0.0; 2], |_| {
        let bullets = bullets(weapon);
        ["GroundKnockback", "AirKnockback"].map(|key| PUSH * bullets * weapon.number(key, 0.0))
    })
}

/// Reads the weapon of the player, and its damage to the body and to the head.
fn weapon(weapon: &Records) -> (Weapon, [f64; 2]) {
    let shots = if weapon.flag("InfiniteAmmo?") {
        f64::INFINITY
    } else {
        weapon.number("AmmoCount", 0.0) / rounds(weapon)
    };
    let back = |event: &str| {
        if weapon.flag(&format!("RefillAmmoOn{event}?")) {
            shots
        } else {
            weapon.number(&format!("RefillAmmoOn{event}Amount"), 0.0) / rounds(weapon)
        }
    };
    let found = Weapon {
        shots,
        back_after_hit: back("Hit"),
        back_after_kill: back("Kill"),
        projectile: projectile(weapon),
    };
    let bullets = bullets(weapon);
    let damage = ["BodyDamage", "HeadDamage"].map(|key| weapon.number(key, 0.0) * bullets);
    (found, damage)
}

/// Reads where the blinks or the leaps of a bot lead. Those along its movement need some
/// (`AB_M_BOT`).
pub(super) fn heading(bot: &Records, kind: &str) -> Option<Heading> {
    if bot.flag(&format!("{kind}TowardsMovDir?")) {
        return bot.flag("EnableBotMovement?").then_some(Heading::Moving);
    }
    let ways = [
        ("Forward", Heading::Ahead),
        ("Back", Heading::Back),
        ("Left", Heading::Left),
        ("Right", Heading::Right),
        ("LeftForward", Heading::Other),
        ("LeftBack", Heading::Other),
        ("RightForward", Heading::Other),
        ("RightBack", Heading::Other),
    ];
    let weight = |way: &str| bot.number(&format!("{kind}{way}Weight"), 0.0);
    let used = ways.into_iter().filter(|(way, _)| weight(way) > 0.0);
    let headings = used.map(|(_, heading)| heading);
    headings.reduce(|_, _| Heading::Other)
}

/// Reads the blinks of a bot that come again and again.
fn blink(bot: &Records) -> Option<Dash> {
    let is_one = bot.flag("EnableBlink?") && !bot.flag("BlinkOnHit?");
    let heading = heading(bot, "Blink").filter(|_| is_one)?;
    let mean = |[min, max]: [&str; 2]| (bot.number(min, 0.0) + bot.number(max, 0.0)) / 2.0;
    let wait = if bot.flag("BlinkRandomizeInterval") {
        mean(["BlinkInterval", "BlinkIntervalMax"])
    } else {
        bot.number("BlinkInterval", 0.0)
    };
    Some(Dash {
        heading,
        way: mean(["BlinkDistanceMin", "BlinkDistanceMax"]) - BLINK_END,
        time: bot.number("BlinkDuration", 0.0),
        pause: wait / bot.number("BlinkChance", 0.0),
    })
}

/// Reads a bot. The game rounds the points for each event (T_HUD, offsets 14722 to 14952). If the
/// body gives none, the player has to hit the head. Without gravity, the bot is always in the air.
fn target(
    scenario: &Records,
    name: &str,
    bot: &Records,
    [damage, push]: [[f64; 2]; 2],
    places: Vec<Place>,
) -> Target {
    let points =
        |event: &str, factor: &str| (scenario.number(event, 0.0) * bot.number(factor, 1.0)).round();
    let hits = damage.map(|damage| {
        let hits = (bot.number("Health", 1.0) / damage - 1e-3).ceil();
        if bot.flag("Invincible?") {
            f64::INFINITY
        } else {
            hits.max(1.0)
        }
    });
    let gravity = bot.number("GravityScale", 1.0) * scenario.number("GravityMultiplier", 1.0);
    let push = if gravity == 0.0 { [push[1]; 2] } else { push };
    let only_head = scenario.flag("OnlyHeadshot?");
    let body = points("ScorePerBodyHit", "BodyHitScoreMultiplier");
    let head = points("ScorePerHeadshot", "HeadshotScoreMultiplier");
    let survives = hits[usize::from(only_head)] > 1.0;
    Target {
        name: name.to_owned(),
        is_helper: false,
        places,
        push: push.map(|speed| if survives { speed } else { 0.0 }),
        hovers: gravity == 0.0
            && (!bot.flag("EnableBotMovement?") || bot.number("AirControl", 1.0) == 0.0),
        dashes: blink(bot).into_iter().collect(),
        contact: 0.0,
        growth: Growth::read(bot),
        climber: None,
        half: 0.0,
        shoves: Vec::new(),
        hits: hits[usize::from(only_head)],
        head_hits: hits[1],
        hit_points: if only_head || body == 0.0 { head } else { body },
        kill_points: points("ScorePerKill", "KillScoreMultiplier"),
    }
}

/// Reads the bots, which appear at the points of their group. A shot has a damage to the body and
/// to the head, and a push on the ground and in the air.
fn add_targets(
    world: &mut World,
    scenario: &Records,
    map: &Records,
    shot: [[f64; 2]; 2],
    files: FindFile,
) {
    let groups = scenario.numbers("BotsGroups");
    let points = map.transforms("AISpawnPointsTransform");
    let point_groups = map.numbers("AISpawnPointsGroups");
    let factor = scenario.number("GravityMultiplier", 1.0);
    for (index, name) in scenario.texts("Bots").iter().enumerate() {
        let Some(bot) = Records::find(name, &BOT, files) else {
            world.unknown.insert("bot without a file".to_owned());
            continue;
        };
        let is_for_it = |point: usize| point_groups.get(point) == groups.get(index);
        let places = points.iter().enumerate();
        let places = places.filter(|(point, _)| is_for_it(*point));
        let mut places: Vec<_> = places.map(|(_, at)| Place::point(at.place)).collect();
        if hops(scenario, &bot) {
            places.extend(ways(&places));
        }
        let mut target = target(scenario, name, &bot, shot, places);
        let find = |name: &str| Records::find(name, &MOVEMENT, files);
        target.climber = tries::read(&bot, factor, find);
        world.add_target(target);
    }
}

/// Tells whether a bot is the only one and dies so soon that it seems to move from one spawn point to the
/// next (docs/porting-followup.md, C-051).
fn hops(scenario: &Records, bot: &Records) -> bool {
    let is_short = bot.flag("LifeTime?") && bot.number("LifeTime", LONGEST_HOP) < LONGEST_HOP;
    scenario.flag("SpawnInOrderID?") && count(scenario) == 1.0 && is_short
}

/// Returns the ways from each place to the next one, and from the last one to the first.
fn ways(places: &[Place]) -> Vec<Place> {
    let next = places.iter().cycle().skip(1);
    let pairs = places.iter().zip(next);
    let ways = pairs.map(|(from, to)| Place::between([from.middle, to.middle]));
    ways.collect()
}

/// Returns how many bots there are at once. With a threshold, a new one only comes while few are left,
/// unless all of them come back at once (docs/porting-followup.md, C-069).
fn count(scenario: &Records) -> f64 {
    let all = scenario.number("BotNumber", 0.0);
    let system = scenario.text("SpawningSystem");
    if scenario.flag("Enable Spawn Bots Threshold?") && !system.eq_ignore_ascii_case("INSTANT") {
        all.min(scenario.number("Spawn Bots Threshold", 0.0).floor() + 1.0)
    } else {
        all
    }
}

/// Reads the power of the accuracy. The score has the square root of each multiplier.
fn accuracy(scenario: &Records) -> f64 {
    let keys = ["PrimaryScoreMultiplier", "SecondaryScoreMultiplier"];
    let names = keys.map(|key| scenario.text(key));
    let used = names
        .iter()
        .filter(|name| name.eq_ignore_ascii_case("ACCURACY"));
    used.count() as f64 / 2.0
}

/// Reads a scenario with the files that it needs.
pub fn read(file: &[u8], files: FindFile) -> Result<World, String> {
    let scenario = Records::read(file, &SCENARIO)?;
    let mut world = World {
        count: count(&scenario),
        accuracy: accuracy(&scenario),
        ..World::default()
    };
    let system = scenario.text("ScoringSystem");
    if !["", "NORMAL"].contains(&system.as_str()) {
        world.unknown_points.insert(system);
    }
    let character = Records::find(&scenario.text("CharacterProfile"), &CHARACTER, files);
    let Some(character) = character else {
        world.unknown.insert("player without a file".to_owned());
        return Ok(world);
    };
    let mut shot = [[1.0; 2], [0.0; 2]];
    if let Some(records) = Records::find(&character.text("Weapon"), &WEAPON, files) {
        let (found, strength) = weapon(&records);
        world.weapon = Some(found);
        shot = [strength, push(&records)];
    }
    let Some(map) = Records::find(&scenario.text("Map"), &MAP, files) else {
        world.unknown.insert("map without a file".to_owned());
        return Ok(world);
    };
    add_blocks(&mut world, &map);
    let gravity = character.number("GravityScale", 1.0) * scenario.number("GravityMultiplier", 1.0);
    let can_walk = !scenario.flag("DisablePlayerMovement?");
    let points = map.transforms("PSpawnPointsTransform").into_iter();
    let starts = points.map(|at| Person {
        middle: at.place,
        yaw: at.turn.yaw(),
        half: HALF,
        eyes: EYES,
        floats: gravity == 0.0,
        moves: can_walk && character.number("MovSpeed", 0.0) > 0.0,
    });
    world.starts = starts.collect();
    add_targets(&mut world, &scenario, &map, shot, files);
    Ok(world)
}
