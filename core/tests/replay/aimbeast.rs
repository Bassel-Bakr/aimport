//! Reads an Aimbeast scenario the way the game does, without the reader of the converter
//! (docs/aimbeast-semantics.md). Only the save format is parsed with it. A mistake there would not
//! stay hidden, because the names of the records are in the files and all installed files survive
//! reading and writing.

use std::collections::{BTreeMap, BTreeSet};

use super::growth::Growth;
use super::pads::Pads;
use super::portals::Portals;
use super::shapes::block;
use super::space::{Turn, Vector};
use super::tries;
use super::world::{Dash, Heading, Led, Person, Place, Projectile, Solid, Target, Weapon, World};
use aimbeast::file::format::{Container, SaveObject, Tag, TagValue, Value};
use aimbeast::file::schema::{BOT, CHARACTER, Class, MAP, MOVEMENT, SCENARIO, WEAPON};
use contracts::trainer::{FileName, FindFile};

/// Acceleration in cm/s² of a fall with the gravity 1, which the settings of the game say.
pub(super) const PULL: f64 = 1350.0;

/// Half the height of every player.
pub const HALF: f64 = 85.0;

/// How far the eyes of every player are above the middle of the body.
pub const EYES: f64 = 75.0;

/// Radius and half of the height in centimetres of a human bot with the scale 1.
const HUMAN: [f64; 2] = [45.0, 90.0];

/// Radius in centimetres of a ball, and half of the width and height of a box, with the size 1.
const BALL: f64 = 25.0;

/// Radius of a capsule with the size 1 in centimetres, and half of the height that its middle adds.
const CAPSULE: [f64; 2] = [35.0, 50.0];

/// Radius in centimetres at which a projectile with the scale 1 hits something.
const PROJECTILE: f64 = 50.0;

/// Speed in centimetres per second that a push of 1 adds.
const PUSH: f64 = 100.0;

/// Distance in centimetres before the end of its way at which a blink ends (`AB_M_BOT`, the place
/// behind a hit is also added without one).
const BLINK_END: f64 = 2.0;

/// Life time in seconds below which a bot seems to move from one spawn point to the next.
const LONGEST_HOP: f64 = 0.1;

/// What is not known about a map with teleporters.
const TELEPORTERS: &str = "Teleporters in the map";

/// What is not known about a map with launch pads.
const PADS: &str = "JumpPads in the map";

/// Where something is, how it is turned, and its scale.
pub(super) struct Transform {
    /// Its place.
    pub(super) place: Vector,
    /// How it is turned.
    pub(super) turn: Turn,
    /// Scale along each of its own axes.
    pub(super) scale: Vector,
}

