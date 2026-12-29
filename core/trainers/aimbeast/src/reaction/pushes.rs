//! Decides what becomes of the pushes that bots give each other, which Aimbeast does
//! not have.
//!
//! Near the floor and the ceiling, a jetpack can replace them. It starts at once if
//! there is less room than one setting below the bot, and stops if there is less than
//! another one above it. A formula gives both, and [`tuning`](super::tuning) then searches for better ones, and for
//! other settings of the jetpack and of the fall. A bot that jumps in the air again and again does that
//! at each start of a jetpack without force, so its jumps replace the pushes in the same way.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::bodies::half_body;
use crate::common::lifts::{Rhythm, used_lift};
use crate::common::room::Room;
use crate::reaction::jetpack::Settings;
use crate::reaction::knockback;
use crate::reaction::replacement::{Effect, Fall, Replacement, clearance_records};
use crate::reaction::tuning::Wanted;
use contracts::Effort;
use contracts::scenario::map::Map;
use contracts::scenario::profiles::{Bot, Movement, Push, Range};
use contracts::scenario::{BotKind, Scenario};
use contracts::trainer::Search;
use geometry::space::Point;
use physics::heights::pushed::{Braked, Lift, Pushed, Zone};
use physics::obstacles::Obstacles;
use physics::pushing::Pushers;
use physics::walls::Room as Surroundings;
use simulation::zones::Fate;

/// Reason for a bot whose pushes keep others at their height, if nothing replaces them.
const NO_PUSHES: &str =
    "it pushes other bots up or down, and without that some of them do not stay at their height";

/// Reason for a bot that pushes others to the side.
const NO_SIDE_PUSHES: &str = "it pushes other bots to the side, which no Aimbeast bot does";

/// Reason for a bot that pushes flying ones up or down, which nothing replaces (docs/porting-followup.md, C-099).
const NO_FLIGHT_PUSHES: &str =
    "it pushes flying bots up or down, which no Aimbeast bot does, so they are at other heights";

/// The bots of a scenario that push each other, and their map.
pub(crate) struct Pushes<'a> {
    /// The scenario.
    scenario: &'a Scenario,
    /// The scenario before the rules of its game were replaced that this one does not have.
    source: &'a Scenario,
    /// How long a search for better settings of a jetpack may take.
    effort: Effort,
    /// Returns how much of its time a bot is in the air.
    time_in_air: fn(&Bot) -> f64,
    /// All bots.
    kinds: &'a [BotKind],
    /// The map, if it is known.
    map: Option<&'a Map>,
    /// What stops characters in the map. It is left empty if no bot pushes others, keeps a distance, turns around at walls or
    /// is thrown back by them.
    obstacles: Obstacles,
}

impl<'a> Pushes<'a> {
    /// Takes the bots and the map of a scenario, the same scenario with all rules of its own game, and how much of its time each bot is in the air.
    pub fn new(
        [scenario, source]: [&'a Scenario; 2],
        effort: Effort,
        time_in_air: fn(&Bot) -> f64,
    ) -> Self {
        let kinds = &scenario.bots.value.kinds;
        let map = scenario.geometry.as_ref().map(|map| &map.value);
        let is_judged = |kind: &BotKind| {
            let bot = kind.profile.as_ref();
            let mut patterns = bot.iter().flat_map(|bot| &bot.value.patterns);
            patterns
                .any(|pattern| pattern.value.walls.is_some() || pattern.value.distance.is_some())
        };
        let flies = |kind: &BotKind| {
            let bot = kind.profile.as_ref();
            bot.is_some_and(|bot| bot.value.character.movement.flight.is_some())
        };
        let bounces = |kind: &BotKind| movement(kind).is_some_and(|movement| movement.bounces);
        let is_needed = |kind: &BotKind| {
            is_judged(kind) || flies(kind) || bounces(kind) || !pushes(kind).is_empty()
        };
        let is_needed = kinds.iter().any(is_needed);
        let has_zones = |map: &Map| !map.zones.is_empty();
        let obstacles = map.filter(|map| is_needed || has_zones(map));
        let obstacles = obstacles.map(Obstacles::of);
        Self {
            scenario,
            source,
            effort,
            time_in_air,
            kinds,
            map,
            obstacles: obstacles.unwrap_or_default(),
        }
    }

    /// Returns what all pushes mean for one of the bots that are kept.
    pub fn effect(&self, bot: &BotKind, kept: &[&BotKind]) -> Effect {
        let jetpack = self.jetpack(bot).map(Replacement::effect);
        let Effect { records, reasons } = jetpack.unwrap_or_default();
        Effect {
            records,
            reasons: self.losses(bot, kept).chain(reasons).collect(),
        }
    }

    /// Returns the search for better settings of a bot's jetpack, if there is one.
    pub fn search(&self, bot: &BotKind) -> Option<Search> {
        Some(self.jetpack(bot)?.wanted?.search())
    }

    /// Returns the reasons for a bot whose pushes are lost for any of the kept bots.
    pub fn losses(
        &self,
        pusher: &BotKind,
        kept: &[&BotKind],
    ) -> impl Iterator<Item = &'static str> + use<> {
        let others = || kept.iter().filter(|kind| kind.name != pusher.name);
        let falls = others().any(|other| self.loses_height(pusher, other));
        let is_vertical = pushes(pusher).iter().any(|push| push.up != 0.0);
        let flies = |kind: &&BotKind| movement(kind).is_some_and(|it| it.flight.is_some());
        let is_lost = |push: &Push| push.aside != Range::default() && !self.is_imitated(push);
        let is_sideways = pushes(pusher).iter().any(is_lost);
        let is_moved = is_sideways && others().any(|other| moves(other));
        let found = [
            (falls, NO_PUSHES),
            (is_vertical && others().any(flies), NO_FLIGHT_PUSHES),
            (is_moved, NO_SIDE_PUSHES),
        ];
        let found = found.into_iter();
        found.filter_map(|(is_lost, reason)| is_lost.then_some(reason))
    }

