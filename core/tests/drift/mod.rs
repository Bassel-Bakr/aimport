//! Compares what a scenario is like with what is left of it after a conversion
//! there and back.

use geometry::maths::Maths;
use std::collections::BTreeSet;

use crate::starts::{self, Start};
use contracts::report::Report;
use contracts::scenario::map::Map;
use contracts::scenario::profiles::{
    Bot, Change, Character, Crouching, Held, Jumps, Magazine, Movement, Pattern, Player, Range,
    Reaction, Swing, Weapon,
};
use contracts::scenario::{Scenario, Sourced};
use geometry::solid::Surface;
use geometry::space::{Point, bounds};
use physics::obstacles::Obstacles;

/// Largest difference between equal numbers, as a share of the larger one.
const NEAR: f64 = 0.001;

/// Largest difference in centimetres between equal places in a map. A character
/// may be 2 cm above the ground.
const NEAR_PLACE: f64 = 2.5;

/// Number of jumps in the air that no bot uses up before it lands.
const ENDLESS: u32 = 100;

/// A name and a number that should not change.
type Fact = (&'static str, f64);

/// A conversion there and back.
pub struct Trip<'a> {
    /// What the scenario was like first, after one conversion and at the end.
    pub scenarios: &'a [Scenario; 3],
    /// What both conversions reported.
    pub reports: &'a [Report; 2],
}

