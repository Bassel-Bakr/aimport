//! Lets bots follow the paths of their spawn points, if their movement patterns say so
//! (docs/porting-followup.md, C-051).
//!
//! A bot that follows a path heads for each waypoint in turn with its own speed and acceleration, and
//! then for the next one. At a waypoint it turns around under its acceleration, so it takes twice the
//! time to reach its speed more than the way at that speed. A path that goes to and fro between two
//! waypoints is the same as a movement to and fro that takes that long in each direction. Seen from
//! where the player appears, each part of it, sideways, ahead or up, has that part of the speed and
//! of the acceleration. The bot starts at the lower waypoint, so that it first moves up. A path that
//! goes round along more waypoints stays a path of the spawn group, along the places where the bot
//! goes as it steers, and the bot does nothing else.

use crate::KOVAAKS;
use crate::common::waypoints::{Path, Waypoints};
use crate::file::json::property;
use crate::file::kinds::DODGE;
use crate::file::profiles::Profiles;
use crate::file::value::Value;
use crate::path::aiming::Aim;
use crate::path::steering::{Facing, Steering, round_length};
use contracts::scenario::map::{Map, Path as Route, SpawnGroup};
use contracts::scenario::profiles::{
    Bot, Directions, First, Flight, Half, Movement, Pattern, Range, Start, Swing,
};
use contracts::scenario::{Scenario, Sourced};
use geometry::maths::Maths;
use geometry::space::Point;
use physics::drag::top_speed;

/// Caveat for a bot that also holds its keys for up or down on its way.
const KEYS: &str =
    "it also uses its keys for up and down on its path, which would lead it away from that";

/// Caveat for a path that becomes a movement to and fro.
pub(super) const SWING: &str =
    "its path becomes a movement to and fro, as seen from where the player appears";

/// Caveat for a path that is lost.
const LOST: &str = "it does not follow its path, which does not come back to its first waypoint";

/// Reason for the paths of a bot that has one of them at each of several spawn points.
pub(crate) const SEVERAL: &str = "a bot only follows a path here if it has a single spawn point, so it does not move along any of these";

/// Caveat for a bot that only follows its path with some of its movement patterns.
const SOME: &str = "it does not follow its path, because only some of its movement patterns do";

/// Caveat for a bot that falls and would move up and down along its path.
const FALLS: &str = "it does not move up and down along its path, because it falls";

/// Caveat for a bot that starts on its path, because the way from its spawn point would come again
/// at each round.
const LATE_START: &str = "it starts at the first waypoint of its path, not at its spawn point";

/// Caveat for a bot that follows its path only until it fights.
pub(super) const UNTIL_COMBAT: &str = "it follows its path even while it fights the player";

/// Caveat for a bot that only follows its path as long as it does not see the player.
const FIGHTS: &str = "it would follow its path while it does not see the player";

/// Caveat for a bot that slows down in sharp turns of its path.
const SLOWS: &str = "it slows down in sharp turns of its path, but here it keeps its speed";

/// Caveat for a bot that would not come round its path.
const NOT_ROUND: &str = "it would not come round its path, but here it follows its waypoints";

/// Caveat for a bot that does not fly along waypoints at different heights.
const STAYS_LEVEL: &str = "it stays at one height along its path, because it does not fly";

/// Where a bot and the player appear, and how long a run lasts.
#[derive(Debug, Clone, Copy)]
struct Scene {
    /// Where the player appears.
    player: Point,
    /// Where the bot appears.
    spawn: Point,
    /// Time of a run in seconds of the game, if a run ends.
    run: Option<f64>,
}

/// What becomes of the path that a bot follows.
enum Outcome {
    /// Nothing, because the bot does not follow it, or cannot.
    Ignored,
    /// A movement to and fro, which starts at a point.
    Swing(Point),
    /// A path of the spawn group.
    Route(Sourced<Route>),
}

/// What a bot does with the path of its spawn point.
pub(super) enum Following {
    /// Nothing.
    Ignores,
    /// Nothing, because it sees the player and then only strafes.
    Fights,
    /// It follows it with all its patterns.
    Follows(Follows),
    /// It follows it with only some of its patterns.
    Partly,
}

/// How a bot follows a path with all its patterns.
#[derive(Debug, Clone, Copy)]
pub(super) struct Follows {
    /// Whether some patterns only follow until the bot fights.
    pub until_combat: bool,
    /// Whether its first pattern faces the player instead of the waypoint.
    at_player: bool,
    /// Turn rate toward the waypoint of its first pattern, in degrees a second.
    turn_rate: f64,
    /// Whether it flies without obeying its pitch, so that it rises with its jump key.
    climbs: bool,
}

