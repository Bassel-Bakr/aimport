//! Divides a bot whose spawn points have paths of their own into one kind for each way that it goes (docs/porting-followup.md, C-051).
//!
//! Such a bot takes another path in each life. A bot of the neutral scenario moves in the same way from all of its places. So there is a kind for each slope, length and first
//! way of the paths, with the spawn points that have such a one. All kinds together are as likely as the bot was. Each looks in such a direction that its own left is the level part of its
//! way.

#[cfg(test)]
mod tests;

use super::read::{Following, Follows, Found, SWING, UNTIL_COMBAT, apply, following, steering};
use super::steering::Steering;
use crate::KOVAAKS;
use crate::common::kinds::PATH;
use crate::common::waypoints::Path;
use crate::file::profiles::Profiles;
use contracts::scenario::map::{Area, SpawnGroup};
use contracts::scenario::profiles::{Bot, Half, Range, Start};
use contracts::scenario::{BotKind, Bots, Order, Scenario, Sourced};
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
    /// How far two places can be apart that the game cannot tell apart: it keeps them in 32 bits, and this is what is lost of the farthest one here and of another one.
    fuzz: f64,
}

/// Returns how long the first way of a bot takes from rest until it turns around, if the whole path has a length and so much of it is left. Each later way of some seconds begins and ends with half of a turn, for which the
/// bot needs its acceleration twice, so it turns around that much before or after its waypoint, alike at both ends. There is nothing if it begins beyond that.
fn first_time(steering: &Steering, [length, left]: [f64; 2], time: f64) -> Option<f64> {
    let gains = steering.speed / steering.acceleration;
    let between = steering.speed * (time - 2.0 * gains);
    let first = left - (length - between) / 2.0;
    (first > 0.0).then(|| {
        if first < steering.speed * gains / 2.0 {
            (2.0 * first / steering.acceleration).sqrt()
        } else {
            first / steering.speed + gains / 2.0
        }
    })
}

impl Way {
    /// Returns the one along a path from a spawn point, if it goes to and fro between two waypoints or to a single one. The latter lasts as long as a run, because such a bot goes on. A bot that begins where
    /// it reaches its first waypoint is there at once.
    fn new(path: &Path, spawn: Point, run: f64, (bot, follows): (&Bot, Follows)) -> Option<Self> {
        let to = *path.points.first()?;
        let before = (to - spawn).length();
        let steering = steering(bot, follows, spawn);
        let places = path.points.iter().chain([&spawn]);
        let farthest = places.flat_map(|place| place.axes()).map(f64::abs);
        let fuzz = 2.0 * f64::from(f32::EPSILON) * farthest.fold(0.0, f64::max);
        match path.points[..] {
            [_] if !path.looping && before > 0.0 => Some(Self {
                along: (to - spawn).unit(),
                length: before,
                time: run,
                first: 1.0,
                returns: false,
                fuzz,
            }),
            [one, other] if path.looping => {
                let length = (other - one).length();
                let round = steering.play(&path.points, spawn, None)?;
                let along = (one - other).unit();
                let is_there = before <= steering.reach;
                let time = round.points.len() as f64 / KOVAAKS.path_read.frames / 2.0;
                let begun = |left: f64| first_time(&steering, [length, left], time);
                let own = begun(before).filter(|_| !is_there);
                let (along, first) = match own {
                    Some(first) => (along, first),
                    None => (along * -1.0, begun((other - spawn).length())?),
                };
                Some(Self {
                    along,
                    length,
                    time,
                    first: (first / time).min(1.0),
                    returns: true,
                    fuzz,
                })
            }
            _ => None,
        }
    }

    /// Tells whether another one is the same but for its level direction, as far as the game can tell places apart. Where one ends that goes on for the whole run makes no difference.
    fn is_like(&self, other: &Self) -> bool {
        let fuzz = self.fuzz.max(other.fuzz);
        let is_same = |one: f64, other: f64| (one - other).abs() <= fuzz;
        let length = self.length.min(other.length);
        self.returns == other.returns
            && is_same(self.along.z * length, other.along.z * length)
            && is_same(self.first * length, other.first * length)
            && (!self.returns || is_same(self.length, other.length))
    }

    /// Returns a spawn point whose left is the level part of the way. One whose way only leads up or down stays as it is.
    fn place(&self, area: &Area) -> Area {
        let level = Point::new(self.along.x, self.along.y, 0.0);
        if level == Point::default() {
            return *area;
        }
        let up = Point::new(0.0, 0.0, 1.0);
        let right = level.unit() * -1.0;
        Area {
            rotation: Rotation::standing(right.cross(up), up),
            ..*area
        }
    }