impl Trip<'_> {
    /// Lists what differs at the end, and whether a report has a reason for
    /// something in the same profile.
    pub fn differences(&self) -> BTreeSet<String> {
        let [before, between, after] = self.scenarios;
        let mut found = self.player();
        if before.bots.value.count != after.bots.value.count {
            let [before, between] = [before, between].map(all_bots);
            found.insert(format!("{}: bots: count", self.note(&before, &between)));
        }
        for kind in &before.bots.value.kinds {
            let find = |scenario: &Scenario| {
                let mut kinds = scenario.bots.value.kinds.iter();
                let kind = kinds.find(|other| is_name(&other.name, &kind.name));
                kind.and_then(|kind| kind.profile.clone())
            };
            match (&kind.profile, find(after)) {
                (Some(bot), Some(after)) => found.extend(self.bot(bot, find(between), &after)),
                (Some(bot), None) => {
                    let note = self.note(&bot.sources, &all_bots(between));
                    found.insert(format!("{note}: bots: one is missing"));
                }
                (None, _) => {}
            }
        }
        let marks = marks(before, after);
        if let (Some(before), Some(after)) = (&before.geometry, &after.geometry) {
            let note = self.note(&before.sources, &sources(between.geometry.as_ref()));
            let places = places(&before.value, &after.value, marks).into_iter();
            found.extend(places.map(|place| {
                let note = self.justified(place).unwrap_or(note);
                format!("{note}: map: {place}")
            }));
        }
        found
    }

    /// Names the kind of a difference between the maps that is right although the entry of the
    /// map has no reason.
    fn justified(&self, place: &str) -> Option<&'static str> {
        let bots = all_bots(&self.scenarios[0]);
        let has_less = has_reason(&self.reports[0], &bots, &["helper is left out"]);
        match place {
            BOTS if has_less => Some("Differs, because helpers are left out"),
            HIGHER_BOTS if self.has_bots_in_blocks() => {
                Some("Differs, because the source has bots in a block")
            }
            _ => None,
        }
    }

    /// Tells whether a bot that falls first appears with a part of its body in a block.
    fn has_bots_in_blocks(&self) -> bool {
        let scenario = &self.scenarios[0];
        let Some(map) = scenario.geometry.as_ref().map(|map| &map.value) else {
            return false;
        };
        let obstacles = Obstacles::of(map);
        scenario.bots.value.kinds.iter().any(|kind| {
            let bot = kind.profile.as_ref().map(|bot| &bot.value.character);
            let falling = bot.filter(|character| !character.movement.floats());
            let mut areas = map.areas(&kind.name).iter();
            falling.is_some_and(|character| {
                areas.any(|area| Start::new(area.position, character, &obstacles).is_in_block)
            })
        })
    }

    /// Lists what differs for the player and the weapons.
    fn player(&self) -> BTreeSet<String> {
        let [Some(before), between, Some(after)] =
            self.scenarios.each_ref().map(|it| it.player.as_ref())
        else {
            return BTreeSet::new();
        };
        let note = self.note(&before.sources, &sources(between));
        let mut bodies = [before, after].map(|player| body(&player.value.character, [true; 5]));
        if before.value.character.movement.speed == 0.0 {
            for facts in &mut bodies {
                clear(facts, &UNSEEN);
            }
        }
        let mut found: BTreeSet<_> = show(note, "player", &bodies).collect();
        if before.value.weapons.len() != after.value.weapons.len() {
            let weapons = [Some(before), between].map(all_weapons);
            let note = self.note(&weapons[0], &weapons[1]);
            found.insert(format!("{note}: weapons: count"));
        }
        for (index, weapon) in before.value.weapons.iter().enumerate() {
            let between = between.and_then(|player| player.value.weapons.get(index));
            if let Some(after) = after.value.weapons.get(index) {
                let note = self.note(&weapon.sources, &sources(between));
                let survives = self.survives(&weapon.value);
                let weapons = [weapon, after].map(|weapon| self::weapon(&weapon.value, survives));
                found.extend(show(note, "weapon", &weapons));
            }
        }
        found
    }

    /// Tells whether any bot first survives a hit of a weapon on its body.
    fn survives(&self, weapon: &Weapon) -> bool {
        let mut kinds = self.scenarios[0].bots.value.kinds.iter();
        kinds.any(|kind| {
            let bot = kind.profile.as_ref().map(|bot| &bot.value);
            bot.is_some_and(|bot| !bot.is_helper && bot.survives(weapon.damage.body))
        })
    }

    /// Lists what differs for a bot and its movement.
    fn bot(
        &self,
        before: &Sourced<Bot>,
        between: Option<Sourced<Bot>>,
        after: &Sourced<Bot>,
    ) -> Vec<String> {
        let [first, second, _] = self.scenarios;
        let own = [&before.sources[..], &first.bots.sources].concat();
        let other = [sources(between.as_ref()), second.bots.sources.clone()].concat();
        let note = self.note(&own, &other);
        let ways = ways(&before.value, true);
        let bots = [before, after].map(|it| bot(&it.value, ways));
        let mut found: Vec<_> = show(note, "bot", &bots).collect();
        let patterns = before.value.patterns.iter().zip(&after.value.patterns);
        for (index, (before, after)) in patterns.enumerate() {
            let between = between.as_ref();
            let between = between.and_then(|bot| bot.value.patterns.get(index));
            let before_all = [&before.sources[..], &own].concat();
            let note = self.note(&before_all, &[sources(between), other.clone()].concat());
            let patterns = [before, after].map(|it| pattern(&it.value));
            found.extend(show(note, "movement", &patterns));
        }
        found
    }

    /// Says which conversion has a reason in an entry with one of these sources.
    fn note(&self, before: &[String], between: &[String]) -> &'static str {
        if has_reason(&self.reports[0], before, &[""]) {
            "Differs, with a reason there"
        } else if has_reason(&self.reports[1], between, &[""]) {
            "Differs, with a reason back"
        } else {
            "Differs, WITHOUT A REASON"
        }
    }
}

/// Tells whether a report has a reason with one of some words for something with one of these
/// sources.
pub fn has_reason(report: &Report, wanted: &[String], words: &[&str]) -> bool {
    report.entries.iter().any(|entry| {
        let mut sources = entry.sources.iter();
        let mut reasons = entry.reasons.iter();
        reasons.any(|reason| words.iter().any(|word| reason.contains(word)))
            && sources.any(|source| wanted.contains(source))
    })
}

/// Returns the sources of a value that may be missing.
pub fn sources<T>(value: Option<&Sourced<T>>) -> Vec<String> {
    value.map_or_else(Vec::new, |value| value.sources.clone())
}

/// Returns the sources of all weapons of a player.
fn all_weapons(player: Option<&Sourced<Player>>) -> Vec<String> {
    let weapons = player.into_iter().flat_map(|player| &player.value.weapons);
    let sources = weapons.flat_map(|weapon| &weapon.sources);
    sources.cloned().collect()
}

/// Returns the sources of all bots and of their slots.
pub fn all_bots(scenario: &Scenario) -> Vec<String> {
    let bots = &scenario.bots;
    let kinds = bots.value.kinds.iter();
    let profiles = kinds.flat_map(|kind| sources(kind.profile.as_ref()));
    profiles.chain(bots.sources.clone()).collect()
}

