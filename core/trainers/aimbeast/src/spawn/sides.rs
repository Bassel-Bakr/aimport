//! Lets the bots of several places each go through a list of their own, although the game has a single list (docs/porting-followup.md, C-080).
//!
//! Only a teleporter counts by itself which way out comes next. So each place has one, in which its bots appear, high above the map. It leads to the places of its list in turn, and
//! in each of these, another teleporter draws one of the points.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::bodies::{half_body, is_still, player_eyes};
use crate::common::portals::{PORTAL, Portal, way_out};
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number, text};
use crate::spawn::crowds::spread;
use contracts::report::{Chapter, Note, Report};
use contracts::scenario::map::{Area, Map, Spawn, SpawnGroup};
use contracts::scenario::profiles::{Bot, Range, Shape};
use contracts::scenario::{BotKind, Order, Scenario};
use geometry::space::{Point, Rotation};
use physics::obstacles::{Capsule, Obstacles};
use std::collections::BTreeMap;

/// Reason for the lists of several places that are one here.
const ONE_ORDER: &str =
    "the bots of all places follow each other in one order, which differs if some live longer";

/// Reason for lists that nothing begins anew.
const GOES_ON: &str = "a new run goes on in the lists of the bots where the last one has ended, unless you go to the main menu and start the scenario from there";

/// Reason for bots of another size.
const CLOSER: &str = "larger targets are not larger but closer to the player, so they look the same from where the player stands";

/// Reason for bots with different delays.
const ONE_DELAY: &str =
    "all bots come back after the same time, which is the mean of the delays in the lists";

/// Reason for bots that wait longer.
const OPENS: &str =
    "bots come back a bit later, because each place opens again only after a tenth of a second";

/// Reason for the first bots of a run.
const FIRST: &str = "the first bots of a run appear one after the other and a bit later, because their places may not be open before that";

/// Reason for bots that may appear closer to one at another place.
const NEAR: &str =
    "the radius that stays free around a bot does not count between its place and the others";

/// A scenario whose bots appear in teleporters.
#[derive(Debug)]
pub(crate) struct Sides {
    /// The scenario, in which the bots of all places are of one kind.
    pub scenario: Scenario,
    /// The teleporters.
    pub portals: Vec<Portal>,
    /// Where the bots come out in the end.
    pub ends: Vec<Point>,
    /// How long each place waits for its next bot, in seconds.
    pub wait: f64,
}

/// Points of a place to which one or several turns of its list lead.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stop {
    /// The number of the place.
    place: usize,
    /// The number of the spawn group.
    group: usize,
    /// How much closer to the player than in the source its targets are.
    share: f64,
}

/// Returns the scenario in which each place of the bots has teleporters for its own list, if its bots appear in lists and only differ in their sizes and points, and reports what
/// becomes of the bots that others stand for. None of them may be one that hits move.
pub(crate) fn part(
    scenario: &Scenario,
    is_moved: impl Fn(&Bot) -> bool,
    report: &mut Report,
) -> Option<Sides> {
    let bots = &scenario.bots.value;
    let count = places(&bots.kinds, bots.order).filter(|count| bots.turns.len() == *count)?;
    let map = &scenario.geometry.as_ref()?.value;
    let kinds: Vec<_> = bots.kinds.iter().collect();
    let model = model(scenario, &kinds).filter(|_| {
        !kinds
            .iter()
            .filter_map(|kind| kind.profile.as_ref())
            .any(|bot| is_moved(&bot.value))
    })?;
    let radius = |kind: &BotKind| {
        kind.profile
            .as_ref()
            .map(|bot| bot.value.character.hitbox.radius)
    };
    let least = radius(model)?;
    let is_larger = |kind: &BotKind| radius(kind) != Some(least);
    let eyes = player_eyes(scenario);
    let eyes = if kinds.iter().any(|kind| is_larger(kind)) {
        eyes?
    } else {
        eyes.unwrap_or_default()
    };
    let lists = lists(&kinds, &bots.turns, map, |kind| Some(least / radius(kind)?))?;
    let (wait, reasons) = wait(&kinds, count, &bots.turns)?;
    let mut rooms = Rooms::new(map, eyes);
    let starts: Vec<_> = lists.iter().map(|list| rooms.open(list, eyes)).collect();
    if !has_room(&rooms.ends, model, map) {
        return None;
    }
    let mut bot = model.clone();
    let profile = &mut bot.profile.as_mut()?.value;
    let near = nearest(&rooms.ends, &rooms.owners) < profile.free_radius;
    (profile.respawn_delay, profile.free_radius, profile.free_box) = (Range::default(), 0.0, None);
    (bot.places, bot.weight) = (Vec::new(), 1.0);
    let mut seen = vec![model.name.as_str()];
    for kind in &kinds {
        if !seen.contains(&kind.name.as_str()) {
            seen.push(&kind.name);
            let reason = is_larger(kind).then_some(CLOSER);
            report.add_value(
                kind.profile.as_ref()?,
                Some(format!("the bot for {}", model.name)),
                reason.as_slice(),
            );
        }
    }
    report.note(note(
        &lists,
        &rooms,
        wait,
        kinds.iter().any(|kind| is_larger(kind)),
    ));
    let mut scenario = scenario.clone();
    let reasons = reasons
        .into_iter()
        .chain([GOES_ON, FIRST])
        .chain(near.then_some(NEAR));
    scenario.bots = reasons.fold(scenario.bots, |bots, reason| bots.caveat(reason));
    let areas = starts.into_iter().map(|position| Area {
        position,
        ..Area::default()
    });
    let group = SpawnGroup {
        bots: vec![bot.name.clone()],
        areas: areas.collect(),
        path: None,
    };
    scenario.geometry.as_mut()?.value.spawn_groups = vec![group];
    (
        scenario.bots.value.kinds,
        scenario.bots.value.order,
        scenario.bots.value.count,
    ) = (vec![bot], Order::Fixed, count as i32);
    Some(Sides {
        scenario,
        portals: rooms.portals,
        ends: rooms.ends,
        wait,
    })
}