impl Transform {
    /// Reads one from its fields.
    pub(super) fn read(tags: &[Tag]) -> Self {
        let mut found = Self {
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
    }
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

    /// Returns the fields of everything in a list.
    pub(super) fn elements(&self, name: &str) -> &[Vec<Tag>] {
        match self.0.get(name) {
            Some(Value::Structs(array)) => &array.elements,
            _ => &[],
        }
    }

    /// Returns a list of places.
    fn transforms(&self, name: &str) -> Vec<Transform> {
        let elements = self.elements(name).iter();
        elements.map(|tags| Transform::read(tags)).collect()
    }

    /// Tells whether a list has anything.
    fn has_any(&self, name: &str) -> bool {
        !self.elements(name).is_empty()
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

/// Returns the radius and half of the height of the capsule with which a bot moves (docs/porting-profiles.md, section
/// 2.5.2). A random size counts as its mean.
fn mover(bot: &Records) -> [f64; 2] {
    let size = |name: &str, is_random: &str| {
        let [min, max] = ["Min", "Max"].map(|end| bot.number(&format!("{name}{end}"), 1.0));
        if bot.flag(is_random) {
            (min + max) / 2.0
        } else {
            min
        }
    };
    match bot.text("BotType").as_str() {
        "HUMAN" => HUMAN.map(|part| part * size("HumanBodyScale", "HumanRandomDimensions?")),
        "SPHERE" => [BALL * size("SphereRadius", "SphereRandomRadius?"); 2],
        "BOX" => ["BoxWidth", "BoxHeight"].map(|name| BALL * size(name, "BoxRandomDimensions?")),
        _ => {
            let is_random = "CapsuleRandomDimensions?";
            let radius = CAPSULE[0] * size("CapsuleRadius", is_random);
            [
                radius,
                CAPSULE[1] * size("CapsuleHeight", is_random) + radius,
            ]
        }
    }
}

/// Returns where a bot appears at a spawn point, whose height stays here. If the scenario says so, blocks push it aside
/// (docs/porting-followup.md, C-063). Its middle is only a bit above the ground then, unless it appears in the air.
fn place(world: &World, scenario: &Records, bot: &Records, point: Vector) -> Place {
    let rule = scenario.text("SpawnCollisionHandling");
    if !rule.starts_with("TRY TO ADJUST LOCATION") {
        return Place::point(point);
    }
    let is_free = bot.flag("KeepSpawnHeightFromGround?") || bot.flag("SpawnInAir?");
    let ground = world.ground(point).filter(|_| !is_free);
    let height = ground.map(|ground| ground + bot.number("CapsuleHeightMin", 1.0));
    let middle = [point[0], point[1], height.unwrap_or(point[2])];
    let [x, y, _] = world.beside_blocks(middle, mover(bot));
    Place::point([x, y, point[2]])
}

/// Reads a bot. The game rounds the points for each event (T_HUD, offsets 14722 to 14952). If the
/// body gives none, or hits on it do no damage, the player has to hit the head. Without gravity, the bot is always in
/// the air.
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
    let only_head = scenario.flag("OnlyHeadshot?") || damage[0] == 0.0;
    let body = points("ScorePerBodyHit", "BodyHitScoreMultiplier");
    let head = points("ScorePerHeadshot", "HeadshotScoreMultiplier");
    let survives = hits[usize::from(only_head)] > 1.0;
    Target {
        name: name.to_owned(),
        is_helper: false,
        freed: Vec::new(),
        places,
        walks: bot.flag("EnableBotMovement?") && bot.number("MovementSpeed", 0.0) > 0.0,
        push: push.map(|speed| if survives { speed } else { 0.0 }),
        hovers: gravity == 0.0
            && (!bot.flag("EnableBotMovement?") || bot.number("AirControl", 1.0) == 0.0),
        dashes: blink(bot).into_iter().collect(),
        contact: 0.0,
        growth: Growth::read(bot),
        thrown: None,
        climber: None,
        half: 0.0,
        led: None,
        shoves: Vec::new(),
        hits: hits[usize::from(only_head)],
        head_hits: hits[1],
        hit_points: if only_head || body == 0.0 { head } else { body },
        kill_points: points("ScorePerKill", "KillScoreMultiplier"),
    }
}

/// Reads the bots, which appear at the points of their group, or at all points if these come in turn. A shot has a
/// damage to the body and to the head, and a push on the ground and in the air.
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
    let portals = Portals::read(map);
    let mut used = BTreeSet::new();
    let pads = Pads::read(map);
    let mut thrown_by = BTreeSet::new();
    let keeps = keeps_places(
        scenario,
        world.starts.first().is_some_and(|start| !start.moves),
    );
    let player = world.starts.first().map(|start| start.middle);
    let is_taken = |at: &Transform| keeps && Some(at.place) == player;
    if keeps {
        let open = points.iter().filter(|at| !is_taken(at)).count();
        world.count = world.count.min(open as f64);
    }
    for (index, name) in scenario.texts("Bots").iter().enumerate() {
        let Some(bot) = Records::find(name, &BOT, files) else {
            world.unknown.insert("bot without a file".to_owned());
            continue;
        };
        let is_for_it = |point: usize| {
            scenario.flag("SpawnInOrderID?") || point_groups.get(point) == groups.get(index)
        };
        let places = points.iter().enumerate();
        let places = places.filter(|(point, _)| is_for_it(*point));
        if keeps && places.clone().all(|(_, at)| is_taken(at)) {
            continue;
        }
        let places = places.map(|(_, at)| place(world, scenario, &bot, at.place));
        let mut places: Vec<_> = places.collect();
        if hops(scenario, &bot) {
            places.extend(ways(&places));
        }
        let mut target = target(scenario, name, &bot, shot, places);
        let find = |name: &str| Records::find(name, &MOVEMENT, files);
        target.climber = tries::read(&bot, factor, find);
        let radius = BALL * bot.number("SphereRadiusMin", 1.0);
        let is_ball = bot.text("BotType") == "SPHERE";
        let life = bot
            .flag("LifeTime?")
            .then_some(bot.number("LifeTime", f64::INFINITY));
        let life = life.filter(|_| target.hovers).zip(player);
        let thrown =
            life.and_then(|(life, player)| pads.throw(&target.places, mover(&bot), player, life));
        if let Some((thrown, passed)) = thrown {
            thrown_by.extend(passed);
            target.thrown = Some(thrown);
        }
        let ends = (is_ball || keeps).then(|| portals.follow(&target.places, radius));
        if let Some((places, passed)) = ends.flatten() {
            used.extend(passed);
            if keeps {
                target.places = places;
            } else {
                target.led = Some(Led { radius, places });
            }
        }
        world.add_target(target);
    }
    if !used.is_empty() && used.len() == portals.count() {
        world.unknown.remove(TELEPORTERS);
    }
    if !thrown_by.is_empty() && thrown_by.len() == pads.count() {
        world.unknown.remove(PADS);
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

/// Returns how many bots there are at once. With a threshold, new ones only come once few are left, but then all that
/// are missing (docs/porting-followup.md, C-069).
fn count(scenario: &Records) -> f64 {
    match scenario.number("BotNumber", 0.0) {
        0.0 => let_in(scenario),
        count => count,
    }
}

/// Returns the value of a field, whose name has a number and an identifier behind it.
fn field<'a>(tags: &'a [Tag], start: &str) -> Option<&'a TagValue> {
    let mut tags = tags.iter();
    let found = tags.find(|tag| tag.name.to_string().split('_').next() == Some(start));
    found.map(|tag| &tag.value)
}

/// Returns how many bots an event lets in at most, for a run that begins without any (`UPDATE BOT AMOUNT`).
fn let_in(scenario: &Records) -> f64 {
    let is_on = scenario.flag("Enable Events?");
    let events = scenario.elements("Events").iter().filter(|_| is_on);
    let effects = events.flat_map(|event| match field(event, "EventsTriggered") {
        Some(TagValue::Structs(effects)) => effects.elements.as_slice(),
        _ => &[],
    });
    let counts = effects.map(|effect| {
        match (
            field(effect, "EventTriggered"),
            field(effect, "NewBotAmount"),
        ) {
            (Some(TagValue::Str(name)), Some(TagValue::Int(count)))
                if name.to_string() == "UPDATE BOT AMOUNT" =>
            {
                f64::from(*count)
            }
            _ => 0.0,
        }
    });
    counts.fold(0.0, f64::max)
}

/// Tells whether a spawn point is closed as long as the bot lives that has appeared there, and the player always stands at the same place. Then there are never more bots than points, and none in the player (docs/spawning.md,
/// part 5).
fn keeps_places(scenario: &Records, stays: bool) -> bool {
    scenario.text("SpawnOverlapProtectionDurationType") == "BOT LIFETIME"
        && !scenario.flag("DisableSpawnOverlapProtection?")
        && scenario.flag("Cycle Bot Profiles Only with Events?")
        && stays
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
