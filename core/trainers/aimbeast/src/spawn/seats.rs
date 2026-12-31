//! Lets the bot of each place appear exactly once, if it either never dies or has a single life (docs/porting-followup.md, C-125).
//!
//! The game has one list for all bots and no lives. So the list has an entry for each place, with spawn points of its own, and goes on by one with each bot that appears. After that, new bots only come once fewer are there than those that never die, so
//! nobody ever comes back.

#[cfg(test)]
mod tests;

use crate::file::format::{FString, Value};
use crate::file::parts::NamedValue;
use crate::spawn::points::Points;
use crate::spawn::shares::Offer;
use crate::spawn::twins::is_certain;
use contracts::report::{Chapter, Note};
use contracts::scenario::map::{Effect, Map};
use contracts::scenario::profiles::{Bot, Range};
use contracts::scenario::{BotKind, Bots, Order, Scenario, Sourced};
use geometry::space::Point;

/// Reason for places that choose among fewer points than in the source.
const SHARES: &str = "each place for a bot has a fixed part of the spawn points, instead of choosing among all that are free";

/// Reason for bots of which two may appear at the same point.
const SHARED: &str = "there are fewer spawn points than bots, so two of them share one";

/// Reason for a bot that is inside another one all the time.
const TWINS: &str = "a bot that has no spawn point of its own is left out, because it would always be inside another one of its kind and move like that";

/// The places of bots that never come back.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Seats {
    /// The number of the kind of bot at each place that is kept.
    pub kinds: Vec<usize>,
    /// How many of these bots never die.
    pub staying: usize,
    /// The places of the source whose bots are left out, because each would always be inside another one.
    pub twins: Vec<usize>,
    /// Distances in centimetres that the points of a place keep from those of the others: as far as in the source, or without touching if there are too few points for that.
    apart: [f64; 2],
}

/// Returns the places of a scenario in which each one always has the same bot, if some of these have a single life and all others never die. The scenario comes with the one that was read. Something else may say that a bot that is not invincible never dies either, as long as nothing in the map hurts it.
pub(crate) fn seat(
    [scenario, source]: [&Scenario; 2],
    survives: impl Fn(&Bot) -> bool,
) -> Option<Seats> {
    let bots = &scenario.bots.value;
    let player = &scenario.player.as_ref()?.value;
    let map = &scenario.geometry.as_ref()?.value;
    let lives = &scenario.bot_lives.value;
    let profiles = bots.kinds.iter().map(|kind| kind.profile.as_ref());
    let profiles: Vec<&Bot> = profiles
        .map(|bot| bot.map(|bot| &bot.value))
        .collect::<Option<_>>()?;
    let is_led = map.spawn_groups.iter().any(|group| group.path.is_some());
    let has_helpers = profiles.iter().any(|bot| bot.is_helper);
    let is_plain = !bots.together && !is_led && !has_helpers && player.clear_view.is_none();
    if !is_plain || lives.len() < 2 || usize::try_from(bots.count) != Ok(lives.len()) {
        return None;
    }
    let kinds = (0..lives.len()).map(|place| only_kind(bots, place));
    let kinds: Vec<usize> = kinds.collect::<Option<_>>()?;
    let is_safe = !map.zones.iter().any(|zone| hurts(&zone.effect));
    let never_dies = |kind: usize| {
        let bot = profiles[kind];
        bot.character.life().is_none() && (bot.character.invincible || is_safe && survives(bot))
    };
    let mut places = kinds.iter().zip(lives);
    let come_once = places.all(|(kind, lives)| never_dies(*kind) || *lives == 1.0);
    if !come_once || kinds.iter().all(|kind| never_dies(*kind)) {
        return None;
    }
    let read = |kind: usize| {
        let mut read = source.bots.value.kinds.iter();
        let read = read.find(|it| it.name == bots.kinds[kind].name)?;
        read.profile.as_ref()
    };
    let is_twin = |kind: usize| {
        never_dies(kind) && map.zones.is_empty() && read(kind).is_some_and(is_certain)
    };
    let twins: Vec<_> = without_points(&bots.kinds, &kinds, map)
        .into_iter()
        .filter(|place| is_twin(kinds[*place]))
        .collect();
    let left = kinds.iter().enumerate();
    let left = left.filter(|(place, _)| !twins.contains(place));
    let kinds: Vec<_> = left.map(|(_, kind)| *kind).collect();
    let radii = profiles.iter().map(|bot| bot.free_radius);
    let widths = profiles.iter().map(|bot| bot.character.hitbox.radius * 2.0);
    Some(Seats {
        staying: kinds.iter().filter(|kind| never_dies(**kind)).count(),
        kinds,
        twins,
        apart: [radii.fold(0.0, f64::max), widths.fold(0.0, f64::max)],
    })
}