/// Tells somebody who goes on with the new scenario how its lists work, what they do otherwise, and what belongs together.
fn note(lists: &[Vec<Stop>], rooms: &Rooms, wait: f64, are_closer: bool) -> Note {
    let lengths: Vec<_> = lists.iter().map(|list| list.len().to_string()).collect();
    let (count, lengths) = (lists.len(), lengths.join(" and "));
    let (rooms, portals, opens) = (
        rooms.known.len(),
        rooms.portals.len(),
        AIMBEAST.spawn_sides.opens,
    );
    let mut before = vec![format!(
        "There are {count} places for bots, and each goes through a list of its own with {lengths} entries. A kill at one place brings the next entry of that place and changes nothing at the others."
    )];
    let mut after = vec![
        format!(
            "Aimbeast has a single list for all bots, so the lists are in the map: {portals} hidden teleporters (Show In Game is off), high above everything else."
        ),
        format!(
            "Each place has one spawn point in a teleporter of its own, which takes its Out IDs in turn. These are the list of the place, with {lengths} entries, and each begins anew by itself."
        ),
        format!(
            "Each entry leads to one of {rooms} more teleporters with Randomize Out Ids, which draw the point in the area of that entry. A bot goes through both in the moment in which it appears."
        ),
        format!(
            "SpawnOverlapProtectionDurationType is BOT LIFETIME, so a place is closed as long as its bot lives, and for the SpawnOverlapProtectionTime of {wait:.2} s after that. The next bot always appears at the place that is open again."
        ),
    ];
    let mut differences = vec![
        "It does not matter in which order you shoot the targets: each place always goes on with its own list.".to_owned(),
        "If you restart a run, the lists go on where the last run has ended. To begin with their first entries, go to the main menu and start the scenario from there.".to_owned(),
        format!("Each place waits by itself, always for the same {wait:.2} s, which is the mean of the delays in the original. If you hit several targets within {opens} s, the last one comes back a bit later. The first targets of a run also appear that much apart."),
    ];
    if are_closer {
        before.push("The targets have different sizes.".to_owned());
        after.push("All bots are the same small one here. Larger targets are closer to the player instead, so that they look exactly as large and are in the same direction.".to_owned());
        differences.push("That only holds for the eyes of a player who does not move.".to_owned());
    }
    Note {
        key: "list-per-place",
        chapter: Chapter::Spawning,
        title: "Each place has its own list of targets".to_owned(),
        summary: "Hidden teleporters let each place go through its own list, whatever you hit first.".to_owned(),
        before,
        after,
        differences,
        changes: vec![
            "The spawn points, the teleporters and the settings for spawns only work together. Do not delete or move the teleporters above the map, although nothing there can be seen in a run.".to_owned(),
            "To change the order at a place, change the Out IDs of the teleporter around its spawn point. The numbers are those of the teleporters in their order in the map, so a new one belongs at the end.".to_owned(),
            "To change how long a place waits, change SpawnOverlapProtectionTime. It must not be 0, or the place never opens again.".to_owned(),
            format!("Keep CustomSpawnDelay at {opens} s and SkipFirstSpawnDelay off. A teleporter only opens again 0.1 s after a bot has left it, and a bot that comes earlier stays up there."),
            "BotNumber has to be the number of places.".to_owned(),
        ],
    }
}