/// Shows the facts that differ between two lists.
fn show(note: &str, kind: &str, [before, after]: &[Vec<Fact>; 2]) -> impl Iterator<Item = String> {
    let facts = differences(before, after).into_iter();
    let start = format!("{note}: {kind}");
    facts.map(move |fact| format!("{start}: {fact}"))
}

/// Tells whether a name is the same, apart from characters that a game does not
/// allow and from the names of scenarios before it.
pub fn is_name(found: &str, name: &str) -> bool {
    let plain = |name: &str| -> String {
        let letters = name.chars().filter(|letter| letter.is_alphanumeric());
        letters.flat_map(char::to_lowercase).collect()
    };
    plain(found).ends_with(&plain(name))
}

/// Returns the names of the numbers that differ.
fn differences(before: &[Fact], after: &[Fact]) -> BTreeSet<&'static str> {
    let facts = before.iter().zip(after);
    let changed = facts.filter(|((_, before), (_, after))| {
        (before - after).abs() > NEAR * before.abs().max(after.abs()).max(1.0)
    });
    changed.map(|((name, _), _)| *name).collect()
}

/// Tells which directions a bot takes: only to a side, only ahead, only back, ahead and
/// to a side, and back and to a side. Directions that only lead back to its distance from the
/// player count if `with_returns` is set.
pub fn ways(bot: &Bot, with_returns: bool) -> [bool; 5] {
    let mut found = [false; 5];
    for pattern in &bot.patterns {
        let is_diagonal = pattern.value.sideways.is_some();
        let is_taken = |share: f64| with_returns || share > 0.0;
        let [level, ahead, back] = pattern.value.shares().map(|it| it.is_some_and(is_taken));
        let used = [
            level && is_diagonal,
            ahead && !is_diagonal,
            back && !is_diagonal,
            ahead && is_diagonal,
            back && is_diagonal,
        ];
        found = [0, 1, 2, 3, 4].map(|way| found[way] || used[way]);
    }
    found
}

/// Lists how fast a character is in some directions, and 0 for the others.
pub fn speeds(movement: &Movement, ways: [bool; 5]) -> Vec<Fact> {
    let directions = movement.directions;
    let split = |factor: f64, part: f64| [part, 1.0].map(|it| factor * it / part.hypotenuse(1.0));
    let ahead = split(1.0, directions.ahead_part);
    let back = split(directions.back_sideways, directions.back_part);
    let facts = [
        ("speed to a side", directions.sideways, ways[0]),
        ("speed ahead", 1.0, ways[1]),
        ("speed back", directions.back, ways[2]),
        ("speed ahead on a diagonal", ahead[0], ways[3]),
        ("speed to a side on a way ahead", ahead[1], ways[3]),
        ("speed back on a diagonal", back[0], ways[4]),
        ("speed to a side on a way back", back[1], ways[4]),
    ];
    let facts = facts.into_iter();
    facts
        .map(|(name, factor, is_used)| (name, movement.speed * factor * f64::from(is_used)))
        .collect()
}

/// Lists the numbers of a character who takes some directions.
fn body(character: &Character, ways: [bool; 5]) -> Vec<Fact> {
    let hitbox = &character.hitbox;
    let head = hitbox.head.map(|head| (head.radius, head.offset));
    let (head_radius, head_offset) = head.unwrap_or_default();
    let movement = &character.movement;
    let flight = movement.flight;
    let mut facts = speeds(movement, ways);
    facts.extend([
        ("shape", f64::from(hitbox.shape as u8)),
        ("radius", hitbox.radius),
        ("height", hitbox.height),
        ("head radius", head_radius),
        ("head offset", head_offset),
        ("only headshots", f64::from(hitbox.only_headshots)),
        ("eye height", character.eye_height),
        ("health", character.health),
        ("regeneration", character.regeneration),
        ("invincible", f64::from(character.invincible)),
        ("crouch speed", movement.crouch_speed),
        ("acceleration", movement.acceleration),
        ("friction", movement.friction),
        ("braking friction", movement.braking_friction),
        ("braking", movement.braking_deceleration),
        ("air control", movement.air_control),
        ("gravity", movement.gravity),
        ("slowest jump", movement.jump_speed.min),
        ("jump speed", movement.jump_speed.max),
        ("falling speed", movement.fall_speed.unwrap_or_default()),
        ("step height", movement.step_height),
        ("flying", f64::from(flight.is_some())),
        ("up speed", flight.map_or(0.0, |flight| flight.up_speed)),
        ("down speed", flight.map_or(0.0, |flight| flight.down_speed)),
        ("jetpack", f64::from(movement.jetpack.is_some())),
    ]);
    facts
}

