//! Decides what becomes of the pushes that bots give each other, which Aimbeast does
//! not have.
//!
//! Near the floor and the ceiling, a jetpack can replace them. It starts at once if
//! there is less room than one setting below the bot, and stops if there is less than
//! another one above it.

use crate::games::aimbeast::map::Room;
use crate::games::aimbeast::movement::used_jetpack;
use crate::games::aimbeast::parts::{NamedValue, number};
use crate::model::map::{Map, Obstacles};
use crate::model::profiles::{Movement, Push};
use crate::model::space::Point;
use crate::model::{BotKind, Scenario};

/// Reason for a bot whose pushes keep others at their height, if nothing replaces them.
const NO_PUSHES: &str =
    "it pushes other bots up or down, and without that some of them do not stay at their height";

/// Reason for a bot that pushes others to the side.
const NO_SIDE_PUSHES: &str = "it pushes other bots to the side, which no Aimbeast bot does";

/// Reason for a bot whose jetpack does the work of the pushes.
const BY_JETPACK: &str = "its jetpack keeps it off the floor and the ceiling instead of the pushes of other bots, so it moves a bit differently there";

/// What the pushes of all bots mean for one that is kept.
pub(super) struct Effect {
    /// Records for what its jetpack does instead.
    pub records: Vec<NamedValue>,
    /// What is lost or differs.
    pub reasons: Vec<&'static str>,
}

/// The zone in which a bot pushes another one.
struct Zone {
    /// Its height, from the floor up or from the ceiling down.
    height: f64,
    /// How strong the pushes are, whatever their direction is.
    acceleration: f64,
}

/// The bots of a scenario that push each other, and their map.
pub(super) struct Pushes<'a> {
    /// All bots.
    kinds: &'a [BotKind],
    /// The map, if it is known.
    map: Option<&'a Map>,
    /// What stops characters in the map. It is left empty if no bot pushes others.
    obstacles: Obstacles,
}

impl<'a> Pushes<'a> {
    /// Takes the bots and the map of a scenario.
    pub fn new(model: &'a Scenario) -> Self {
        let kinds = &model.bots.value.kinds;
        let map = model.geometry.as_ref().map(|map| &map.value);
        let is_needed = kinds.iter().any(|kind| !pushes(kind).is_empty());
        let obstacles = map.filter(|_| is_needed).map(Map::obstacles);
        Self {
            kinds,
            map,
            obstacles: obstacles.unwrap_or_default(),
        }
    }

    /// Returns what all pushes mean for one of the bots that are kept.
    pub fn effect(&self, bot: &BotKind, kept: &[&BotKind]) -> Effect {
        let mut reasons: Vec<_> = self.losses(bot, kept).collect();
        let clearances = [1.0, -1.0].map(|way| self.clearance(bot, way));
        if clearances == [0.0; 2] {
            return Effect {
                records: Vec::new(),
                reasons,
            };
        }
        reasons.push(BY_JETPACK);
        let [floor, ceiling] = clearances.map(number);
        Effect {
            records: vec![
                ("JetpackMinFloorClearance", floor),
                ("JetpackMinCeilingClearance", ceiling),
            ],
            reasons,
        }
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

    /// Returns how close to the floor the jetpack of a bot must start, or how close to the
    /// ceiling it must stop if the way is -1 and not 1. This lies in the geometric middle
    /// between the highest zone of the pushes in that way, and the zone in which the jetpack
    /// does as much work as all of them. In simulations, that comes closest to their heights
    /// and speeds together (docs/porting-followup.md, C-010).
    fn clearance(&self, target: &BotKind, way: f64) -> f64 {
        let bot = target.profile.as_ref();
        let Some(jetpack) = bot.and_then(|bot| used_jetpack(&bot.value)) else {
            return 0.0;
        };
        let pushers = self.kinds.iter().filter(|kind| kind.name != target.name);
        let zones = pushers.flat_map(|pusher| {
            let pushes = pushes(pusher).iter().filter(|push| push.up * way > 0.0);
            pushes.filter_map(|push| self.zone(pusher, push, target))
        });
        let zones: Vec<_> = zones.collect();
        let highest = zones.iter().map(|zone| zone.height).fold(0.0, f64::max);
        let work = zones.iter().map(|zone| zone.height * zone.acceleration);
        let work = work.fold(0.0, |sum, work| sum + work);
        highest.min((highest * work / jetpack.acceleration).sqrt())
    }

    /// Returns the zone from the floor below a bot, or from the ceiling above it, to the
    /// end of what a push reaches. There is none without a floor or a ceiling, or if the
    /// push ends before that. Each bot is taken to be where it appears, at the middle of
    /// its first area.
    fn zone(&self, pusher: &BotKind, push: &Push, target: &BotKind) -> Option<Zone> {
        let source = self.place(pusher)?.z;
        let Point { x, y, z } = self.place(target)?;
        let half = target.profile.as_ref()?.value.character.hitbox.height / 2.0;
        let room = Room::find(&self.obstacles.column(x, y), z, half)?;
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

    /// Returns the middle of the first area in which a bot appears.
    fn place(&self, bot: &BotKind) -> Option<Point> {
        let areas = self.map?.areas(&bot.name);
        areas.first().map(|area| area.position)
    }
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