/// Returns the reason for bots of several places whose lists are one.
pub(crate) fn loss(kinds: &[BotKind], order: Order) -> Option<&'static str> {
    places(kinds, order).map(|_| ONE_ORDER)
}

/// Returns the records of a scenario whose bots appear in teleporters. Each of them closes its own one for its life and the time that this place waits then. The delay that all
/// share only keeps them out of a teleporter that is not open again yet.
pub(crate) fn records(sides: &Sides) -> Vec<NamedValue> {
    let opens = AIMBEAST.spawn_sides.opens;
    vec![
        ("CustomSpawnDelay?", Value::Bool(true)),
        ("CustomSpawnDelay", number(opens)),
        ("CustomSpawnDelayMax", number(opens)),
        ("SkipFirstSpawnDelay?", Value::Bool(false)),
        ("DisableSpawnOverlapProtection?", Value::Bool(false)),
        ("SpawnOverlapProtectionDurationType", text("BOT LIFETIME")),
        ("SpawnOverlapProtectionTime", number(sides.wait)),
        ("SpawnOverlapProtectionRadius", number(0.0)),
        (
            "SpawnOverlapProtectionRefreshBeforeSpawning?",
            Value::Bool(false),
        ),
    ]
}

/// Returns how many places the bots have, if each place has a list of its own.
fn places(kinds: &[BotKind], order: Order) -> Option<usize> {
    let count = kinds
        .iter()
        .map(|kind| kind.places.len())
        .max()
        .filter(|count| *count > 1)?;
    let is_own = |(number, kind): (usize, &BotKind)| {
        (0..count).all(|place| (kind.weight_at(place) > 0.0) == (place == number % count))
    };
    let are_lists = order == Order::InTurn
        && kinds.len().is_multiple_of(count)
        && kinds.iter().enumerate().all(is_own);
    are_lists.then_some(count)
}

/// Returns the bot that can stand for all others, which is the smallest one. None can if they differ in more than their sizes, if one of them moves, or if something else decides
/// where they appear. Targets only look alike at another distance for a player who stays where they are.
fn model<'a>(scenario: &Scenario, kinds: &[&'a BotKind]) -> Option<&'a BotKind> {
    let player = &scenario.player.as_ref()?.value;
    let is_plain = player.clear_view.is_none() && !scenario.bots.value.together;
    let radius = |kind: &BotKind| {
        kind.profile
            .as_ref()
            .map_or(f64::INFINITY, |bot| bot.value.character.hitbox.radius)
    };
    let first = bare(kinds.first()?);
    let are_alike = first.is_some() && kinds.iter().all(|kind| bare(kind) == first);
    let have_one_size = kinds.iter().all(|kind| radius(kind) == radius(kinds[0]));
    let stay = |kind: &&BotKind| {
        kind.profile
            .as_ref()
            .is_some_and(|bot| is_still_target(&bot.value))
    };
    let can_be =
        is_plain && are_alike && (have_one_size || is_still(player)) && kinds.iter().all(stay);
    kinds
        .iter()
        .copied()
        .filter(|_| can_be)
        .min_by(|one, other| radius(one).total_cmp(&radius(other)))
}

/// Returns a bot without what may differ between bots that stand for each other: their names, their points, their size, and what all bots of a scenario share.
fn bare(kind: &BotKind) -> Option<Bot> {
    let mut bot = kind.profile.as_ref()?.value.clone();
    let hitbox = &mut bot.character.hitbox;
    (hitbox.radius, hitbox.height) = (1.0, f64::from((hitbox.height / hitbox.radius) as f32));
    (bot.character.name, bot.character.eye_height) = (String::new(), 0.0);
    (bot.group, bot.respawn_delay) = (None, Range::default());
    (bot.free_radius, bot.free_box, bot.player_radius) = (0.0, None, 0.0);
    Some(bot)
}