/// What does not matter for a player who cannot walk, and so cannot crouch or jump either. Where
/// the eyes are is compared on its own.
const UNSEEN: [&str; 9] = [
    "shape",
    "radius",
    "height",
    "head radius",
    "head offset",
    "eye height",
    "crouch speed",
    "slowest jump",
    "jump speed",
];

/// Speeds that do not matter for a bot that stands still.
const SPEEDS: [&str; 4] = ["crouch speed", "air control", "up speed", "down speed"];

/// Lists the numbers of a bot without its movement, for the directions that it takes
/// first. The order and the time of patterns only matter if there are several.
fn bot(bot: &Bot, ways: [bool; 5]) -> Vec<Fact> {
    let mut facts = body(&bot.character, ways);
    let has_several = bot.patterns.len() > 1;
    let time = if has_several {
        bot.pattern_time
    } else {
        Range::default()
    };
    facts.extend([
        ("patterns", bot.patterns.len() as f64),
        (
            "pattern order",
            f64::from(has_several && bot.patterns_in_order),
        ),
        ("least pattern time", time.min),
        ("most pattern time", time.max),
        ("least respawn delay", bot.respawn_delay.min),
        ("most respawn delay", bot.respawn_delay.max),
        (
            "waits for a hit",
            f64::from(bot.waits && (bot.moves_level() || bot.moves_up())),
        ),
        ("free radius", bot.free_radius),
        ("helper", f64::from(bot.is_helper)),
        ("pushes", bot.pushes.len() as f64),
        ("scores", f64::from(bot.scores)),
    ]);
    facts.extend(air_jumps(bot));
    if bot.patterns.is_empty() {
        clear(&mut facts, &SPEEDS);
    }
    facts
}

/// Sets the numbers with some names to 0.
fn clear(facts: &mut [Fact], names: &[&str]) {
    let wanted = facts.iter_mut().filter(|(name, _)| names.contains(name));
    wanted.for_each(|(_, number)| *number = 0.0);
}

/// Lists the numbers for the jumps of a bot, which are 0 if it never jumps.
fn air_jumps(bot: &Bot) -> [Fact; 3] {
    let mut patterns = bot.patterns.iter();
    let is_used = patterns.any(|pattern| pattern.value.jumps.is_some());
    let movement = &bot.character.movement;
    let air = movement.air_jumps.filter(|_| is_used);
    let keeps_jumping = is_used && movement.keeps_jumping;
    [
        (
            "jumps in the air",
            air.map_or(0.0, |air| f64::from(air.count.min(ENDLESS))),
        ),
        ("speed in the air", air.map_or(0.0, |air| air.speed)),
        ("jumps at each landing", f64::from(keeps_jumping)),
    ]
}

/// Lists the numbers of a movement pattern.
fn pattern(pattern: &Pattern) -> Vec<Fact> {
    let swing = |swing: &Option<Swing>| {
        let swing = swing.unwrap_or_default();
        [swing.there.mean(), swing.back.mean(), swing.pause.mean()]
    };
    let [left, right, side_pause] = swing(&pattern.sideways);
    let [ahead, back, ahead_pause] = swing(&pattern.forward);
    let [up, down, up_pause] = swing(&pattern.upward);
    let distance = pattern.distance.unwrap_or_default();
    let time = pattern.time.unwrap_or_default();
    let mut facts = vec![
        ("time to the left", left),
        ("time to the right", right),
        ("pause at the sides", side_pause),
        ("time ahead", ahead),
        ("time back", back),
        ("pause ahead or back", ahead_pause),
        ("time up", up),
        ("time down", down),
        ("pause up or down", up_pause),
        ("least distance", distance.min),
        ("most distance", distance.max),
        ("least own time", time.min),
        ("most own time", time.max),
        ("turns at a change", f64::from(pattern.turns)),
        ("turns at walls", f64::from(pattern.walls.is_some())),
    ];
    facts.extend(jump_key(pattern.jumps));
    facts.extend(crouching(pattern.crouching));
    facts.extend(turns_at_hits(pattern.reaction));
    facts
}

