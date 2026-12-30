//! Divides a bot whose spawn points have paths of their own into one kind for each way that it goes (docs/porting-followup.md, C-051).
//!
//! Such a bot takes another path in each life. A bot of the neutral scenario moves in the same way from all of its places. So there is a kind for each slope, length and first
//! way of the paths, with the spawn points that have such a one. All kinds together are as likely as the bot was. Each looks in such a direction that its own left is the level part of its
//! way.

#[cfg(test)]
mod tests;

use super::read::{Following, Follows, Found, SWING, UNTIL_COMBAT, apply, following, steering};
use crate::KOVAAKS;
use crate::common::kinds::PATH;
use crate::common::waypoints::Path;
use crate::file::profiles::Profiles;
use contracts::scenario::map::{Area, SpawnGroup};
use contracts::scenario::profiles::{Bot, Half, Range, Start};
use contracts::scenario::{BotKind, Order, Scenario, Sourced};
use geometry::maths::Maths;
use geometry::space::{Point, Rotation};

/// Reason for a bot that has several kinds now.
const DIVIDED: &str = "each spawn point has a path of its own, so there is a bot for each direction of them, and each of these is as likely as before";

/// Reason for a path that ends somewhere.
const PAST: &str = "it does not stop at the end of its path, if it lives until then";

/// How a bot goes from one of its spawn points.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Way {
    /// Where its first way leads, with a length of 1.
    along: Point,
    /// Length of a whole way.
    length: f64,
    /// Time of a whole way.
    time: f64,
    /// Which part of a whole one its first way is.
    first: f64,
    /// Whether it goes to and fro, and not just once.
    returns: bool,
}

impl Way {
    /// Returns the one along a path from a spawn point, if it goes to and fro between two waypoints or to a single one. A bot that begins close to its first waypoint is there at once.
    fn new(path: &Path, spawn: Point, (bot, follows): (&Bot, Follows)) -> Option<Self> {
        let to = *path.points.first()?;
        let before = (to - spawn).length();
        let steering = steering(bot, follows, spawn);
        let numbers = &KOVAAKS.path_several;
        match path.points[..] {
            [_] if !path.looping && before > 0.0 => Some(Self {
                along: (to - spawn).unit(),
                length: before,
                time: numbers.endless,
                first: 1.0,
                returns: false,
            }),
            [one, other] if path.looping => {
                let length = (other - one).length();
                let round = steering.play(&path.points, spawn, None)?;
                let part = (before / length * numbers.parts).round() / numbers.parts;
                let along = (one - other).unit();
                let is_there = part <= 0.0;
                Some(Self {
                    along: if is_there { along * -1.0 } else { along },
                    length,
                    time: round.points.len() as f64 / KOVAAKS.path_read.frames / 2.0,
                    first: if is_there { 1.0 } else { part.min(1.0) },
                    returns: true,
                })
            }
            _ => None,
        }
    }

    /// Returns its angle up in degrees, rounded to a step.
    fn rise(&self, step: f64) -> f64 {
        let angle = self.along.z.clamp(-1.0, 1.0).arcsine().to_degrees();
        (angle / step).round() * step
    }

    /// Tells whether another one is the same but for its level direction.
    fn is_like(&self, other: &Self, step: f64) -> bool {
        let is_near = |one: f64, other: f64| {
            (one - other).abs() <= KOVAAKS.path_several.alike * one.abs().max(other.abs())
        };
        self.rise(step) == other.rise(step)
            && self.first == other.first
            && self.returns == other.returns
            && is_near(self.time, other.time)
            && (!self.returns || is_near(self.length, other.length))
    }

    /// Returns a spawn point whose left is the level part of the way.
    fn place(&self, area: &Area) -> Area {
        let yaw = self.along.y.arctangent_over(self.along.x).to_degrees() + 90.0;
        Area {
            rotation: Rotation::from_degrees(0.0, 0.0, yaw),
            ..*area
        }
    }