/// Reads the path of a spawn point, if it has one whose waypoints are all there.
pub(crate) fn read(object: &Value, waypoints: &Waypoints) -> Option<Path> {
    let names = property(object, "Path").as_str().unwrap_or_default();
    let looping = property(object, "LoopingPath").as_bool();
    Path::along(names, looping.unwrap_or_default(), |name| {
        waypoints.place(name).map(|place| place.position)
    })
}

/// Returns how many paths are lost because the bots that follow them have several spawn points.
pub(crate) fn lost(profiles: &Profiles, paths: &[Vec<Option<Path>>], scenario: &Scenario) -> usize {
    let groups = scenario
        .geometry
        .iter()
        .flat_map(|map| &map.value.spawn_groups);
    let follows = |bot: &Bot| {
        let found = following(profiles, bot);
        matches!(found, Following::Follows(_) | Following::Partly)
    };
    let are_lost = |group: &SpawnGroup| {
        let kinds = &scenario.bots.value.kinds;
        let mut own = kinds.iter().filter(|kind| group.bots.contains(&kind.name));
        own.any(|kind| kind.profile.as_ref().is_some_and(|bot| follows(&bot.value)))
    };
    let several = groups
        .zip(paths)
        .filter(|(group, own)| own.len() > 1 && are_lost(group));
    several.map(|(_, own)| own.iter().flatten().count()).sum()
}

/// Lets the bots of each spawn group follow its path, if they do and it is the only one of their spawn points, and moves this point to where
/// they start.
pub(crate) fn follow(profiles: &Profiles, paths: &[Vec<Option<Path>>], scenario: &mut Scenario) {
    let run = (!scenario.infinite_time.value)
        .then_some(scenario.time_limit.value * scenario.time_scale.value);
    let Some(map) = scenario.geometry.as_mut().map(|map| &mut map.value) else {
        return;
    };
    let Some(player) = map.player_spawns.first().map(|spawn| spawn.position) else {
        return;
    };
    for (index, path) in paths.iter().enumerate() {
        let ([Some(path)], Some(area)) = (&path[..], map.spawn_groups[index].areas.first()) else {
            continue;
        };
        let scene = Scene {
            player,
            spawn: area.position,
            run,
        };
        for kind in &mut scenario.bots.value.kinds {
            let in_group = map.spawn_groups[index].bots.contains(&kind.name);
            let Some(bot) = kind.profile.as_mut().filter(|_| in_group) else {
                continue;
            };
            match follow_bot(profiles, path, scene, bot) {
                Outcome::Swing(start) => move_start(map, index, start),
                Outcome::Route(route) => map.spawn_groups[index].path = Some(route),
                Outcome::Ignored => {}
            }
        }
    }
}

/// Lets a bot follow a path in a scene, and says what became of the path.
fn follow_bot(profiles: &Profiles, path: &Path, scene: Scene, bot: &mut Sourced<Bot>) -> Outcome {
    let follows = match following(profiles, &bot.value) {
        Following::Ignores => return Outcome::Ignored,
        Following::Fights => {
            add_caveats(bot, &[Some(FIGHTS)]);
            return Outcome::Ignored;
        }
        Following::Partly => {
            add_caveats(bot, &[Some(SOME)]);
            return Outcome::Ignored;
        }
        Following::Follows(follows) => follows,
    };
    let until_combat = follows.until_combat;
    if let Some(mut found) = swing(path, scene.player, &bot.value) {
        found.play(steering(&bot.value, follows, scene.player), path, scene);
        apply(&mut bot.value, &found);
        let caveats = [
            (true, SWING),
            (found.falls, FALLS),
            (until_combat, UNTIL_COMBAT),
        ];
        add_caveats(bot, &caveats.map(|(is_on, caveat)| is_on.then_some(caveat)));
        return Outcome::Swing(found.start);
    }
    if !path.looping || path.points.len() < 3 {
        add_caveats(bot, &[Some(LOST)]);
        return Outcome::Ignored;
    }
    Outcome::Route(route(path, scene, bot, follows))
}

