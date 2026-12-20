//! Decides what becomes of the pushes that bots give each other, which Aimbeast does
//! not have.
//!
//! Near the floor and the ceiling, a jetpack can replace them. It starts at once if
//! there is less room than one setting below the bot, and stops if there is less than
//! another one above it. A formula gives both, and [`tuning`] then searches for better ones, and for
//! other settings of the jetpack and of the fall.

use super::knockback;
use super::tuning::{Settings, Wanted};
use crate::convert::Effort;
use crate::games::Search;
use crate::games::aimbeast::map::Room;
use crate::games::aimbeast::movement::{GRAVITY, Rhythm, used_jetpack};
use crate::games::aimbeast::parts::{NamedValue, number};
use crate::heights::pushed::{Pushed, Zone};
use crate::model::map::{Map, Obstacles};
use crate::model::profiles::{Bot, Jetpack, Movement, Push};
use crate::model::space::Point;
use crate::model::{BotKind, Scenario};

/// Reason for a bot whose pushes keep others at their height, if nothing replaces them.
const NO_PUSHES: &str =
    "it pushes other bots up or down, and without that some of them do not stay at their height";

/// Reason for a bot that pushes others to the side.
const NO_SIDE_PUSHES: &str = "it pushes other bots to the side, which no Aimbeast bot does";

/// Reason for a bot whose jetpack does the work of the pushes.
const BY_JETPACK: &str = "its jetpack keeps it off the floor and the ceiling instead of the pushes of other bots, so it moves a bit differently there";

/// Reason for a bot whose fall changes, too, so that it moves more like with the pushes.
const OTHER_FALL: &str = "its gravity and the highest speed of its fall are chosen so that it moves like with those pushes";

/// What the pushes of all bots mean for one that is kept.
#[derive(Default)]
pub(super) struct Effect {
    /// Records for what its jetpack does instead.
    pub records: Vec<NamedValue>,
    /// What is lost or differs.
    pub reasons: Vec<&'static str>,
}

impl Effect {
    /// Takes the records of a jetpack that does the work of the pushes.
    fn by_jetpack(records: Vec<NamedValue>) -> Self {
        Self {
            records,
            reasons: vec![BY_JETPACK],
        }
    }
}

/// What a jetpack needs to do the work of the pushes.
struct Replacement {
    /// How far from the floor it starts, and how far from the ceiling it stops.
    clearances: [f64; 2],
    /// Better settings than those of the bot with these clearances, which have to be searched for.
    wanted: Option<Wanted>,
    /// Whether the fall stays as it is, because something else depends on it.
    keeps_fall: bool,
}

impl Replacement {
    /// Returns what the jetpack does, with better settings if there are any.
    fn effect(self) -> Effect {
        let Some(settings) = self.wanted.and_then(|wanted| wanted.find()) else {
            return Effect::by_jetpack(clearance_records(self.clearances));
        };
        let mut effect = Effect::by_jetpack(settings.jetpack_records());
        if !self.keeps_fall {
            effect.records.extend(settings.fall_records());
            effect.reasons.push(OTHER_FALL);
        }
        effect
    }
}

/// How far the jetpack starts from [`Zone::middle`] towards the place where a falling bot turns around
/// as with the pushes. In simulations, going all the way is worse, and so is half of it
/// (docs/porting-followup.md, C-010).
const CORRECTION: f64 = 0.75;

impl Zone {
    /// Joins zones into the highest one of them, in which the pushes do the work of all.
    fn join(zones: &[Self]) -> Self {
        let height = zones.iter().map(|zone| zone.height).fold(0.0, f64::max);
        let parts = zones
            .iter()
            .map(|zone| zone.height / height * zone.acceleration);
        Self {
            height,
            acceleration: parts.fold(0.0, |sum, part| sum + part),
        }
    }

    /// Returns the geometric middle between the zone and the one in which a jetpack does as much
    /// work as the pushes, but no more than the zone.
    fn middle(self, thrust: f64) -> f64 {
        self.height * (self.acceleration / thrust).sqrt().min(1.0)
    }
}

/// What moves a bot up and down between a floor and a ceiling, if its jetpack is strong enough to
/// lift it.
struct Fall {
    /// Height from the floor to the ceiling.
    room: f64,
    /// Acceleration of its fall.
    gravity: f64,
    /// Highest speed of its fall, if it is limited.
    speed: Option<f64>,
    /// Acceleration of its jetpack upwards while it is on.
    thrust: f64,
    /// Mean acceleration of its jetpack over the time that it is on and off.
    lift: f64,
}

impl Fall {
    /// Takes a bot with its jetpack, the share of time in which that is on, and its room.
    fn new(movement: &Movement, jetpack: Jetpack, share: f64, room: Room) -> Option<Self> {
        let room = room.ceiling? - room.ground?;
        let gravity = movement.gravity * GRAVITY;
        let thrust = jetpack.acceleration;
        let turns = !movement.floats() && (0.0..thrust).contains(&gravity);
        turns.then_some(Self {
            room,
            gravity,
            speed: movement.fall_speed,
            thrust,
            lift: share * thrust,
        })
    }

