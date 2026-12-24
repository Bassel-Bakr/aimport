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

use crate::common::bodies::half_body;
use crate::common::lifts::Rhythm;
use crate::common::lifts::used_lift;
use crate::common::room::Room;
use crate::reaction::jetpack::Settings;
use crate::reaction::knockback;
use crate::reaction::replacement::Effect;
use crate::reaction::replacement::Fall;
use crate::reaction::replacement::Replacement;
use crate::reaction::replacement::clearance_records;
use crate::reaction::tuning::Wanted;
use contracts::Effort;
use contracts::model::BotKind;
use contracts::model::Scenario;
use contracts::model::map::Map;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Push;
use contracts::model::profiles::Range;
use contracts::trainer::Search;
use geometry::space::Point;
use physics::heights::pushed::Lift;
use physics::heights::pushed::Pushed;
use physics::heights::pushed::Zone;
use physics::obstacles::Obstacles;
use physics::pushing::Pushers;
use physics::walls::Room as Surroundings;
use simulation::zones::Fate;

/// Reason for a bot whose pushes keep others at their height, if nothing replaces them.
const NO_PUSHES: &str =
    "it pushes other bots up or down, and without that some of them do not stay at their height";

/// Reason for a bot that pushes others to the side.
const NO_SIDE_PUSHES: &str = "it pushes other bots to the side, which no Aimbeast bot does";

/// The bots of a scenario that push each other, and their map.
pub(crate) struct Pushes<'a> {
    /// The scenario.
    model: &'a Scenario,
    /// How long a search for better settings of a jetpack may take.
    effort: Effort,
    /// Returns how much of its time a bot is in the air.
    time_in_air: fn(&Bot) -> f64,
    /// All bots.
    kinds: &'a [BotKind],
    /// The map, if it is known.
    map: Option<&'a Map>,
    /// What stops characters in the map. It is left empty if no bot pushes others, turns around at walls or
    /// is thrown back by them.
    obstacles: Obstacles,
}

impl<'a> Pushes<'a> {
    /// Takes the bots and the map of a scenario, and how much of its time each bot is in the air.
    pub fn new(model: &'a Scenario, effort: Effort, time_in_air: fn(&Bot) -> f64) -> Self {
        let kinds = &model.bots.value.kinds;
        let map = model.geometry.as_ref().map(|map| &map.value);
        let turns = |kind: &BotKind| {
            let bot = kind.profile.as_ref();
            let mut patterns = bot.iter().flat_map(|bot| &bot.value.patterns);
            patterns.any(|pattern| pattern.value.walls.is_some())
        };
        let flies = |kind: &BotKind| {
            let bot = kind.profile.as_ref();
            bot.is_some_and(|bot| bot.value.character.movement.flight.is_some())
        };
        let bounces = |kind: &BotKind| movement(kind).is_some_and(|movement| movement.bounces);
        let is_needed = |kind: &BotKind| {
            turns(kind) || flies(kind) || bounces(kind) || !pushes(kind).is_empty()
        };
        let is_needed = kinds.iter().any(is_needed);
        let has_zones = |map: &Map| !map.zones.is_empty();
        let obstacles = map.filter(|map| is_needed || has_zones(map));
        let obstacles = obstacles.map(Obstacles::of);
        Self {
            model,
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
        let has_rooms = self.map.is_some() && self.effort != Effort::Quick;
        let is_lost = |push: &Push| {
            let has_direction = push.aside.mean() != 0.0;
            push.aside != Range::default() && !(has_rooms && has_direction)
        };
        let is_sideways = pushes(pusher).iter().any(is_lost);
        let moves = |kind: &&BotKind| movement(kind).is_some_and(|it| it.speed > 0.0);
        let is_moved = is_sideways && others().any(moves);
        [(falls, NO_PUSHES), (is_moved, NO_SIDE_PUSHES)]
            .into_iter()
            .filter_map(|(is_lost, reason)| is_lost.then_some(reason))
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
        };
        let keeps_fall =
            leaves_floor(bot, lift) || knockback::is_moved(bot, self.model, self.time_in_air);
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

    /// Returns the middle of the first area in which a bot appears.
    fn place(&self, bot: &BotKind) -> Option<Point> {
        let areas = self.map?.areas(&bot.name);
        areas.first().map(|area| area.position)
    }
}

/// Tells whether something else than the starts of its jetpack and the pushes of others lifts a bot:
/// its own pushes, or jumps besides a jetpack with a force.
fn leaves_floor(bot: &Bot, lift: Lift) -> bool {
    let jumps = matches!(lift, Lift::Jetpack(_)) && bot.character.movement.jump_speed > 0.0;
    bot.boost.is_some() || jumps
}

/// Returns how a bot pushes others.
fn pushes(kind: &BotKind) -> &[Push] {
    let bot = kind.profile.as_ref();
    bot.map_or(&[], |bot| &bot.value.pushes)
}

/// Returns how a bot moves, if that is known.
fn movement(kind: &BotKind) -> Option<&Movement> {
    let bot = kind.profile.as_ref();
    bot.map(|bot| &bot.value.character.movement)
}