/// Takes the movement patterns of a bot away, and returns the path that it follows instead: the
/// places of the middle of its body in a round as it steers along its waypoints, or its waypoints if
/// it would not come round.
fn route(path: &Path, scene: Scene, bot: &mut Sourced<Bot>, follows: Follows) -> Sourced<Route> {
    let patterns = std::mem::take(&mut bot.value.patterns);
    let steering = steering(&bot.value, follows, scene.player);
    let (points, caveats) = match steering.play(&path.points, scene.spawn, scene.run) {
        Some(round) => (
            round.points,
            [
                round.slowest < KOVAAKS.path_steering.full * steering.speed,
                false,
            ],
        ),
        None => (waypoints(path, scene, steering.speed), [false, true]),
    };
    let heights = path.points.iter().map(|point| point.z);
    let rises = heights.clone().fold(f64::MIN, f64::max) - heights.fold(f64::MAX, f64::min);
    let late = (points[0] - scene.spawn).length() >= KOVAAKS.path_read.shortest;
    let route = Route {
        points,
        speed: steering.speed,
        trip: None,
    };
    let sourced = patterns
        .iter()
        .fold(Sourced::unsourced(route), |route, pattern| {
            route.with(pattern)
        });
    let caveats = [
        (follows.until_combat, UNTIL_COMBAT),
        (late, LATE_START),
        (caveats[0], SLOWS),
        (caveats[1], NOT_ROUND),
        (
            !steering.flies && rises >= KOVAAKS.path_read.shortest,
            STAYS_LEVEL,
        ),
    ];
    let caveats = caveats.into_iter().filter(|(is_on, _)| *is_on);
    caveats.fold(sourced, |route, (_, caveat)| route.caveat(caveat))
}

/// Returns how a bot steers along a path, as it follows it, where the player stands.
pub(super) fn steering(bot: &Bot, follows: Follows, player: Point) -> Steering {
    let movement = &bot.character.movement;
    let aim = Aim::of(&bot.character.hitbox);
    Steering {
        speed: top_speed(movement),
        acceleration: movement.drive(),
        friction: movement.friction,
        below: aim.below,
        reach: aim.reach,
        flies: movement.flight.is_some(),
        climbs: follows.climbs,
        faces: if follows.at_player {
            Facing::Player(player)
        } else {
            Facing::Waypoint(follows.turn_rate)
        },
    }
}

/// Returns the waypoints of a path, with the spawn point first if a round through it at a speed
/// takes at least as long as a run.
fn waypoints(path: &Path, scene: Scene, speed: f64) -> Vec<Point> {
    let mut through = path.points.clone();
    through.insert(0, scene.spawn);
    let leads = scene
        .run
        .is_some_and(|run| round_length(&through) / speed >= run);
    if leads { through } else { path.points.clone() }
}