    /// Returns a bot that goes this way, with a slope that is rounded to a step.
    fn bot(&self, bot: &Sourced<Bot>, follows: Follows, step: f64) -> Sourced<Bot> {
        let (up, level) = self.rise(step).to_radians().sine_cosine();
        let mut bot = bot.clone();
        let falls = bot.value.character.movement.gravity > 0.0 && up != 0.0;
        apply(
            &mut bot.value,
            &Found {
                start: Point::default(),
                parts: [level * self.length, 0.0, up * self.length],
                length: self.length,
                time: self.time,
                falls,
            },
        );
        bot.value.keeps_view = true;
        let half = if up > 0.0 { Half::There } else { Half::Back };
        let first = (self.first < 1.0).then(|| {
            let time = self.time * self.first;
            Range::new(time, time)
        });
        let caveats = [
            (true, DIVIDED),
            (self.returns, SWING),
            (!self.returns, PAST),
            (follows.until_combat, UNTIL_COMBAT),
        ];
        for pattern in &mut bot.value.patterns {
            let caveats = caveats.iter().filter(|(is_on, _)| *is_on);
            pattern.caveats.extend(caveats.map(|(_, caveat)| *caveat));
            let pattern = &mut pattern.value;
            let swings = [&mut pattern.sideways, &mut pattern.upward];
            for swing in swings.into_iter().flatten() {
                swing.first = first;
            }
            if pattern.upward.is_some() {
                pattern.first.upward = Some(Start {
                    half,
                    returns: true,
                });
                pattern.slope = pattern.sideways.map(|_| half);
            }
        }
        bot
    }
}

/// Divides the only target of a scenario if its spawn points have paths of their own and all of these are ways that a bot can go.
pub(crate) fn divide(
    profiles: &Profiles,
    paths: &mut Vec<Vec<Option<Path>>>,
    scenario: &mut Scenario,
) {
    let Some(map) = scenario.geometry.as_mut().map(|map| &mut map.value) else {
        return;
    };
    let bots = &mut scenario.bots.value;
    let is_target = |kind: &BotKind| {
        kind.profile
            .as_ref()
            .is_some_and(|bot| !bot.value.is_helper)
    };
    let mut targets = bots
        .kinds
        .iter()
        .enumerate()
        .filter(|(_, it)| is_target(it));
    let (Some((place, kind)), None) = (targets.next(), targets.next()) else {
        return;
    };
    let index = map
        .spawn_groups
        .iter()
        .position(|group| group.bots.contains(&kind.name));
    let Some(index) = index.filter(|index| paths[*index].len() > 1) else {
        return;
    };
    if bots.order == Order::InTurn {
        return;
    }
    let Some((kinds, groups)) = divided(
        profiles,
        kind,
        &map.spawn_groups[index].areas,
        &paths[index],
    ) else {
        return;
    };
    let own = &mut map.spawn_groups[index];
    own.bots.retain(|name| *name != kind.name);
    if own.bots.is_empty() {
        map.spawn_groups.remove(index);
        paths.remove(index);
    }
    paths.extend(groups.iter().map(|group| vec![None; group.areas.len()]));
    map.spawn_groups.extend(groups);
    bots.kinds.splice(place..=place, kinds);
    bots.order = Order::Random;
}

/// Returns the kinds of a bot with the spawn points of each one, if every one of its places has a path that it can go.
fn divided(
    profiles: &Profiles,
    kind: &BotKind,
    areas: &[Area],
    paths: &[Option<Path>],
) -> Option<(Vec<BotKind>, Vec<SpawnGroup>)> {
    let bot = kind.profile.as_ref()?;
    let Following::Follows(follows) = following(profiles, &bot.value) else {
        return None;
    };
    let ways = areas.iter().zip(paths);
    let ways = ways.map(|(area, path)| {
        Some((
            area,
            Way::new(path.as_ref()?, area.position, (&bot.value, follows))?,
        ))
    });
    let ways: Vec<_> = ways.collect::<Option<_>>()?;
    let mut sorted = KOVAAKS
        .path_several
        .steps
        .iter()
        .map(|step| (*step, sort(&ways, *step)));
    let (step, sorted) = sorted.find(|(_, all)| all.len() <= KOVAAKS.path_several.most_kinds)?;
    let parts = sorted
        .into_iter()
        .enumerate()
        .map(|(number, (way, areas))| {
            let share = areas.len() as f64 / ways.len() as f64;
            let name = format!("{}{PATH}{})", kind.name, number + 1);
            let group = SpawnGroup {
                bots: vec![name.clone()],
                areas,
                path: None,
            };
            let kind = BotKind {
                name,
                weight: kind.weight * share,
                places: kind.places.iter().map(|weight| weight * share).collect(),
                profile: Some(way.bot(bot, follows, step)),
            };
            (kind, group)
        });
    Some(parts.unzip())
}

/// Sorts spawn points by the ways from them, whose slopes are rounded to a step.
fn sort(ways: &[(&Area, Way)], step: f64) -> Vec<(Way, Vec<Area>)> {
    let mut sorted: Vec<(Way, Vec<Area>)> = Vec::new();
    for (area, way) in ways {
        let place = way.place(area);
        match sorted
            .iter_mut()
            .find(|(other, _)| way.is_like(other, step))
        {
            Some((_, areas)) => areas.push(place),
            None => sorted.push((*way, vec![place])),
        }
    }
    sorted
}
