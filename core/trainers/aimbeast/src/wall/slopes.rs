//! Keeps both parts of a bot's flight along a slope together (docs/porting-followup.md, C-073).
//!
//! Such a bot moves to the side or ahead and up or down at once, but the game turns each part around by itself. So only one part leads:
//! it turns around by its times or at walls, and an event hands each turn on to the other one.
//!
//! What the game does (`AB_M_BOT.txt`):
//!
//! 1. `ON DIRECTION CHANGED (L/R)` and `(F/B)` fire in the frame in which a new side really counts (`Check Next Movement Changed`, called at
//!    66013), but not for the first side of a life (`Reset Bot Variables` 501).
//! 2. `FLY UP/DOWN` with a power of 0 and a `MinimumDistanceThreshold` of 0 sends a bot nowhere (103405, 103485 and 103168). That is over
//!    after one frame, and then the game chooses the direction that the bot did not have (78417 to 78554 and 23998).
//! 3. It is never over while the bot rests (78202). So a bot that waits for a hit is led by its flight, if that can see its walls.
//! 4. The flight turns around at once when something is nearer than its range (L2204). The level part waits for 0.05 s unless its share is
//!    1 (L2850). A look starts at the surface of the bot. It is as long as its range only for bots of version 1.9 or later (L8508).

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::bodies::half_body;
use crate::common::events::write::NewEvent;
use crate::common::free::{is_free, is_slanted};
use crate::common::looks::HEIGHTS;
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number};
use crate::wall::looking::{ENDS, SIDES};
use crate::wall::write::at_once;
use contracts::scenario::map::{Area, Map};
use contracts::scenario::profiles::{Bot, Half, Pattern, Range, Swing};
use contracts::scenario::{BotKind, Scenario};
use geometry::maths::Maths;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::Point;
use physics::obstacles::{Capsule, Obstacles};

/// Reason for a bot that may leave its slope.
const LEAVES: &str = "a bot that flies along a slope leaves it where it turns around, because the two parts of its way turn around by themselves in Aimbeast, and no single look sees what is at both ends";

/// The part of a movement along a slope that turns around by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    /// The one to the sides, or ahead and back.
    Level,
    /// The one up and down.
    Upright,
}

/// How a bot keeps both parts of its movement along a slope together.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Lead {
    /// The part that the other one follows.
    pub part: Part,
    /// Whether the level part goes ahead and back, and not to the sides.
    is_ahead: bool,
    /// How far the leading part looks for something in its way: to the left, ahead or up, and in the other direction.
    ranges: [f64; 2],
}

impl Lead {
    /// Returns how a bot keeps its parts together from each of its places, if it flies along a slope and that is possible.
    pub fn of(bot: &Bot, areas: &[Area], map: &Map, obstacles: &Obstacles) -> Option<Self> {
        let slope = Slope::of(bot)?;
        let is_open = is_free(bot, areas, obstacles);
        let turns = bot.patterns.iter().all(|own| own.value.walls.is_some());
        if !is_open && !turns {
            return None;
        }
        let ways: Vec<_> = areas.iter().flat_map(|area| slope.ways(area)).collect();
        let ways = if is_open { Vec::new() } else { ways };
        let ends = ways.iter().map(|way| slope.end(way, obstacles, map));
        let ends = ends.collect::<Option<Vec<_>>>()?;
        let ends: Vec<_> = ends.into_iter().flatten().collect();
        let edges = ways.iter().flat_map(|way| slope.edges(way, obstacles));
        let edges: Vec<_> = ends.iter().copied().chain(edges).collect();
        let least = |part: fn(&End) -> f64| ends.iter().map(part).fold(f64::INFINITY, f64::min);
        let [level, upright] = [least(|end| end.level), least(|end| end.upright)];
        let part = match bot.waits {
            true if upright > 0.0 => Part::Upright,
            _ if level >= upright => Part::Level,
            _ => Part::Upright,
        };
        (level.max(upright) > 0.0).then(|| Self {
            part,
            is_ahead: slope.is_ahead,
            ranges: slope.ranges(part, &edges),
        })
    }