    /// Returns those of the kept bots whose look for walls is chosen so that they move about like with the
    /// pushes to the side that a bot gives them.
    pub fn pushed_aside<'b>(&self, pusher: &BotKind, kept: &[&'b BotKind]) -> Vec<&'b BotKind> {
        let is_imitated = pushes(pusher).iter().any(|push| self.is_imitated(push));
        let others = kept.iter().copied();
        let pushed = others.filter(|other| other.name != pusher.name && moves(other));
        pushed.filter(|_| is_imitated).collect()
    }

    /// Tells whether a look for walls is chosen for a push to the side.
    fn is_imitated(&self, push: &Push) -> bool {
        let has_rooms = self.map.is_some() && self.effort != Effort::Quick;
        has_rooms && push.aside.mean() != 0.0
    }

    /// Tells whether nothing replaces the pushes up or down that a bot gives one that
    /// falls.
    fn loses_height(&self, pusher: &BotKind, target: &BotKind) -> bool {
        let falls = movement(target).is_some_and(|movement| !movement.floats());
        let is_lifted = self.is_lifted(target);
        let mut vertical = pushes(pusher).iter().filter(|push| push.up != 0.0);
        falls && vertical.any(|push| !is_lifted || self.zone(pusher, push, target).is_none())
    }

    /// Tells whether a bot has something that can do the work of pushes. Jumps only can between a floor
    /// and a ceiling.
    fn is_lifted(&self, target: &BotKind) -> bool {
        let bot = target.profile.as_ref();
        let is_closed = |room: Room| room.ground.is_some() && room.ceiling.is_some();
        match bot.and_then(|bot| used_lift(&bot.value)) {
            Some((Lift::Jetpack(_), _)) => true,
            Some((Lift::Jumps { .. }, _)) => self.room(target).is_some_and(is_closed),
            None => false,
        }
    }

    /// Returns what the jetpack of a bot does instead of the pushes, if any reach the bot. It starts
    /// close to the floor, and stops close to the ceiling. Without a [`Fall`] to compare, both
    /// distances are the [`Zone::middle`], and nothing is tuned.
    fn jetpack(&self, target: &BotKind) -> Option<Replacement> {
        let bot = &target.profile.as_ref()?.value;
        let (lift, jumps) = used_lift(bot)?;
        let zones = [1.0, -1.0].map(|way| self.joined_zone(target, way));
        let room = self.room(target)?;
        if zones.iter().all(|zone| zone.height <= 0.0) {
            return None;
        }
        let movement = &bot.character.movement;
        let Some(fall) = Fall::new(movement, lift, jumps.share(), room) else {
            let Lift::Jetpack(jetpack) = lift else {
                return None;
            };
            return Some(Replacement {
                lift,
                clearances: clearance_records(
                    lift,
                    zones.map(|zone| zone.middle(jetpack.acceleration)),
                ),
                wanted: None,
                keeps_fall: true,
            });
        };
        let clearances = match lift {
            Lift::Jetpack(_) => [fall.floor(zones), fall.ceiling(zones[1])],
            Lift::Jumps { speed, .. } => {
                let left = Zone::left(zones, fall.room);
                [fall.floor(left), fall.skipped(speed, left[1])]
            }
        };
        let pushed = Pushed {
            bot,
            lift,
            gravity: fall.gravity,
            room: fall.room,
            start: self.place(target)?.z - room.ground?,
            zones,
            braked: self.braked(target),
        };
        let keeps_fall =
            leaves_floor(bot, lift) || knockback::is_moved(bot, self.scenario, self.time_in_air);
        let formula = Settings::new(&pushed, Rhythm::new(jumps), clearances);
        Some(Replacement {
            lift,
            clearances: clearance_records(lift, clearances),
            wanted: Wanted::new(&pushed, formula, keeps_fall, self.effort),
            keeps_fall,
        })
    }

    /// Returns the zone of all pushes that a bot gets, upwards if the way is 1 and downwards if
    /// it is -1.
    fn joined_zone(&self, target: &BotKind, way: f64) -> Zone {
        let pushers = self.kinds.iter().filter(|kind| kind.name != target.name);
        let zones = pushers.flat_map(|pusher| {
            let pushes = pushes(pusher).iter().filter(|push| push.up * way > 0.0);
            pushes.filter_map(|push| self.zone(pusher, push, target))
        });
        Zone::join(&zones.collect::<Vec<_>>())
    }

    /// Returns the zone from the floor below a bot, or from the ceiling above it, to the
    /// end of what a push reaches. There is none without a floor or a ceiling, or if the
    /// push ends before that. Each bot is taken to be where it appears, at the middle of
    /// its first area.
    fn zone(&self, pusher: &BotKind, push: &Push, target: &BotKind) -> Option<Zone> {
        let source = self.place(pusher)?.z;
        let room = self.room(target)?;
        let height = if push.up > 0.0 {
            source + push.reach - room.ground?
        } else {
            room.ceiling? - (source - push.reach)
        };
        (height > 0.0).then(|| Zone {
            height,
            acceleration: push.up.abs(),
        })
    }

    /// Returns the free heights around a bot where it appears.
    fn room(&self, target: &BotKind) -> Option<Room> {
        let half = target.profile.as_ref()?.value.character.hitbox.height / 2.0;
        Room::around(&self.obstacles, self.place(target)?, half)
    }

    /// Returns the least free height between a floor and a ceiling for a bot in all of its places.
    pub fn free_height(&self, target: &BotKind) -> Option<f64> {
        let half = half_body(&target.profile.as_ref()?.value.character.hitbox);
        let areas = self.map?.areas(&target.name).iter();
        let heights = areas.filter_map(|area| {
            let room = Room::around(&self.obstacles, area.position, half)?;
            Some(room.ceiling? - room.ground? - 2.0 * half)
        });
        heights
            .filter(|height| *height > 0.0)
            .min_by(f64::total_cmp)
    }

    /// Tells whether a bot always has a flat floor below it and a flat ceiling above it, with nothing but walls between them.
    pub fn is_flat(&self, target: &BotKind) -> bool {
        let Some((bot, map)) = target.profile.as_ref().zip(self.map) else {
            return false;
        };
        let half = half_body(&bot.value.character.hitbox);
        let areas = map.areas(&target.name);
        let margin = AIMBEAST.flight_floors.margin;
        let is_level = |place: Point| {
            let room = Room::around(&self.obstacles, place, half);
            let ends = room.and_then(|room| Some([room.ground? + margin, room.ceiling? - margin]));
            ends.is_some_and(|ends| self.obstacles.is_level(ends))
        };
        !areas.is_empty() && areas.iter().all(|area| is_level(area.position))
    }

    /// Returns the room of a bot with those that push it, if the map is known.
    pub fn surroundings(&self, bot: &str) -> Option<Surroundings<'_>> {
        let map = self.map?;
        Some(Surroundings {
            map,
            obstacles: &self.obstacles,
            pushers: Pushers::of(bot, self.kinds, map, &self.obstacles),
        })
    }

    /// Returns what the zones of the map do to a bot, if there are any.
    pub fn fate(&self, kind: &BotKind) -> Option<Fate> {
        let bot = &kind.profile.as_ref()?.value;
        Fate::of_bot(&kind.name, bot, self.map?, &self.obstacles)
    }

    /// Returns how a bot moves in its own game, if something brakes it there once its whole speed is too high (docs/porting-followup.md, C-103).
    fn braked(&self, bot: &BotKind) -> Option<Braked<'_>> {
        let mut kinds = self.source.bots.value.kinds.iter();
        let bot = &kinds
            .find(|kind| kind.name == bot.name)?
            .profile
            .as_ref()?
            .value;
        let movement = &bot.character.movement;
        Some(Braked {
            drag: movement.drag?,
            movement,
            lift: used_lift(bot)?.0,
        })
    }

    /// Returns the middle of the first area in which a bot appears.
    fn place(&self, bot: &BotKind) -> Option<Point> {
        let areas = self.map?.areas(&bot.name);
        areas.first().map(|area| area.position)
    }
}

/// Tells whether something else than the starts of its jetpack and the pushes of others lifts a bot:
/// its own pushes, or jumps besides a jetpack with a force.
fn leaves_floor(bot: &Bot, lift: Lift) -> bool {
    let jumps = matches!(lift, Lift::Jetpack(_)) && bot.character.movement.jump_speed.max > 0.0;
    bot.boost.is_some() || jumps
}

/// Returns how a bot pushes others.
fn pushes(kind: &BotKind) -> &[Push] {
    let bot = kind.profile.as_ref();
    bot.map_or(&[], |bot| &bot.value.pushes)
}

/// Tells whether a bot has a speed to a side, ahead or back.
fn moves(kind: &BotKind) -> bool {
    movement(kind).is_some_and(|movement| movement.speed > 0.0)
}

/// Returns how a bot moves, if that is known.
fn movement(kind: &BotKind) -> Option<&Movement> {
    let bot = kind.profile.as_ref();
    bot.map(|bot| &bot.value.character.movement)
}
