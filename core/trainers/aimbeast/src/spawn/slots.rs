//! Ties each kind of bots to a place of its own, although the game has a single list for all of them (docs/spawning.md, part 5).
//!
//! The spawner does not know which bot has died. So each place has a hidden spawn point of its own that stays closed as long as its bot lives, and an event goes on through the list all the time until it comes to a kind whose point is open.
//! Between two kinds, the list has an entry whose only point is where the player stands, so nobody ever appears there. Without that, the spawner would go back to the last open point, which can be that of another kind. It only looks for points while a bot
//! is missing, so there is always one more to come than there are places. A run begins without any bots, because a teleporter that one has used right before a restart is still closed. Another event lets them in after that.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::bodies::{half_body, is_still};
use crate::common::pads::TrackPad;
use crate::common::portals::Portal;
use crate::file::format::{FString, Value};
use crate::file::parts::{NamedValue, number, text};
use crate::spawn::once::appear_once;
use crate::spawn::points::Points;
use crate::spawn::sides::Rooms;
use contracts::report::{Chapter, Note};
use contracts::scenario::map::{Effect, Map, Spawn, Zone};
use contracts::scenario::profiles::{Bot, Pattern, Player, Range};
use contracts::scenario::{Order, Scenario};
use geometry::maths::Maths;
use geometry::space::{Point, Rotation};
use physics::obstacles::{Capsule, Obstacles};
use simulation::zones::Fate;

/// Reason for bots that wait longer.
const LATER: &str = "bots come back up to a fifth of a second later, because an event has to find the place that is open again";

/// Reason for bots with different delays.
const ONE_DELAY: &str = "all bots come back after the same time, which is the mean of their delays";

/// Reason for bots that may appear closer to others.
const NEAR: &str =
    "new bots keep away from where the others appear, not from where these are at the moment";

/// What ties the kinds of bots of a scenario to their places.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Tie {
    /// How many places each kind has.
    pub counts: Vec<usize>,
    /// Whether the bots of each kind only ever run at the player.
    pub run: Vec<bool>,
    /// With which speed the bots of each kind set off, because those of the source already have it when they appear here.
    pub paces: Vec<f64>,
    /// The radius and half the height of the bots of each kind.
    pub bodies: Vec<[f64; 2]>,
    /// How long each place waits for its next bot, in seconds.
    pub wait: f64,
    /// Distances in centimetres that new bots keep from others: as far as in the source, or without touching if there are too few points for that.
    pub apart: [f64; 2],
    /// What differs from the source.
    pub reasons: Vec<&'static str>,
}

/// Returns the tie for a scenario in which each place always has the same kind of bot, if there are several kinds and nothing else decides where these appear. The player has to stay in place.
pub(crate) fn tie(scenario: &Scenario) -> Option<Tie> {
    let bots = &scenario.bots.value;
    let player = &scenario.player.as_ref()?.value;
    let map = &scenario.geometry.as_ref()?.value;
    let profiles = bots.kinds.iter().map(|kind| kind.profile.as_ref());
    let profiles: Vec<&Bot> = profiles
        .map(|bot| bot.map(|bot| &bot.value))
        .collect::<Option<_>>()?;
    let kinds = 2..=AIMBEAST.spawn_slots.most_kinds;
    let is_plain = bots.order == Order::Fixed
        && !bots.together
        && kinds.contains(&bots.kinds.len())
        && is_still(player)
        && player.clear_view.is_none()
        && scenario.total_bot_lives().is_none();
    let is_other = |bot: &&&Bot| {
        bot.is_helper
            || bot.approach.is_some()
            || bot.respawn_delay.max >= AIMBEAST.write_bots.never
    };
    let is_led = map
        .spawn_groups
        .iter()
        .any(|group| group.path.is_some() || group.areas.iter().any(|it| is_in(it.position, map)));
    let has_others = is_led || profiles.iter().any(|bot| is_other(&bot));
    if !is_plain || has_others || appear_once(bots.kinds.iter()) || is_moved(player, map) {
        return None;
    }
    let counts = bots.kinds.iter().map(|kind| kind.weight.round().max(1.0));
    let counts: Vec<_> = counts.map(|count| count as usize).collect();
    let all: usize = counts.iter().sum();
    let sum: f64 = profiles
        .iter()
        .zip(&counts)
        .map(|(bot, count)| (bot.respawn_delay.mean() + bot.hidden) * *count as f64)
        .sum();
    let first = profiles.first()?.respawn_delay;
    let differ = first.min != first.max || profiles.iter().any(|bot| bot.respawn_delay != first);
    let widths = profiles.iter().map(|bot| bot.character.hitbox.radius * 2.0);
    let radii = profiles.iter().map(|bot| bot.free_radius);
    let apart = [radii.fold(0.0, f64::max), widths.fold(0.0, f64::max)];
    let reasons = [
        Some(LATER),
        differ.then_some(ONE_DELAY),
        (apart[0] > 0.0).then_some(NEAR),
    ];
    let mean = sum / all as f64;
    let wait = mean.max(AIMBEAST.spawn_slots.least);
    let late = wait - mean + round(bots.kinds.len()) / 2.0;
    (i32::try_from(all).ok() == Some(bots.count)).then(|| Tie {
        counts,
        run: profiles.iter().map(|bot| runs(bot)).collect(),
        paces: profiles.iter().map(|bot| pace(bot, late)).collect(),
        bodies: profiles
            .iter()
            .map(|bot| &bot.character.hitbox)
            .map(|hitbox| [hitbox.radius, half_body(hitbox)])
            .collect(),
        wait,
        apart,
        reasons: reasons.into_iter().flatten().collect(),
    })
}