    /// Returns the event that hands a turn on to the other part.
    pub fn event(&self) -> NewEvent {
        let (names, power) = match (self.part, self.is_ahead) {
            (Part::Level, false) => (["ON DIRECTION CHANGED (L/R)", "FLY UP/DOWN"], Some(0.0)),
            (Part::Level, true) => (["ON DIRECTION CHANGED (F/B)", "FLY UP/DOWN"], Some(0.0)),
            (Part::Upright, false) => (
                ["ON DIRECTION CHANGED (U/D)", "SWITCH DIRECTION (L/R)"],
                None,
            ),
            (Part::Upright, true) => (
                ["ON DIRECTION CHANGED (U/D)", "SWITCH DIRECTION (F/B)"],
                None,
            ),
        };
        NewEvent {
            names,
            chance: 1.0,
            power: power.map(|power| Range::new(power, power)),
            interval: None,
        }
    }

    /// Returns the records for what the bot looks at. The part that follows looks for nothing.
    pub fn records(&self) -> Vec<NamedValue> {
        let own = [
            (self.part == Part::Level && !self.is_ahead, SIDES),
            (self.part == Part::Level && self.is_ahead, ENDS),
            (self.part == Part::Upright, HEIGHTS),
        ];
        let looks = self.ranges != [0.0; 2];
        let mut records = vec![("DisableWallDetection?", Value::Bool(!looks))];
        for (leads, keys) in own {
            let ranges = if leads { self.ranges } else { [0.0; 2] };
            records.extend(keys.into_iter().zip(ranges.map(number)));
        }
        records.push(at_once());
        records.push(("GameVersion", number(AIMBEAST.wall_slopes.exact_looks)));
        if self.part == Part::Level {
            records.push(("FlyIgnoreWallDetection", Value::Bool(true)));
            records.push(("MinimumDistanceThreshold", number(0.0)));
        }
        records
    }
}

/// What is at an end of a slope, seen from the bot when it still has the way that it needs to slow down.
#[derive(Debug, Clone, Copy)]
struct End {
    /// Whether the bot gets there with the first half of its level movement.
    is_first: bool,
    /// Whether the bot gets there on its way up.
    is_up: bool,
    /// How directly a level look meets that, from 0 to 1.
    level: f64,
    /// How directly a look up or down meets it.
    upright: f64,
    /// How far it is from the middle of the bot then, straight towards it.
    far: f64,
}

/// A way of a bot along its slope.
#[derive(Debug, Clone, Copy)]
struct Way {
    /// Where the bot begins.
    from: Point,
    /// The direction of the way.
    along: Point,
    /// The direction of its level part.
    level: Point,
    /// Whether it is the one of the first half of the level movement.
    is_first: bool,
}

/// The movement of a bot along a slope.
#[derive(Debug, Clone, Copy)]
struct Slope {
    /// Part of its way that is level.
    level: f64,
    /// Part of its way that goes up or down.
    rise: f64,
    /// Whether it moves ahead and back, or else to the sides.
    is_ahead: bool,
    /// Whether the first half of its level movement comes with its way up, or else with that down.
    is_rising: bool,
    /// The longest way that it makes in one direction.
    longest: f64,
    /// The way that it needs to slow down.
    stop: f64,
    /// The radius of the bot, and the half of its height.
    size: [f64; 2],
}

impl Slope {
    /// Returns the one of a bot, if it flies along one.
    fn of(bot: &Bot) -> Option<Self> {
        let movement = &bot.character.movement;
        let flight = movement.flight?;
        let patterns = || bot.patterns.iter().map(|own| &own.value);
        let first = patterns().next()?;
        let half = first.slope?;
        let is_same = |own: &Pattern| {
            own.slope == Some(half)
                && level(own).is_some_and(|swing| swing.pause.max == 0.0)
                && own.forward.is_some() == first.forward.is_some()
                && own.upward.is_some()
                && own.jumps.is_none()
                && own.distance.is_none()
        };
        let speed = movement.speed.hypotenuse(flight.up_speed);
        let force = movement.acceleration.hypotenuse(flight.up_acceleration);
        let times = patterns().filter_map(level);
        let longest = times
            .map(|swing| swing.there.max.max(swing.back.max))
            .fold(0.0, f64::max);
        let hitbox = &bot.character.hitbox;
        let is_slope = bot.keeps_view
            && movement.speed > 0.0
            && flight.up_speed > 0.0
            && patterns().all(is_same);
        is_slope.then(|| Self {
            level: movement.speed / speed,
            rise: flight.up_speed / speed,
            is_ahead: first.forward.is_some(),
            is_rising: half == Half::There,
            longest: speed * longest,
            stop: (speed * speed / (2.0 * force)).min(AIMBEAST.wall_slopes.longest_stop),
            size: [hitbox.radius, half_body(hitbox)],
        })
    }