/// Tells whether a bot is a round target that stays where it appears.
fn is_still_target(bot: &Bot) -> bool {
    let Bot {
        character,
        boost,
        dash,
        freeze,
        approach,
        gun,
        ..
    } = bot;
    let acts = boost.is_some()
        || dash.is_some()
        || freeze.is_some()
        || approach.is_some()
        || gun.is_some();
    let is_round = character.hitbox.shape != Shape::Box && character.hitbox.head.is_none();
    is_round
        && !acts
        && !bot.is_helper
        && character.movement.floats()
        && !bot.moves_level()
        && !bot.moves_up()
}

/// Returns to which points the turns of each place lead, until its list begins anew. There is nothing if two places have points in common, or if something moves
/// their bots.
fn lists(
    kinds: &[&BotKind],
    turns: &[usize],
    map: &Map,
    share: impl Fn(&BotKind) -> Option<f64>,
) -> Option<Vec<Vec<Stop>>> {
    let count = turns.len();
    let stops = kinds.iter().enumerate().map(|(number, kind)| {
        let group = map
            .spawn_groups
            .iter()
            .position(|group| group.bots.contains(&kind.name))?;
        Some(Stop {
            place: number % count,
            group,
            share: share(kind)?,
        })
    });
    let stops: Vec<_> = stops.collect::<Option<_>>()?;
    let mut owners = BTreeMap::new();
    let is_own = stops
        .iter()
        .all(|stop| *owners.entry(stop.group).or_insert(stop.place) == stop.place);
    let is_free = |group: &usize| {
        map.spawn_groups[*group].path.is_none()
            && map.spawn_groups[*group]
                .areas
                .iter()
                .all(|area| is_untouched(area, map))
    };
    if !is_own || !owners.keys().all(is_free) {
        return None;
    }
    let lists = turns.iter().enumerate().map(|(place, turns)| {
        stops
            .iter()
            .copied()
            .skip(place)
            .step_by(count)
            .take(*turns)
            .collect()
    });
    Some(lists.collect())
}

/// Tells whether no zone of the map is close to an area.
fn is_untouched(area: &Area, map: &Map) -> bool {
    map.zones.iter().all(|zone| {
        (zone.position - area.position).length()
            > zone.size.length() + area.size.length() + AIMBEAST.spawn_sides.apart
    })
}

/// Returns how long a place waits for its next bot: the mean of all turns, so that a run has as many pauses as in the source. There is none if some of the bots never come back.
fn wait(kinds: &[&BotKind], count: usize, turns: &[usize]) -> Option<(f64, Vec<&'static str>)> {
    let delays = |place: usize| {
        kinds
            .iter()
            .skip(place)
            .step_by(count)
            .take(turns[place])
            .map(|kind| kind.profile.as_ref().map(|bot| bot.value.respawn_delay))
    };
    let delays: Vec<Vec<_>> = (0..count)
        .map(|place| delays(place).collect::<Option<_>>())
        .collect::<Option<_>>()?;
    let means = delays
        .iter()
        .map(|delays| delays.iter().map(|delay| delay.mean()).sum::<f64>() / delays.len() as f64);
    let mean = means.sum::<f64>() / count as f64;
    let delays = delays.concat();
    let first = *delays.first()?;
    let differ = first.min != first.max || delays.iter().any(|delay| *delay != first);
    let opens = AIMBEAST.spawn_sides.opens;
    let reasons = [differ.then_some(ONE_DELAY), (mean < opens).then_some(OPENS)];
    let come_back = delays
        .iter()
        .all(|delay| delay.max < AIMBEAST.write_bots.never);
    come_back.then(|| (mean.max(opens), reasons.into_iter().flatten().collect()))
}

/// Tells whether a bot has room at all points, so that a teleporter does not put it anywhere else (`FindTeleportSpot`, 0x142d53320).
fn has_room(ends: &[Point], bot: &BotKind, map: &Map) -> bool {
    let obstacles = Obstacles::of(map);
    let size = bot.profile.as_ref().map_or([0.0; 2], |bot| {
        [
            bot.value.character.hitbox.radius,
            half_body(&bot.value.character.hitbox),
        ]
    });
    ends.iter().all(|end| {
        obstacles.free_step(&Capsule::upright(*end, size), (&[], &[]), false)
            == Some(Point::default())
    })
}