/// Lists the numbers for how hits turn a bot around, which are 0 if they do not.
fn turns_at_hits(reaction: Option<Reaction>) -> [Fact; 3] {
    let chance = |change| {
        let reaction = reaction.filter(|it| it.change == change);
        reaction.map_or(0.0, |reaction| reaction.chance)
    };
    let delay = reaction.map_or(0.0, |reaction| reaction.delay.mean());
    [
        ("turns to the other side at hits", chance(Change::Sideways)),
        ("turns ahead or back at hits", chance(Change::Forward)),
        ("delay of reactions to hits", delay),
    ]
}

/// Lists the numbers for the jump key of a bot, which are 0 if it never uses it. The interval
/// does not matter if it never lets go of the key.
fn jump_key(jumps: Option<Jumps>) -> [Fact; 4] {
    let time = jumps.map_or(0.0, |jumps| jumps.interval.mean());
    let [chance, time, in_turns, pause] = match jumps.map(|jumps| jumps.held) {
        None => [0.0; 4],
        Some(Held::ByChance(1.0)) => [1.0, 0.0, 0.0, 0.0],
        Some(Held::ByChance(chance)) => [chance, time, 0.0, 0.0],
        Some(Held::InTurns { pause }) => [0.0, time, 1.0, pause.mean()],
    };
    [
        ("jumps", chance),
        ("jump time", time),
        ("jumps in turns", in_turns),
        ("pause between two keys", pause),
    ]
}

/// Lists the numbers for how a bot crouches. One that never does has all of its speed and its
/// height. The interval does not matter if it always does.
fn crouching(crouching: Option<Crouching>) -> [Fact; 5] {
    let share = crouching.map_or(0.0, |it| it.share());
    let time = crouching.map_or(0.0, |it| it.interval.mean());
    let in_turns = crouching.is_some_and(|it| matches!(it.held, Held::InTurns { .. }));
    [
        ("crouches", share),
        ("crouch time", if share < 1.0 { time } else { 0.0 }),
        ("crouches in turns", f64::from(in_turns)),
        (
            "speed while it crouches",
            crouching.map_or(1.0, |it| it.speed),
        ),
        (
            "height while it crouches",
            crouching.map_or(1.0, |it| it.height),
        ),
    ]
}

/// Returns how many shots a hit puts back that does not kill, and one that does.
fn refills(magazine: Option<Magazine>) -> [f64; 2] {
    magazine.map_or([0.0; 2], |magazine| {
        let hit = magazine.shots_per_hit;
        [hit, hit + magazine.shots_per_kill].map(|shots| shots.min(magazine.shots))
    })
}

/// Lists the numbers of a weapon. What a hit does that does not kill only matters if a bot
/// survives one, and nobody can shoot what is left in a magazine for less than a shot.
fn weapon(weapon: &Weapon, survives: bool) -> Vec<Fact> {
    let magazine = weapon.magazine;
    let [refill, last_refill] = refills(magazine);
    let projectile = weapon.projectile;
    let recoil = weapon.recoil.map(|recoil| recoil.up);
    vec![
        ("body damage", weapon.damage.body),
        ("head damage", weapon.damage.head),
        ("falloff", f64::from(weapon.falloff.is_some())),
        ("reach", weapon.reach.unwrap_or_default()),
        ("bullets", weapon.bullets),
        ("shot interval", weapon.shot_interval),
        ("automatic", f64::from(weapon.is_automatic)),
        ("magazine", magazine.map_or(0.0, |it| it.shots.floor())),
        ("reload time", magazine.map_or(0.0, |it| it.reload_time)),
        ("bullets back for a hit", refill * f64::from(survives)),
        ("bullets back for a kill", last_refill),
        ("bullet speed", projectile.map_or(0.0, |it| it.speed)),
        ("spread", weapon.spread.standing),
        ("recoil", recoil.unwrap_or_default().mean()),
    ]
}

