//! Reads where bots appear in a scenario that is played, and what closes these spawn points (`AI_Spawner_Manager`, `AI_Spawn`).

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::body::read::build;
use crate::common::bodies::mover;
use crate::common::places::blocks;
use crate::file::files::{Files, Profile};
use crate::file::format::{SaveObject, Value};
use crate::file::schema::MAP;
use crate::map::read::meshes;
use crate::play::events::value;
use crate::spawn::blocked::Rule;
use crate::spawn::heights::{Height, area, height};
use crate::spawn::read::{BLOCKED, blocks_a_box, knows_system, points, sides};
use crate::spawn::write::mark;
use contracts::scenario::Scenario;
use contracts::scenario::map::Area;
use contracts::scenario::profiles::Hitbox;
use geometry::solid::Surface;
use geometry::space::Point;
use physics::obstacles::Obstacles;
use simulation::stage::gates::{Closing, Fitting, Gate, Gates, Reach};
use simulation::zones::gait::Build;
use support::settings::Settings;

/// Reads what the scenario itself says about spawn points, without the points.
pub(crate) fn gates(scenario: &SaveObject, settings: &Settings) -> Gates {
    let number = |key: &str| settings.number(key).unwrap_or_default();
    let size = value(scenario, "SpawnOverlapProtectionBoxScale");
    let groups = match value(scenario, "BotsGroups") {
        Some(Value::Ints(groups)) => groups.clone(),
        _ => Vec::new(),
    };
    if !knows_system(settings) {
        return Gates::default();
    }
    Gates {
        groups,
        is_in_turn: settings.flag("SpawnInOrderID?"),
        closing: closing(settings),
        reach: reach(settings, sides(size)),
        time: number("SpawnOverlapProtectionTime"),
        mark: mark(),
        room: AIMBEAST.play.gate_room,
        ..Gates::default()
    }
}

/// Reads how far around a bot spawn points are closed, in a ball or in a box with such sides. Any other shape is a ball too (`Get Spawns In Disable Range` 0 to 96 in `AI_Spawn`, `Disable Spawn` 757 to
/// 853 in `AB_M_BOT`).
fn reach(settings: &Settings, sides: [f64; 3]) -> Reach {
    let number = |key: &str| settings.number(key).unwrap_or_default();
    if blocks_a_box(settings) {
        Reach::Box(sides)
    } else if settings.is_exact() && number("SpawnOverlapProtectionShape") != 0.0 {
        Reach::Unknown(number("SpawnOverlapProtectionRadius"))
    } else {
        Reach::Ball(number("SpawnOverlapProtectionRadius"))
    }
}

/// Reads what closes the spawn points. Any unknown name counts as a time, but then nobody closes them anew before a bot appears (`Spawn AI` 3890 to
/// 4154, `GetNextSpawnPoint` 15 to 378).
fn closing(settings: &Settings) -> Closing {
    let kind = settings.text("SpawnOverlapProtectionDurationType");
    let is_time = kind.eq_ignore_ascii_case("TIME");
    let is_fresh = settings.flag("SpawnOverlapProtectionRefreshBeforeSpawning?");
    if settings.flag("DisableSpawnOverlapProtection?") {
        Closing::Nothing
    } else if kind.eq_ignore_ascii_case("BOT LIFETIME") {
        Closing::Lives
    } else {
        match (is_fresh, is_time) {
            (true, true) => Closing::Fresh,
            (true, false) => Closing::Deaths,
            (false, _) => Closing::Bots,
        }
    }
}

/// Returns the rule of a scenario for bots that would appear inside a block.
pub(crate) fn rule(settings: &Settings) -> Option<Rule> {
    Rule::read(settings.text(BLOCKED))
}

/// How a kind of bot appears.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Entering {
    /// How high its target is.
    height: Height,
    /// The radius and half of the height of its body with its usual size.
    body: [f64; 2],
    /// How large it is in each life.
    build: Build,
    /// How far above the ground the game puts it, or nothing if it goes by the point itself (`AI_Spawner_Manager` 693).
    gap: Option<f64>,
    /// Whether half of its height is added to that (`SpawnInAir?`).
    lifts: bool,
    /// What it does where something else already is, unless it ignores that.
    rule: Option<Rule>,
}

impl Entering {
    /// Reads it from the file of a bot.
    pub(crate) fn read(bot: &Profile, hitbox: &Hitbox, rule: Option<Rule>) -> Self {
        let lifts = !bot.flag("SpawnInAir?");
        let is_low = lifts || bot.flag("KeepSpawnHeightFromGround?");
        Self {
            height: height(bot, hitbox),
            body: rounded(bot, walker(bot, hitbox)),
            build: build(bot, hitbox),
            gap: is_low.then(|| bot.number("CapsuleHeightMin")),
            lifts,
            rule,
        }
    }