/// Returns the number of the kind of bot at a place, if there is only one and nothing else decides who comes.
fn only_kind(bots: &Bots, place: usize) -> Option<usize> {
    let kinds = bots.kinds.iter().enumerate();
    let mut kinds = kinds.filter(|(_, kind)| kind.weight_at(place) > 0.0);
    let (first, _) = kinds.next()?;
    let is_free = matches!(bots.order, Order::Fixed | Order::Random);
    (is_free && kinds.next().is_none()).then_some(first)
}

/// Tells whether a zone takes health away.
fn hurts(effect: &Effect) -> bool {
    matches!(effect, Effect::Hurt(_))
}

/// Returns the places, whose kinds of bots are given, that have no point of their own in a map, although another place of their kind has one. A kind that appears anywhere in an area always has enough.
fn without_points(kinds: &[BotKind], places: &[usize], map: &Map) -> Vec<usize> {
    let mut points: Vec<Point> = Vec::new();
    let own = kinds.iter().map(|kind| {
        let areas = map.areas(&kind.name);
        let first = points.len();
        if areas.iter().all(|area| area.size == Point::default()) {
            points.extend(areas.iter().map(|area| area.position));
        }
        (first..points.len()).collect()
    });
    let own: Vec<Vec<usize>> = own.collect();
    let own: Vec<_> = places.iter().map(|kind| own[*kind].clone()).collect();
    let found = Offer::new(&own, &points).matched();
    let has_none = |place: &usize| {
        let mut others = places.iter().zip(&found);
        let has_other = others.any(|(kind, point)| *kind == places[*place] && point.is_some());
        !own[*place].is_empty() && found[*place].is_none() && has_other
    };
    (0..places.len()).filter(has_none).collect()
}

impl Seats {
    /// Returns the scenario without what the places do now, and without the bots that are left out.
    pub fn free(&self, scenario: &Scenario) -> Scenario {
        let mut scenario = scenario.clone();
        let kinds = scenario.bots.value.kinds.iter_mut();
        for bot in kinds.filter_map(|kind| kind.profile.as_mut()) {
            let bot = &mut bot.value;
            (bot.respawn_delay, bot.hidden) = (Range::default(), 0.0);
            (bot.free_radius, bot.free_box) = (0.0, None);
        }
        scenario.bots.value.count = self.kinds.len() as i32;
        scenario
            .bots
            .caveats
            .extend((!self.twins.is_empty()).then_some(TWINS));
        let lives = scenario.bot_lives.value.into_iter().enumerate();
        let lives = lives.filter(|(place, _)| !self.twins.contains(place));
        scenario.bot_lives = Sourced {
            value: lives.map(|(_, lives)| lives).collect(),
            ..scenario.bot_lives
        };
        scenario
    }