/// Adds caveats to every pattern of a bot.
fn add_caveats(bot: &mut Sourced<Bot>, caveats: &[Option<&'static str>]) {
    for pattern in &mut bot.value.patterns {
        pattern.caveats.extend(caveats.iter().flatten());
    }
}

/// Tells what a bot does with a path, by the waypoint logic of its movement patterns. One that looks for the player finds it
/// where it appears, and fights from then on.
pub(super) fn following(profiles: &Profiles, bot: &Bot) -> Following {
    let profile = |pattern: &Sourced<Pattern>| profiles.find(&DODGE, &pattern.value.name, &[]);
    let logic = |pattern| {
        profile(pattern)
            .value
            .text("WaypointLogic")
            .to_ascii_lowercase()
    };
    let logics = Vec::from_iter(bot.patterns.iter().map(logic));
    let fights = |logic: &String| logic == "followuntilcombat" && !bot.finds_late;
    let follows = |logic: &&String| logic.starts_with("follow") && !fights(logic);
    match logics.iter().filter(follows).count() {
        0 if logics.iter().any(fights) => Following::Fights,
        0 => Following::Ignores,
        count if count < logics.len() => Following::Partly,
        _ => Following::Follows(Follows {
            until_combat: logics.iter().any(|logic| logic == "followuntilcombat"),
            at_player: logics[0] == "followaimattarget",
            turn_rate: profile(&bot.patterns[0])
                .value
                .number("WaypointTurnRate")
                .unwrap_or(KOVAAKS.path_read.turn_rate),
            climbs: bot.character.movement.flight.is_some()
                && !profiles
                    .character(&bot.character.name)
                    .flag("FlightObeysPitch"),
        }),
    }
}

/// A movement to and fro that stands for a path.
pub(super) struct Found {
    /// Where the bot starts.
    pub start: Point,
    /// Part of the way sideways, ahead and up, where sideways is to the right of the player and ahead
    /// away from it. They lead from the start to the other end.
    pub parts: [f64; 3],
    /// Length of the way.
    pub length: f64,
    /// Time in each direction.
    pub time: f64,
    /// Whether the bot falls, so that it cannot move up and down.
    pub falls: bool,
}

impl Found {
    /// Takes the time and the lower end of the movement from a round that the bot goes as it steers, if it comes
    /// round.
    fn play(&mut self, steering: Steering, path: &Path, scene: Scene) {
        let Some(round) = steering.play(&path.points, scene.spawn, None) else {
            return;
        };
        self.time = round.points.len() as f64 / KOVAAKS.path_read.frames / 2.0;
        let ends = path.points.iter().find(|point| **point != self.start);
        let way = ends.map_or(Point::default(), |end| (*end - self.start).unit());
        let along = round
            .points
            .iter()
            .map(|point| (*point - self.start).dot(way));
        self.start = self.start + way * along.fold(f64::INFINITY, f64::min);
    }
}

/// Finds the movement to and fro of a bot along a path that goes to and fro between two waypoints.
fn swing(path: &Path, player: Point, bot: &Bot) -> Option<Found> {
    let [one, other] = path.points[..] else {
        return None;
    };
    let movement = &bot.character.movement;
    let (speed, acceleration) = (top_speed(movement), movement.drive());
    let length = (other - one).length();
    if !path.looping || speed <= 0.0 || length < KOVAAKS.path_read.shortest {
        return None;
    }
    let (start, end) = if other.z < one.z {
        (other, one)
    } else {
        (one, other)
    };
    let way = end - start;
    let middle = (one + other) * 0.5;
    let ahead = level_direction(middle - player);
    let side = Point::new(-ahead.y, ahead.x, 0.0);
    let turn = if acceleration > 0.0 {
        2.0 * speed / acceleration
    } else {
        0.0
    };
    Some(Found {
        start,
        parts: [way.dot(side), way.dot(ahead), way.z],
        length,
        time: length / speed + turn,
        falls: movement.gravity > 0.0 && way.z.abs() >= KOVAAKS.path_read.shortest,
    })
}

/// Returns the level direction of a way, or ahead along x if it has none.
fn level_direction(way: Point) -> Point {
    let level = Point::new(way.x, way.y, 0.0);
    let length = level.length();
    if length > 0.0 {
        level * (1.0 / length)
    } else {
        Point::new(1.0, 0.0, 0.0)
    }
}

/// Lets a bot move to and fro instead of its patterns. Its waypoints lead it, so nothing stays of what its keys did.
pub(super) fn apply(bot: &mut Bot, found: &Found) {
    let [side, ahead, up] = found.parts;
    let up = if found.falls { 0.0 } else { up };
    let time = Range::new(found.time, found.time);
    let swing = |part: f64| {
        (part.abs() >= KOVAAKS.path_read.shortest).then_some(Swing {
            there: time,
            back: time,
            ..Swing::default()
        })
    };
    let start = |part: f64, there: bool| {
        (part.abs() >= KOVAAKS.path_read.shortest).then_some(Start {
            half: if there { Half::There } else { Half::Back },
            returns: true,
        })
    };
    let first = First {
        sideways: start(side, side > 0.0),
        forward: start(ahead, ahead < 0.0),
        upward: None,
    };
    for pattern in &mut bot.patterns {
        let own = std::mem::take(&mut pattern.value);
        let has_keys = own.lifts.iter().any(Option::is_some);
        pattern.caveats.extend(has_keys.then_some(KEYS));
        pattern.value = Pattern {
            sideways: swing(side),
            forward: swing(ahead),
            upward: swing(up),
            first,
            turns: true,
            name: own.name,
            weight: own.weight,
            time: own.time,
            jumps: own.jumps,
            crouching: own.crouching,
            reaction: own.reaction,
            ..Pattern::default()
        };
    }
    change_movement(&mut bot.character.movement, found, up);
}

/// Gives a movement the parts of the speed and the acceleration of a bot that moves to and fro.
fn change_movement(movement: &mut Movement, found: &Found, up: f64) {
    let [side, ahead, _] = found.parts.map(f64::abs);
    let share = |part: f64| part / found.length;
    let level = side.hypotenuse(ahead);
    let flight = movement.divide().and(movement.flight).unwrap_or_default();
    let (speed, acceleration) = (top_speed(movement), movement.acceleration);
    movement.drag = None;
    movement.speed = speed * share(level);
    movement.acceleration = acceleration * share(level);
    let part = if side >= KOVAAKS.path_read.shortest {
        ahead / side
    } else {
        1.0
    };
    movement.directions = Directions {
        ahead_part: part,
        back_part: part,
        ..Directions::default()
    };
    if up.abs() >= KOVAAKS.path_read.shortest {
        let [speed, acceleration] = [speed, acceleration].map(|it| it * share(up.abs()));
        movement.flight = Some(Flight {
            up_speed: speed,
            down_speed: speed,
            up_acceleration: acceleration,
            down_acceleration: acceleration,
            ..flight
        });
    }
}

/// Moves the only place of a spawn group to where its bots start.
fn move_start(map: &mut Map, index: usize, start: Point) {
    let areas = &mut map.spawn_groups[index].areas;
    if let [area] = &mut areas[..] {
        area.position = start;
    }
}