    /// Returns how it is put at some places. The game keeps the place on the ground as the library reports it, with its numbers of 32 bits, and they decide
    /// whether a body has room at the seam of two blocks (`AI_Spawn` 12 to 20 and `AI_Spawner_Manager` 690).
    fn fitting(&self, spawns: impl Iterator<Item = Point>, obstacles: &Obstacles) -> Fitting {
        let place = |spawn: Point| {
            let Some(gap) = self.gap else {
                return spawn;
            };
            let ground = obstacles
                .place_below(spawn, AIMBEAST.spawn_heights.deepest)
                .unwrap_or(spawn);
            Point::new(ground.x, ground.y, f64::from(ground.z as f32 + gap as f32))
        };
        Fitting {
            body: self.body,
            build: self.build,
            places: spawns.map(place).collect(),
            lifts: self.lifts,
            asks: self.rule.is_some(),
            moves: self.rule.is_some_and(|rule| rule != Rule::Drop),
            stays: self.rule.is_none_or(|rule| rule == Rule::Adjust),
        }
    }
}

/// Returns the radius and half of the height of the body of a bot with the rounding of the game, which reckons both of a capsule in metres and with 32 bits
/// (`AB_M_BOT` 4045). Those of the others come out the same without that.
fn rounded(bot: &Profile, body: [f64; 2]) -> [f64; 2] {
    let is_other = ["SPHERE", "BOX", "HUMAN"]
        .iter()
        .any(|kind| bot.text("BotType").eq_ignore_ascii_case(kind));
    let is_ball = body[1] <= body[0];
    if is_other || is_ball || bot.flag("CapsuleRandomDimensions?") {
        return body;
    }
    let [radius, height] =
        ["CapsuleRadiusMin", "CapsuleHeightMin"].map(|name| bot.number(name) as f32);
    let numbers = &AIMBEAST.body_write;
    let [wide, long] =
        [numbers.capsule_radius, numbers.capsule_length / 2.0].map(|part| (part / 100.0) as f32);
    let round = wide * radius;
    [round, long * height + round].map(|size| f64::from(size * 100.0))
}

/// Returns the radius and half of the height of the body with which a bot moves.
pub(super) fn walker(bot: &Profile, hitbox: &Hitbox) -> [f64; 2] {
    mover(bot.text("BotType").eq_ignore_ascii_case("HUMAN"), hitbox)
}

/// Adds the spawn points of the map, and where each kind of bot appears at them. The game looks for the ground below them before the launch pads,
/// teleporters and containers are there (`ReceiveBeginPlay` of `AI_Spawn`, `Main_GI` 1715 to 1853).
pub(crate) fn place(
    gates: &mut Gates,
    scenario: &Scenario,
    kinds: &[Option<Entering>],
    files: &mut Files,
) {
    let profile = files.load(&MAP, &[], &scenario.map.value);
    let points = points(&profile);
    let map = scenario.geometry.as_ref().map(|map| &map.value);
    let Some(map) = map else {
        return;
    };
    let obstacles = Obstacles::of(map);
    let spawns = points.iter().map(|(spawn, _)| spawn);
    let areas = |kind: &Option<Entering>| -> Vec<Area> {
        let height = kind.iter().map(|kind| kind.height);
        let areas = height.flat_map(|height| spawns.clone().map(move |spawn| (spawn, height)));
        areas
            .map(|(spawn, height)| area(spawn, height, &obstacles))
            .collect()
    };
    gates.areas = kinds.iter().map(areas).collect();
    let places = spawns.clone().map(|spawn| spawn.position);
    let meshes = meshes(&files.load(&MAP, &[], &scenario.map.value));
    let hollow = Obstacles::of(map).emptied(map, Surface::stops_characters, [&meshes, &[]]);
    let fittings = kinds.iter().map(|kind| match kind {
        Some(kind) => kind.fitting(places.clone(), &hollow),
        None => Fitting::default(),
    });
    gates.fittings = fittings.collect();
    let down = Point::new(0.0, 0.0, -1.0);
    let lows = spawns.clone().map(|spawn| {
        let way = obstacles.way(spawn.position, down);
        let way = way.filter(|way| *way <= AIMBEAST.spawn_heights.deepest);
        way.is_none_or(|way| way <= AIMBEAST.spawn_heights.on_ground)
    });
    gates.lows = lows.collect();
    gates.points = marked(&profile);
}

/// Returns the spawn points of a map. The box in which one closes others leans to a side with it, unlike a bot that appears there (`Get Spawns In Disable Range` 297 to 364 in `AI_Spawn`,
/// `GetNextSpawnPoint` 1407 in `AI_Spawner_Manager`).
fn marked(map: &Profile) -> Vec<Gate> {
    let turns = blocks(map, "AISpawnPoints").map(|(_, block)| block.rotation);
    let all = points(map).into_iter().zip(turns);
    all.map(|((spawn, group), turn)| Gate {
        place: spawn.position,
        turn,
        group,
    })
    .collect()
}