/// Returns how many seconds the event needs for the whole list of some kinds, each with an entry for nobody.
fn round(kinds: usize) -> f64 {
    2.0 * kinds as f64 * AIMBEAST.spawn_slots.step
}

/// Returns the speed that a bot has some time after it set off, if it only runs at the player and nothing pulls it down.
fn pace(bot: &Bot, time: f64) -> f64 {
    let movement = &bot.character.movement;
    if runs(bot) && movement.gravity == 0.0 && movement.flight.is_none() {
        (movement.acceleration * movement.air_control * time).min(movement.speed)
    } else {
        0.0
    }
}

/// Tells whether a bot only ever goes ahead.
fn runs(bot: &Bot) -> bool {
    let mut patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    let goes = |pattern: &Pattern| pattern.forward.is_some() && pattern.sideways.is_none();
    !bot.patterns.is_empty() && patterns.all(goes)
}

/// Tells whether anything moves a player who cannot walk.
fn is_moved(player: &Player, map: &Map) -> bool {
    let fate = map
        .player_spawns
        .first()
        .and_then(|spawn| Fate::of_player(&player.character, spawn, map, &Obstacles::of(map)));
    let moves = |index: &usize| !matches!(map.zones[*index].effect, Effect::Hurt(_));
    player.possession.is_some() || fate.is_some_and(|fate| fate.touched.keys().any(moves))
}

/// Tells whether a point is in a zone of the map.
fn is_in(point: Point, map: &Map) -> bool {
    let is_around = |zone: &Zone| {
        let way = zone.rotation.inverse().apply(point - zone.position);
        let mut sides = way.axes().into_iter().zip(zone.size.axes());
        sides.all(|(part, size)| part.abs() <= size / 2.0)
    };
    map.zones.iter().any(is_around)
}

/// Returns the points of a group, or some of them if there are too many for a teleporter.
fn some_of(points: &Points, group: i32) -> Vec<Spawn> {
    let own = points.groups.iter().zip(&points.all);
    let own: Vec<_> = own.filter(|(number, _)| **number == group).collect();
    let step = own.len().div_ceil(AIMBEAST.spawn_sides.most_points).max(1);
    own.iter().step_by(step).map(|(_, spawn)| **spawn).collect()
}

/// Returns the middle of some points.
fn middle(points: &[Spawn]) -> Point {
    let places = points.iter().map(|spawn| spawn.position);
    places.fold(Point::default(), |sum, it| sum + it) * (1.0 / points.len().max(1) as f64)
}

/// Lets places take points of their kinds, one after the other, that are at least so far apart from those of all other places.
fn deal(ends: &[Vec<Spawn>], slots: &[usize], apart: f64) -> Vec<Vec<Spawn>> {
    let mut shares: Vec<Vec<Spawn>> = vec![Vec::new(); slots.len()];
    let most = ends.iter().map(Vec::len).max().unwrap_or_default();
    for _ in 0..most {
        for (slot, kind) in slots.iter().enumerate() {
            let is_free = |end: &&Spawn| {
                let mut taken = shares.iter().enumerate();
                taken.all(|(other, share)| {
                    let near = if other == slot { 0.0 } else { apart };
                    let mut ways = share.iter().map(|it| (it.position - end.position).length());
                    ways.all(|way| way > 0.0 && way >= near)
                })
            };
            let next = ends[*kind].iter().find(is_free).copied();
            shares[slot].extend(next);
        }
    }
    shares
}