    /// Returns how close to the floor the jetpack must start. A bot that falls from the middle
    /// between both zones then turns around at the same height as with the pushes, or at the
    /// floor. It goes only a part of the way there, the [`CORRECTION`], and never below
    /// [`Zone::middle`].
    fn floor(&self, [below, above]: [Zone; 2]) -> f64 {
        let braking = below.acceleration + self.lift - self.gravity;
        let depth = if braking > 0.0 {
            let energy = self.energy(self.room - below.height - above.height);
            below.height.min(energy / braking)
        } else {
            below.height
        };
        let turn = below.height + depth * (braking / (self.thrust - self.gravity) - 1.0);
        let middle = below.middle(self.thrust);
        (middle + CORRECTION * (turn - middle).max(0.0)).min(self.room)
    }

    /// Returns half of the squared speed of a bot that falls through half of a gap.
    fn energy(&self, gap: f64) -> f64 {
        let energy = self.gravity * gap.max(0.0) / 2.0;
        let highest = self.speed.map(|speed| speed * speed / 2.0);
        highest.map_or(energy, |highest| energy.min(highest))
    }

    /// Returns how close to the ceiling the jetpack must stop. Gravity then does the work of all
    /// that brings the bot down in the zone of the pushes, if it is strong enough.
    fn ceiling(&self, above: Zone) -> f64 {
        let braking = above.acceleration + self.gravity - self.lift;
        above.height * (braking / self.gravity).clamp(0.0, 1.0)
    }
}

/// The bots of a scenario that push each other, and their map.
pub(super) struct Pushes<'a> {
    /// The scenario.
    model: &'a Scenario,
    /// How long a search for better settings of a jetpack may take.
    effort: Effort,
    /// All bots.
    kinds: &'a [BotKind],
    /// The map, if it is known.
    map: Option<&'a Map>,
    /// What stops characters in the map. It is left empty if no bot pushes others.
    obstacles: Obstacles,
}

impl<'a> Pushes<'a> {
    /// Takes the bots and the map of a scenario.
    pub fn new(model: &'a Scenario, effort: Effort) -> Self {
        let kinds = &model.bots.value.kinds;
        let map = model.geometry.as_ref().map(|map| &map.value);
        let is_needed = kinds.iter().any(|kind| !pushes(kind).is_empty());
        let obstacles = map.filter(|_| is_needed).map(Map::obstacles);
        Self {
            model,
            effort,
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
        let is_sideways = pushes(pusher).iter().any(|push| push.sideways);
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
        let has_jetpack = target
            .profile
            .as_ref()
            .is_some_and(|bot| used_jetpack(&bot.value).is_some());
        let mut vertical = pushes(pusher).iter().filter(|push| push.up != 0.0);
        falls && vertical.any(|push| !has_jetpack || self.zone(pusher, push, target).is_none())
    }

    /// Returns what the jetpack of a bot does instead of the pushes, if any reach the bot. It starts
    /// close to the floor, and stops close to the ceiling. Without a [`Fall`] to compare, both
    /// distances are the [`Zone::middle`], and nothing is tuned.
    fn jetpack(&self, target: &BotKind) -> Option<Replacement> {
        let bot = &target.profile.as_ref()?.value;
        let (jetpack, jumps) = used_jetpack(bot)?;
        let zones = [1.0, -1.0].map(|way| self.joined_zone(target, way));
        let room = self.room(target)?;
        if zones.iter().all(|zone| zone.height <= 0.0) {
            return None;
        }
        let movement = &bot.character.movement;
        let Some(fall) = Fall::new(movement, jetpack, jumps.share(), room) else {
            return Some(Replacement {
                clearances: zones.map(|zone| zone.middle(jetpack.acceleration)),
                wanted: None,
                keeps_fall: true,
            });
        };
        let clearances = [fall.floor(zones), fall.ceiling(zones[1])];
        let pushed = Pushed {
            bot,
            jetpack,
            gravity: fall.gravity,
            room: fall.room,
            start: self.place(target)?.z - room.ground?,
            zones,
        };
        let keeps_fall = leaves_floor(bot) || knockback::is_moved(bot, self.model);
        let formula = Settings::new(&pushed, Rhythm::new(jumps), clearances);
        Some(Replacement {
            clearances,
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
        let Point { x, y, z } = self.place(target)?;
        let half = target.profile.as_ref()?.value.character.hitbox.height / 2.0;
        Room::find(&self.obstacles.column(x, y), z, half)
    }

    /// Returns the middle of the first area in which a bot appears.
    fn place(&self, bot: &BotKind) -> Option<Point> {
        let areas = self.map?.areas(&bot.name);
        areas.first().map(|area| area.position)
    }
}

/// Returns the records for how close to the floor a jetpack starts, and how close to the ceiling it
/// stops.
fn clearance_records([floor, ceiling]: [f64; 2]) -> Vec<NamedValue> {
    vec![
        ("JetpackMinFloorClearance", number(floor)),
        ("JetpackMinCeilingClearance", number(ceiling)),
    ]
}

/// Tells whether something else than its jetpack and the pushes of others lifts a bot: its jumps or
/// its own pushes.
fn leaves_floor(bot: &Bot) -> bool {
    bot.boost.is_some() || bot.character.movement.jump_speed > 0.0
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