    /// Gives each place points of its own among those of its kind, whose numbers are `groups`, and a number for these. A place for which none is left has all those of its kind that are not at the place of another kind.
    pub fn give(
        &self,
        points: &mut Points,
        groups: &mut Vec<i32>,
        reasons: &mut Vec<&'static str>,
    ) {
        let all: Vec<_> = points.all.iter().map(|spawn| spawn.position).collect();
        let own = |kind: &usize| {
            let numbers = points.groups.iter().enumerate();
            let numbers = numbers.filter(|(_, group)| **group == groups[*kind]);
            numbers.map(|(point, _)| point).collect()
        };
        let own: Vec<Vec<usize>> = self.kinds.iter().map(own).collect();
        let mut shares = Offer::new(&own, &all).deal(&self.apart);
        let has_choice = shares.iter().any(|share| share.len() > 1);
        reasons.extend(has_choice.then_some(SHARES));
        let empty = (0..shares.len()).filter(|place| shares[*place].is_empty());
        let empty: Vec<_> = empty.collect();
        reasons.extend((!empty.is_empty()).then_some(SHARED));
        for place in empty {
            let others = shares.iter().zip(&self.kinds);
            let others = others.filter(|(_, kind)| **kind != self.kinds[place]);
            let others: Vec<_> = others.flat_map(|(share, _)| share).collect();
            let is_foreign = |point: &usize| others.iter().any(|it| all[**it] == all[*point]);
            let kept = own[place].iter().copied().filter(|it| !is_foreign(it));
            let kept: Vec<_> = kept.collect();
            shares[place] = if kept.is_empty() {
                own[place].clone()
            } else {
                kept
            };
        }
        let mut new = Points::default();
        for (share, number) in shares.into_iter().zip(1..) {
            for point in share {
                new.all.push(points.all[point]);
                new.places.push(points.places[point]);
                new.groups.push(number);
                new.halves.push(points.halves[point]);
                new.stays.push(points.stays[point]);
            }
        }
        *groups = (1..).take(self.kinds.len()).collect();
        *points = new;
    }

    /// Returns how many bots may be left when new ones appear: fewer than those that never die, or nobody if all can die.
    fn threshold(&self) -> usize {
        self.staying.saturating_sub(1)
    }

    /// Says what keeps the bots from coming back, as a report shows it.
    pub fn target(&self) -> String {
        format!(
            "Enable Spawn Bots Threshold? = true, Spawn Bots Threshold = {}",
            self.threshold()
        )
    }

    /// Returns the records of the spawner for kinds of bots with these names.
    pub fn records(&self, names: &[String]) -> Vec<NamedValue> {
        let bots = self.kinds.iter().map(|kind| FString::new(&names[*kind]));
        let count = self.kinds.len();
        vec![
            ("Bots", Value::Strs(bots.collect())),
            ("BotNumber", Value::Int(count as i32)),
            ("BotsWeight", Value::Floats(vec![1.0; count])),
            ("BotsGroups", Value::Ints((1..).take(count).collect())),
            ("SpawningSystem", Value::Str("INSTANT".into())),
            ("Enable Spawn Bots Threshold?", Value::Bool(true)),
            (
                "Spawn Bots Threshold",
                Value::Float(self.threshold() as f32),
            ),
            ("SpawnInOrderBots?", Value::Bool(true)),
            ("CycleBotProfiles?", Value::Bool(false)),
        ]
    }

    /// Tells somebody who goes on with the new scenario why nobody comes back.
    pub fn note(&self) -> Note {
        let (count, staying, threshold) = (self.kinds.len(), self.staying, self.threshold());
        let end = if staying == 0 {
            "The last kill ends the run (KillLimit).".to_owned()
        } else {
            format!("The {staying} bots that never die always stay, so there are never that few.")
        };
        let twins = self.twins.len();
        let twins = (twins > 0).then(|| {
            format!("Bots without a spawn point of their own are left out: {twins}. Each was always inside another one of its kind and moved like that, so nobody saw it.")
        });
        let before = format!(
            "There are {count} places, each with a bot of its own. {} of them have a single life.",
            count - staying
        );
        Note {
            key: "bots-once",
            chapter: Chapter::Spawning,
            title: "Nobody comes back".to_owned(),
            summary: "Each bot appears once at a point of its own, and whoever you kill stays away, as in the original.".to_owned(),
            before: [before].into_iter().chain(twins).collect(),
            after: vec![
                format!("The list of the bots has {count} entries, one for each place, and each has a group of spawn points of its own. SpawnInOrderBots? takes them in turn."),
                format!("With Enable Spawn Bots Threshold?, new bots only appear once at most {threshold} are left (Spawn Bots Threshold). {end}"),
            ],
            differences: vec![
                "The bots appear one after the other, all within about a tenth of a second.".to_owned(),
            ],
            changes: vec![
                "The list of the bots, its groups, BotNumber and the threshold only work together.".to_owned(),
                "If you add a bot, give it an entry, a group and a spawn point of its own, and raise BotNumber by one. If it never dies, raise Spawn Bots Threshold by one as well.".to_owned(),
            ],
        }
    }
}