/// Returns the bounds of the solids in a map with some surfaces, if there are any.
fn corners(map: &Map, surfaces: &[Surface]) -> Option<(Point, Point)> {
    let solids = map
        .solids
        .iter()
        .filter(|it| surfaces.contains(&it.surface));
    let corners: Vec<_> = solids.flat_map(|solid| solid.bodies().concat()).collect();
    (!corners.is_empty()).then(|| bounds(&corners))
}

/// Tells whether bounds are around others, or nearly.
fn is_around(outer: (Point, Point), inner: (Point, Point)) -> bool {
    let steps = [inner.0 - outer.0, outer.1 - inner.1];
    steps
        .iter()
        .all(|step| step.axes().iter().all(|axis| *axis > -NEAR_PLACE))
}

/// Tells whether a place is only further up than another one.
fn is_higher(before: Point, after: Point) -> bool {
    let step = after - before;
    step.x.abs().max(step.y.abs()) < NEAR_PLACE && step.z > 0.0
}

/// Returns how far the part of the player that keeps its height is above the first spawn point,
/// before and after a conversion: the eyes of one who first floats or cannot walk, once the body
/// rests, and the feet of any other.
fn marks(before: &Scenario, after: &Scenario) -> [Point; 2] {
    let player = |it: &Scenario| Some(it.player.as_ref()?.value.character.clone());
    let only_looks = player(before).is_some_and(|player| starts::only_looks(&player));
    let mark = |scenario: &Scenario| {
        let player = player(scenario)?;
        if !only_looks {
            return Some(-player.hitbox.height / 2.0);
        }
        let map = &scenario.geometry.as_ref()?.value;
        let place = map.player_spawns.first()?.position;
        let start = Start::new(place, &player, &Obstacles::of(map));
        Some(start.eyes - place.z)
    };
    [before, after].map(|it| Point::new(0.0, 0.0, mark(it).unwrap_or_default()))
}

/// Name of the difference in where the bots appear.
const BOTS: &str = "places of the bots";

/// Name of the difference in how high the bots appear.
const HIGHER_BOTS: &str = "the bots are higher";

/// Lists what differs between the places in two maps, where these parts of the player are
/// compared. What everybody sees but nobody gets to may be a wall after a conversion.
fn places(before: &Map, after: &Map, marks: [Point; 2]) -> BTreeSet<&'static str> {
    let mut found = BTreeSet::new();
    let is_near = |one: Point, other: Point| (one - other).length() < NEAR_PLACE;
    for (name, surface) in [
        ("bounds of the walls", Surface::Wall),
        ("bounds of the invisible walls", Surface::Glass),
        ("bounds for characters only", Surface::CharacterClip),
        ("bounds for shots only", Surface::ShotClip),
    ] {
        let [least, last] = [before, after].map(|map| corners(map, &[surface]));
        let most = match surface {
            Surface::Wall => corners(before, &[surface, Surface::Scenery]),
            _ => least,
        };
        let is_same = match (least, most, last) {
            (Some(least), Some(most), Some(last)) => {
                is_around(last, least) && is_around(most, last)
            }
            _ => least == last,
        };
        if !is_same {
            found.insert(name);
        }
    }
    let spawns = before.player_spawns.iter().zip(&after.player_spawns);
    for (before, after) in spawns.take(1) {
        let [first, last] = [before.position + marks[0], after.position + marks[1]];
        if !is_near(first, last) {
            found.insert(if is_higher(first, last) {
                "the player is higher"
            } else {
                "place of the player"
            });
        }
        let ahead = Point::new(100.0, 0.0, 0.0);
        if !is_near(before.rotation.apply(ahead), after.rotation.apply(ahead)) {
            found.insert("where the player looks");
        }
    }
    let middle = |map: &Map| {
        let areas = map.spawn_groups.iter().flat_map(|group| &group.areas);
        let places: Vec<_> = areas.map(|area| area.position).collect();
        (!places.is_empty()).then(|| bounds(&places))
    };
    match (middle(before), middle(after)) {
        (Some(before), Some(after)) if is_near(before.0, after.0) && is_near(before.1, after.1) => {
        }
        (Some((low, _)), Some((new_low, _))) if is_higher(low, new_low) => {
            found.insert(HIGHER_BOTS);
        }
        (None, None) => {}
        _ => {
            found.insert(BOTS);
        }
    }
    found
}