    /// Returns both ways from a place.
    fn ways(&self, area: &Area) -> [Way; 2] {
        let [ahead, right, _] = area.rotation.axes();
        let there = if self.is_ahead { ahead } else { right * -1.0 };
        [true, false].map(|is_first| {
            let level = if is_first { there } else { there * -1.0 };
            let rise = if is_first == self.is_rising {
                self.rise
            } else {
                -self.rise
            };
            Way {
                from: area.position,
                along: level * self.level + Point::new(0.0, 0.0, rise),
                level,
                is_first,
            }
        })
    }

    /// Returns how far the bot gets on a way before it has to turn around, and what stops it there otherwise, if there is something.
    fn turn(&self, way: &Way, obstacles: &Obstacles) -> Option<(f64, End)> {
        let [radius, half] = self.size;
        let body = Capsule::upright(way.from, self.size);
        let (part, out) = obstacles.first_stop(&body, way.along * self.longest)?;
        let reach = radius + (half - radius) * out.z.abs();
        let end = End {
            is_first: way.is_first,
            is_up: way.along.z > 0.0,
            level: out.dot(way.level).abs(),
            upright: out.z.abs(),
            far: reach + self.stop * out.dot(way.along).abs(),
        };
        Some((part * self.longest - self.stop, end))
    }

    /// Returns what is at the end of a way, with only the looks that see it. There is nothing outside if no look does, and nothing inside if the bot turns around before.
    fn end(&self, way: &Way, obstacles: &Obstacles, map: &Map) -> Option<Option<End>> {
        let Some((far, end)) = self.turn(way, obstacles) else {
            return Some(None);
        };
        let place = way.from + way.along * far;
        let grows = wall_across(map, way, self).is_some();
        let up = Point::new(0.0, 0.0, way.along.z.signum());
        let sees = |look: Point, part: f64| {
            let far = (end.far / part) as f32;
            let found = obstacles.way(place, look);
            part > 0.0 && (grows || found.is_some_and(|found| found as f32 <= far.next_up()))
        };
        let end = End {
            level: if sees(way.level, end.level) {
                end.level
            } else {
                0.0
            },
            upright: if sees(up, end.upright) {
                end.upright
            } else {
                0.0
            },
            ..end
        };
        (end.level > 0.0 || end.upright > 0.0).then_some(Some(end))
    }

    /// Returns what stops the bot at the same end of a way if it is beside its line by as much as its own radius, above or below.
    fn edges(&self, way: &Way, obstacles: &Obstacles) -> impl Iterator<Item = End> {
        let [radius, _] = self.size;
        let up = way.level * -way.along.z + Point::new(0.0, 0.0, self.level);
        let own = self.turn(way, obstacles).map(|(far, _)| far);
        let beside = [radius, -radius].map(|aside| {
            let way = Way {
                from: way.from + up * aside,
                ..*way
            };
            let (far, end) = self.turn(&way, obstacles)?;
            let is_same = own.is_some_and(|own| (own - far).abs() <= radius);
            is_same.then_some(end)
        });
        beside.into_iter().flatten()
    }

    /// Returns how far a part has to look in both of its directions, so that it sees each end in time.
    fn ranges(&self, part: Part, ends: &[End]) -> [f64; 2] {
        let [radius, half] = self.size;
        [true, false].map(|is_first| {
            let ranges = ends.iter().filter_map(|end| match part {
                Part::Level => (end.is_first == is_first && end.level > 0.0)
                    .then(|| end.far / end.level - radius),
                Part::Upright => (end.is_up == is_first && end.upright > 0.0)
                    .then(|| end.far / end.upright - half),
            });
            ranges.fold(0.0, f64::max)
        })
    }

    /// Returns the size that a wall across a way needs, so that the leading look hits it.
    fn size(&self, part: Part, way: &Way, solid: &Solid) -> Point {
        let look = match part {
            Part::Level => way.level * (1.0 / self.level),
            Part::Upright => Point::new(0.0, 0.0, 1.0 / self.rise),
        };
        let gap = self.size[0] + self.stop;
        let from = way.from - solid.position;
        let sizes = solid.size.axes();
        let mut needed = [0.0; 3];
        for ((needed, axis), size) in needed.iter_mut().zip(solid.rotation.axes()).zip(sizes) {
            let reach = axis.dot(look).abs() * gap + axis.dot(from).abs() + gap;
            let is_thickness = axis.dot(way.along).abs() > AIMBEAST.wall_slopes.same;
            *needed = if is_thickness {
                size
            } else {
                size.max(2.0 * reach)
            };
        }
        Point::from(needed)
    }
}