/// Returns the launch pad right before a bot with a radius that appears at a place and runs at the player on the level, which gives it a speed on top of the one that it has gained until there.
fn start(place: Point, player: Point, radius: f64, pace: f64) -> TrackPad {
    let thickness = AIMBEAST.path_gates.thickness;
    let way = player - place;
    let ahead = Point::new(way.x, way.y, 0.0).unit();
    let yaw = ahead.y.arctangent_over(ahead.x).to_degrees();
    TrackPad {
        middle: place + ahead * (radius + AIMBEAST.spawn_slots.gap + thickness / 2.0),
        rotation: Rotation::from_degrees(0.0, 0.0, yaw),
        size: Point::new(thickness, 2.0 * radius, 2.0 * radius),
        speed: ahead * pace,
    }
}

impl Tie {
    /// Returns the scenario without what the places do now.
    pub fn free(&self, scenario: &Scenario) -> Scenario {
        let mut scenario = scenario.clone();
        let bots = &mut scenario.bots;
        bots.caveats.extend(&self.reasons);
        let kinds = bots.value.kinds.iter_mut();
        for bot in kinds.filter_map(|kind| kind.profile.as_mut()) {
            let bot = &mut bot.value;
            (bot.respawn_delay, bot.free_radius, bot.free_box) = (Range::default(), 0.0, None);
        }
        scenario
    }

    /// Lets the bots appear in teleporters high above a map that lead to their points, and returns these. Each kind gets a number of its own for that, and the last one is that of the place where the player stands.
    ///
    /// For the first 0.15 s of its life, a bot goes to where it appeared on the level (docs/app.md). So the teleporter of one that runs at the player is above the player, and that of any other kind is above the middle of its points.
    ///
    /// Launch pads right before the points of those that run at the player give them the speed that they would already have if they had not waited longer than in the source.
    pub fn hide(
        &self,
        points: &mut Points,
        groups: &mut Vec<i32>,
        (map, player): (&Map, Spawn),
    ) -> (Vec<Portal>, Vec<TrackPad>) {
        let mut starts = Vec::new();
        let obstacles = Obstacles::of(map);
        let mut rooms = Rooms::new(map, player.position);
        let mut new = Points::default();
        let mut add = |spawn: Spawn, group: i32, half: f64| {
            new.all.push(spawn);
            new.places.push(spawn.position);
            new.groups.push(group);
            new.halves.push(half);
        };
        let ends: Vec<_> = groups.iter().map(|group| some_of(points, *group)).collect();
        let slots = self.counts.iter().enumerate();
        let slots: Vec<_> = slots
            .flat_map(|(kind, count)| std::iter::repeat_n(kind, *count))
            .collect();
        for (kind, share) in slots.iter().zip(self.share(&ends, &slots)) {
            let (group, own) = (*kind as i32 + 1, &ends[*kind]);
            let below = if self.run[*kind] {
                player.position
            } else {
                middle(own)
            };
            let (pace, body) = (self.paces[*kind], self.bodies[*kind]);
            if pace > 0.0 {
                let places = share.iter().filter_map(|spawn| {
                    let capsule = Capsule::upright(spawn.position, body);
                    let step = obstacles.free_step(&capsule, (&[], &[]), false)?;
                    Some(spawn.position + step)
                });
                starts.extend(places.map(|place| start(place, player.position, body[0], pace)));
            }
            let outs = share.into_iter().map(|spawn| rooms.leave(spawn)).collect();
            let spawn = Spawn {
                position: rooms.enter_above(below, outs),
                ..Spawn::default()
            };
            let halves = points.groups.iter().zip(&points.halves);
            let own = halves.filter(|(number, _)| **number == groups[*kind]);
            add(
                spawn,
                group,
                own.fold(0.0, |most, (_, half)| half.max(most)),
            );
        }
        *groups = (1..).take(self.counts.len()).collect();
        add(player, self.stop(), AIMBEAST.common_bodies.half_player);
        *points = new;
        (rooms.portals, starts)
    }