    /// Returns a bot that goes this way.
    fn bot(&self, bot: &Sourced<Bot>, follows: Follows) -> Sourced<Bot> {
        let up = self.along.z;
        let level = self.along.x.hypotenuse(self.along.y);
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

/// Lets each kind of bot go the straight paths of its spawn points, and divides it if these are not alike. The spawn points without such a one stay with the bot as it is, and so do their paths. In a spawn volume, each bot begins
/// somewhere else, so it goes another way from there, and such a volume stays as well. Bots that take turns stay
/// whole, because the parts of one could not take its turn together, and so do those of a run without an end, because a way to a single waypoint lasts as long as the run.
pub(crate) fn divide(
    profiles: &Profiles,
    paths: &mut Vec<Vec<Option<Path>>>,
    scenario: &mut Scenario,
) {
    let run = scenario.time_limit.value * scenario.time_scale.value;
    let bots = &mut scenario.bots.value;
    let Some(map) = scenario.geometry.as_mut().map(|map| &mut map.value) else {
        return;
    };
    if bots.order == Order::InTurn || scenario.infinite_time.value || run <= 0.0 {
        return;
    }
    let names: Vec<_> = bots.kinds.iter().map(|kind| kind.name.clone()).collect();
    for name in names {
        let mut groups = map.spawn_groups.iter();
        let index = groups.position(|group| group.bots.contains(&name));
        let place = bots.kinds.iter().position(|kind| kind.name == name);
        let Some((index, place)) = index.zip(place) else {
            continue;
        };
        let areas = &map.spawn_groups[index].areas;
        let own = (&areas[..], &paths[index][..], run);
        let Some(parts) = divided(profiles, &bots.kinds[place], own) else {
            continue;
        };
        let is_whole = parts.len() == 1;
        if !is_whole && !keep_places(bots) {
            continue;
        }
        let Some(parts) = divided(profiles, &bots.kinds[place], own) else {
            continue;
        };
        let group = &mut map.spawn_groups[index];
        group.bots.retain(|other| *other != name);
        if group.bots.is_empty() {
            map.spawn_groups.remove(index);
            paths.remove(index);
        }
        let mut kinds = Vec::with_capacity(parts.len());
        for part in parts {
            kinds.push(part.kind);
            map.spawn_groups.push(part.group);
            paths.push(part.paths);
        }
        bots.kinds.splice(place..=place, kinds);
        if !is_whole {
            bots.order = Order::Random;
        }
    }
}

/// Gives each bot the places that it always has, if the same ones come back each time and there are several. So there are as many of each as before, also if some of them consist of parts that a draw chooses.
/// Tells whether that works, which needs a place for each of them.
fn keep_places(bots: &mut Bots) -> bool {
    let all = bots.count as usize;
    let is_plain = bots.kinds.iter().all(|kind| kind.places.is_empty());
    if bots.order != Order::Fixed || bots.kinds.len() < 2 || !is_plain {
        return true;
    }
    let ends = bots.kinds.iter().scan(0, |end, kind| {
        let first = *end;
        *end += kind.weight as usize;
        Some(first..*end)
    });
    let ends: Vec<_> = ends.collect();
    let is_whole = bots.kinds.iter().all(|kind| kind.weight.fract() == 0.0);
    if !is_whole || ends.last().is_none_or(|own| own.end != all) {
        return false;
    }
    for (kind, own) in bots.kinds.iter_mut().zip(ends) {
        let has = |place| if own.contains(&place) { 1.0 } else { 0.0 };
        kind.places = (0..all).map(has).collect();
    }
    true
}

/// A part of a bot that has been divided.
struct Part {
    /// The bot.
    kind: BotKind,
    /// Its spawn points.
    group: SpawnGroup,
    /// The paths of these that nobody has read yet.
    paths: Vec<Option<Path>>,
}

/// Returns the parts of a bot with some places, their paths and the seconds of a run, if it can go one of these paths. Each part is as likely as its places were together.
fn divided(
    profiles: &Profiles,
    kind: &BotKind,
    (areas, paths, run): (&[Area], &[Option<Path>], f64),
) -> Option<Vec<Part>> {
    let bot = kind.profile.as_ref()?;
    let Following::Follows(follows) = following(profiles, &bot.value) else {
        return None;
    };
    let (mut ways, mut others) = (Vec::new(), Vec::new());
    for (area, path) in areas.iter().zip(paths) {
        let way = path.as_ref().filter(|_| area.size == Point::default());
        let way = way.and_then(|path| Way::new(path, area.position, run, (&bot.value, follows)));
        match way {
            Some(way) => ways.push((area, way)),
            None => others.push((*area, path.clone())),
        }
    }
    let part = |name: String, areas: Vec<Area>, profile: Sourced<Bot>| {
        let share = areas.len() as f64 / paths.len() as f64;
        Part {
            paths: vec![None; areas.len()],
            group: SpawnGroup {
                bots: vec![name.clone()],
                areas,
                path: None,
            },
            kind: BotKind {
                name,
                weight: kind.weight * share,
                places: kind.places.iter().map(|weight| weight * share).collect(),
                profile: Some(profile),
            },
        }
    };
    let sorted = sort(&ways);
    let is_whole = sorted.len() == 1 && others.is_empty();
    let parts = sorted
        .into_iter()
        .enumerate()
        .map(|(number, (way, areas))| {
            let mut own = way.bot(bot, follows);
            if is_whole {
                return part(kind.name.clone(), areas, own);
            }
            let patterns = own.value.patterns.iter_mut();
            patterns.for_each(|pattern| pattern.caveats.push(DIVIDED));
            let name = format!("{}{PATH}{})", kind.name, number + 1);
            part(name, areas, own)
        });
    let mut parts: Vec<_> = parts.collect();
    if parts.is_empty() {
        return None;
    }
    if !others.is_empty() {
        let (areas, paths) = others.into_iter().unzip();
        parts.push(Part {
            paths,
            ..part(kind.name.clone(), areas, bot.clone())
        });
    }
    Some(parts)
}

/// Sorts spawn points by the ways from them.
fn sort(ways: &[(&Area, Way)]) -> Vec<(Way, Vec<Area>)> {
    let mut sorted: Vec<(Way, Vec<Area>)> = Vec::new();
    for (area, way) in ways {
        let place = way.place(area);
        match sorted.iter_mut().find(|(other, _)| way.is_like(other)) {
            Some((_, areas)) => areas.push(place),
            None => sorted.push((*way, vec![place])),
        }
    }
    sorted
}