/// Returns the level movement of a pattern along a slope.
fn level(pattern: &Pattern) -> Option<Swing> {
    pattern.sideways.or(pattern.forward)
}

/// Returns the number of the nearest invisible box across a way, if there is one.
fn wall_across(map: &Map, way: &Way, slope: &Slope) -> Option<usize> {
    let solids = map.solids.iter().enumerate();
    let walls = solids.filter_map(|(index, solid)| {
        let is_box = solid.shape == Shape::Box && solid.surface == Surface::CharacterClip;
        let mut axes = solid.rotation.axes().into_iter();
        let is_across =
            is_box && axes.any(|axis| axis.dot(way.along).abs() > AIMBEAST.wall_slopes.same);
        let far = (solid.position - way.from).dot(way.along);
        (is_across && far > slope.size[0] + slope.stop).then_some((index, far))
    });
    let nearest = walls.min_by(|(_, one), (_, other)| one.total_cmp(other));
    nearest.map(|(index, _)| index)
}

/// Returns a scenario in which each bot that flies to its side and up in the same even times counts as one on a slope, because nothing ever
/// turns only one part of it around. There is nothing if there is no such bot.
pub(crate) fn join(scenario: &Scenario) -> Option<Scenario> {
    let map = &scenario.geometry.as_ref()?.value;
    let is_loose = |kind: &BotKind| {
        let bot = kind.profile.as_ref().map(|bot| &bot.value);
        bot.is_some_and(|bot| is_slanted(bot) && bot.patterns[0].value.slope.is_none())
    };
    if !scenario.bots.value.kinds.iter().any(is_loose) {
        return None;
    }
    let obstacles = Obstacles::of(map);
    let mut new = scenario.clone();
    let kinds = new.bots.value.kinds.iter_mut();
    for kind in kinds.filter(|kind| is_loose(kind)) {
        let areas = map.areas(&kind.name);
        let bot = kind.profile.as_mut().map(|bot| &mut bot.value);
        if let Some(bot) = bot.filter(|bot| is_free(bot, areas, &obstacles)) {
            let own = &mut bot.patterns[0].value;
            let first = [own.first.sideways, own.first.upward].map(|start| start.map(|it| it.half));
            let is_same = first[0] == first[1];
            own.slope = Some(if is_same { Half::There } else { Half::Back });
        }
    }
    Some(new)
}

/// Returns the map with walls that are large enough at the ends of the slopes along which bots fly.
pub(crate) fn with_ends(mut map: Map, kinds: &[&BotKind], reasons: &mut Vec<&'static str>) -> Map {
    let bots = kinds
        .iter()
        .filter_map(|kind| Some((&kind.name, &kind.profile.as_ref()?.value)));
    let slopes: Vec<_> = bots
        .filter(|(_, bot)| bot.patterns.iter().any(|own| own.value.slope.is_some()))
        .collect();
    if slopes.is_empty() {
        return map;
    }
    let obstacles = Obstacles::of(&map);
    let mut sizes = Vec::new();
    for (name, bot) in slopes {
        let areas = map.areas(name);
        let Some(lead) = Lead::of(bot, areas, &map, &obstacles) else {
            reasons.push(LEAVES);
            continue;
        };
        let slope = Slope::of(bot).filter(|_| lead.ranges != [0.0; 2]);
        let ways = slope.map(|slope| {
            areas
                .iter()
                .flat_map(move |area| slope.ways(area).map(|way| (slope, way)))
        });
        for (slope, way) in ways.into_iter().flatten() {
            let wall = wall_across(&map, &way, &slope);
            sizes
                .extend(wall.map(|index| (index, slope.size(lead.part, &way, &map.solids[index]))));
        }
    }
    for (index, needed) in sizes {
        let size = &mut map.solids[index].size;
        *size = Point::new(
            size.x.max(needed.x),
            size.y.max(needed.y),
            size.z.max(needed.z),
        );
    }
    map
}