/// Returns the shortest way between points of two places.
fn nearest(ends: &[Point], owners: &[usize]) -> f64 {
    let all = ends.iter().zip(owners);
    let ways = all.clone().flat_map(|(one, place)| {
        all.clone()
            .filter(move |(_, other)| *other != place)
            .map(move |(other, _)| (*one - *other).length())
    });
    ways.fold(f64::INFINITY, f64::min)
}

/// Returns a point at which nobody is turned.
fn level(position: Point) -> Spawn {
    Spawn {
        position,
        ..Spawn::default()
    }
}

/// The teleporters, which stand in a row high above a map.
pub(super) struct Rooms<'a> {
    /// The map.
    map: &'a Map,
    /// Where the next room is.
    next: Point,
    /// The points of the turns that have one already, with the number of the way in.
    known: Vec<(Stop, usize)>,
    /// All teleporters.
    pub(super) portals: Vec<Portal>,
    /// Where bots come out in the end.
    ends: Vec<Point>,
    /// The number of the place of each of these.
    owners: Vec<usize>,
}

impl<'a> Rooms<'a> {
    /// Begins above everything in a map.
    pub(super) fn new(map: &'a Map, eyes: Point) -> Self {
        let solids = map
            .solids
            .iter()
            .map(|solid| solid.position.z + solid.size.length());
        let zones = map
            .zones
            .iter()
            .map(|zone| zone.position.z + zone.size.length());
        let top = solids.chain(zones).fold(eyes.z, f64::max);
        Self {
            map,
            next: Point::new(eyes.x, eyes.y, top + AIMBEAST.spawn_sides.apart),
            known: Vec::new(),
            portals: Vec::new(),
            ends: Vec::new(),
            owners: Vec::new(),
        }
    }

    /// Adds a teleporter with these ways out in a room of its own, and returns the place at which it notices each body, which is on one of its sides.
    pub(super) fn enter(&mut self, outs: Vec<usize>, is_random: bool) -> Point {
        let [low, high] = PORTAL.ends();
        let middle = self.next;
        self.next.x += AIMBEAST.spawn_sides.apart;
        self.portals.push(Portal {
            block: PORTAL.fill(middle, Rotation::default(), high - low),
            outs,
            is_random,
        });
        middle + Point::new((high - low).x / 2.0, 0.0, 0.0)
    }

    /// Adds a teleporter for all bots of a kind above a point, higher than all others, whose ways out come by chance. Returns the place at which it notices each body.
    pub(super) fn enter_above(&mut self, below: Point, outs: Vec<usize>) -> Point {
        (self.next.x, self.next.y) = (below.x, below.y);
        let place = self.enter(outs, true);
        self.next.z += AIMBEAST.spawn_sides.apart;
        place
    }

    /// Adds a way out at a point, which leads ahead of that, and returns its number.
    pub(super) fn leave(&mut self, end: Spawn) -> usize {
        self.portals.push(Portal {
            block: way_out(end.position, end.rotation.upright()),
            outs: Vec::new(),
            is_random: false,
        });
        self.portals.len() - 1
    }

    /// Adds the teleporters for a list, and returns where its bots have to appear.
    fn open(&mut self, list: &[Stop], eyes: Point) -> Point {
        let turns = list.iter().map(|stop| self.visit(*stop, eyes)).collect();
        self.enter(turns, false)
    }

    /// Returns the number of the way that leads to a point of a turn, and adds that if there is none yet.
    fn visit(&mut self, stop: Stop, eyes: Point) -> usize {
        if let Some((_, number)) = self.known.iter().find(|(known, _)| *known == stop) {
            return *number;
        }
        let closer = |area: &Area| Area {
            position: eyes + (area.position - eyes) * stop.share,
            size: area.size * stop.share,
            spread: area.spread * stop.share,
            ..*area
        };
        let areas: Vec<_> = self.map.spawn_groups[stop.group]
            .areas
            .iter()
            .map(closer)
            .collect();
        let ends = spread(
            &areas,
            true,
            AIMBEAST.spawn_sides.most_points,
            &mut Vec::new(),
        );
        self.owners.extend(vec![stop.place; ends.len()]);
        let outs = ends
            .iter()
            .map(|end| self.leave(level(end.position)))
            .collect();
        self.ends.extend(ends.iter().map(|end| end.position));
        let into = self.enter(outs, true);
        let number = self.leave(level(into));
        self.known.push((stop, number));
        number
    }
}