    /// Deals the points of each kind out to its places, so that two bots never appear at the same one. If one place gets none with a distance, the source could not keep that either, and then it takes any point. A kind with fewer
    /// points than places shares them.
    fn share(&self, ends: &[Vec<Spawn>], slots: &[usize]) -> Vec<Vec<Spawn>> {
        let mut shares = self.apart.iter().map(|apart| deal(ends, slots, *apart));
        let found = shares.find(|shares| shares.iter().all(|share| !share.is_empty()));
        found.unwrap_or_else(|| slots.iter().map(|kind| ends[*kind].clone()).collect())
    }

    /// Returns the number of the point where the player stands.
    fn stop(&self) -> i32 {
        self.counts.len() as i32 + 1
    }

    /// Returns how many bots the game has to look for, which is one more than there are places.
    pub fn number(&self) -> i32 {
        self.counts.iter().sum::<usize>() as i32 + 1
    }

    /// Returns the records of the spawner for bots with these names.
    pub fn records(&self, names: &[String]) -> Vec<NamedValue> {
        let mut list: Vec<_> = names.iter().zip(1..).collect();
        list.sort_by_key(|(_, group)| !self.run[*group as usize - 1]);
        let list = list.into_iter();
        let list: Vec<_> = list
            .flat_map(|(name, group)| [(name, self.stop()), (name, group)])
            .collect();
        let bots = list.iter().map(|(name, _)| FString::new(name)).collect();
        let groups = list.iter().map(|(_, group)| *group).collect();
        vec![
            ("Bots", Value::Strs(bots)),
            ("BotNumber", Value::Int(0)),
            ("BotsWeight", Value::Floats(vec![1.0; list.len()])),
            ("BotsGroups", Value::Ints(groups)),
            ("SpawnInOrderBots?", Value::Bool(true)),
            ("CycleBotProfiles?", Value::Bool(false)),
            ("Cycle Bot Profiles Only with Events?", Value::Bool(true)),
            ("CustomSpawnDelay?", Value::Bool(false)),
            ("DisableSpawnOverlapProtection?", Value::Bool(false)),
            ("SpawnOverlapProtectionDurationType", text("BOT LIFETIME")),
            ("SpawnOverlapProtectionTime", number(self.wait)),
            ("SpawnOverlapProtectionRadius", number(0.0)),
            (
                "SpawnOverlapProtectionRefreshBeforeSpawning?",
                Value::Bool(false),
            ),
        ]
    }

    /// Tells somebody who goes on with the new scenario how its bots come back.
    pub fn note(&self) -> Note {
        let (kinds, wait) = (self.counts.len(), self.wait);
        let step = AIMBEAST.spawn_slots.step;
        Note {
            key: "kind-per-place",
            chapter: Chapter::Spawning,
            title: "Each kind of bot always comes back to its own place".to_owned(),
            summary: "Hidden spawn points and an event let a bot that you kill come back as the same kind, as in the original.".to_owned(),
            before: vec![format!(
                "There are {kinds} kinds of bots, and each has places of its own. Whoever dies comes back there as the same kind."
            )],
            after: vec![
                "Aimbeast has a single list for all bots and does not know which one has died. So each place has a spawn point of its own in a hidden teleporter, high above everything else, which leads to the points of its kind.".to_owned(),
                format!("SpawnOverlapProtectionDurationType is BOT LIFETIME, so such a point is closed as long as its bot lives, and for the SpawnOverlapProtectionTime of {wait:.2} s after that."),
                format!("An event with a timer of {step} s (CYCLE BOTS, FORWARD) goes through the list of the bots all the time. A bot appears once the list is at a kind whose point is open."),
                "Between two kinds, the list has an entry whose only spawn point is where the player stands. Nobody can appear there. It keeps the spawner from going back to the point of another kind.".to_owned(),
                format!("Another event with a timer sets the number of bots to {} (UPDATE BOT AMOUNT), one more than there are, so the spawner never stops looking. That one never appears. BotNumber itself is 0, so that a run begins {} s later and the teleporters are open by then.", self.number(), AIMBEAST.spawn_sides.opens),
            ],
            differences: vec![format!(
                "A bot comes back {wait:.2} to {:.2} s after its death, and the first ones of a run appear one after the other.",
                wait + round(kinds)
            )],
            changes: vec![
                "The list of the bots with its groups, the spawn points, the teleporters above the map, the event and the settings for spawns only work together.".to_owned(),
                "To change what a bot does, change its .bot file. That is safe.".to_owned(),
                "The player must not be able to walk, or bots could appear where the player was.".to_owned(),
            ],
        }
    }
}
