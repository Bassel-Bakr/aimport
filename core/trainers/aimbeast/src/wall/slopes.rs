//! Keeps a bot that flies along a slope on it where it turns around (docs/porting-followup.md, C-073).
//!
//! Such a bot moves to the side or ahead and up or down at once, and looks for walls in both directions by
//! itself. Both parts have to turn around in the same moment, or the bot leaves its slope. A wall across
//! the slope is at a known distance in both directions, if it is large enough for both looks to hit it.
//!
//! What has to hold, which `bots_stay_on_their_slope` plays, and where the game does it (`AB_M_BOT.txt`):
//!
//! 1. Nothing moves before the first hit if the bot waits, and that hit starts both parts. The events
//!    `SPEED UP/DOWN` and `SPEED UP/DOWN (FLY)` set a factor for each part until the next event (L1195, L8311).
//! 2. Both parts turn around in the same frame. The one up and down does so at once when a wall is nearer
//!    than its range (L2204). The level one waits for 0.05 s unless its share is 1 (L2850).
//! 3. A look starts at the surface of the bot. It is as long as its range only for bots of version 1.9 or
//!    later (L8508).

#[cfg(test)]
mod tests;

use crate::common::bodies::half_body;
use crate::common::looks::ENDS;
use crate::common::looks::HEIGHTS;
use crate::common::looks::SHARE;
use crate::common::looks::SIDES;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::number;
use contracts::model::BotKind;
use contracts::model::map::Area;
use contracts::model::map::Map;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Half;
use contracts::model::profiles::Start;
use geometry::solid::Shape;
use geometry::solid::Solid;
use geometry::solid::Surface;
use geometry::space::Point;

/// Reason for a bot that may leave its slope.
const LEAVES: &str = "a bot that flies along a slope leaves it at walls that are not across it, \
                                 because Aimbeast looks for walls to the side and above by itself";

/// Smallest part of a direction in another one that is the same.
const SAME: f64 = 0.9999;

/// The first version of the game whose bots look as far for walls as their ranges say. Older ones have a
/// fixed end of their look.
const EXACT_LOOKS: f64 = 1.9;

/// Longest way in centimetres that a bot gets to slow down before a wall.
const LONGEST_STOP: f64 = 600.0;

/// The movement of a bot along a slope.
#[derive(Debug, Clone, Copy)]
struct Slope {
    /// Part of its way that is level.
    level: f64,
    /// Part of its way that goes up or down.
    rise: f64,
    /// Whether it moves to the sides, or else ahead and back.
    is_sideways: bool,
    /// Whether the first half of its level movement comes with its way up, or else with that down.
    is_rising: bool,
    /// Distance from the middle of the bot to a wall across the slope at which it turns around.
    gap: f64,
}

impl Slope {
    /// Returns the one of a bot, if it flies along one.
    fn of(bot: &Bot) -> Option<Self> {
        let movement = &bot.character.movement;
        let flight = movement.flight?;
        let first = bot.patterns.first()?.value.first;
        let level = first.sideways.or(first.forward)?;
        let speed = movement.speed.hypot(flight.up_speed);
        let force = movement.acceleration.hypot(flight.up_acceleration);
        let is_slope = bot.keeps_view
            && movement.speed > 0.0
            && flight.up_speed > 0.0
            && first.sideways.is_none() != first.forward.is_none();
        let stop = (speed * speed / (2.0 * force)).min(LONGEST_STOP);
        let is_first = |start: Start| start.half == Half::There;
        is_slope.then_some(Self {
            level: movement.speed / speed,
            rise: flight.up_speed / speed,
            is_sideways: first.sideways.is_some(),
            is_rising: is_first(level) == is_first(first.upward?),
            gap: bot.character.hitbox.radius + stop,
        })
    }

    /// Returns the way of the first half of the level movement from a place, and the direction of its
    /// level part.
    fn way(&self, area: &Area) -> [Point; 2] {
        let [ahead, right, _] = area.rotation.axes();
        let level = if self.is_sideways {
            right * -1.0
        } else {
            ahead
        };
        let rise = if self.is_rising {
            self.rise
        } else {
            -self.rise
        };
        [level * self.level + Point::new(0.0, 0.0, rise), level]
    }

    /// Returns the size that a wall across the way from a place needs, so that both looks hit it.
    fn size(&self, area: &Area, solid: &Solid) -> Point {
        let [way, level] = self.way(area);
        let up = Point::new(0.0, 0.0, 1.0);
        let looks = [(level, self.level), (up, self.rise)];
        let axes = solid.rotation.axes();
        let from = area.position - solid.position;
        let size = [solid.size.x, solid.size.y, solid.size.z];
        let needed = [0, 1, 2].map(|index| {
            let axis = axes[index];
            if axis.dot(way).abs() > SAME {
                return size[index];
            }
            let looks = looks.map(|(look, part)| axis.dot(look).abs() * self.gap / part);
            let reach = looks[0].max(looks[1]) + axis.dot(from).abs() + self.gap;
            size[index].max(2.0 * reach)
        });
        Point::new(needed[0], needed[1], needed[2])
    }
}

/// Tells whether a solid is an invisible box across a way, and how far it is along the way.
fn across(solid: &Solid, from: Point, way: Point) -> Option<f64> {
    let is_box = solid.shape == Shape::Box && solid.surface == Surface::CharacterClip;
    let mut axes = solid.rotation.axes().into_iter();
    let is_across = is_box && axes.any(|axis| axis.dot(way).abs() > SAME);
    is_across.then(|| (solid.position - from).dot(way))
}

/// Returns the walls at both ends of the slope of a bot from each of its places with the sizes that they
/// need, or nothing if one is missing.
fn ends(map: &Map, name: &str, slope: Slope) -> Option<Vec<(usize, Point)>> {
    let mut found = Vec::new();
    let areas = map.areas(name);
    for area in areas {
        let [way, _] = slope.way(area);
        for side in [way, way * -1.0] {
            let solids = map.solids.iter().enumerate();
            let walls = solids.filter_map(|(index, solid)| {
                let distance = across(solid, area.position, side)?;
                (distance > slope.gap).then_some((index, distance))
            });
            let (index, _) = walls.min_by(|one, other| one.1.total_cmp(&other.1))?;
            found.push((index, slope.size(area, &map.solids[index])));
        }
    }
    (!areas.is_empty()).then_some(found)
}

/// Makes the walls at the ends of the slopes of a bot large enough. Tells whether the bot stays on them.
fn widen(map: &mut Map, name: &str, bot: &Bot) -> bool {
    let Some(slope) = Slope::of(bot) else {
        return true;
    };
    let Some(ends) = ends(map, name, slope) else {
        return false;
    };
    for (index, needed) in ends {
        let size = &mut map.solids[index].size;
        *size = Point::new(
            size.x.max(needed.x),
            size.y.max(needed.y),
            size.z.max(needed.z),
        );
    }
    true
}

/// Returns the records with which both parts of a bot turn around at once at the ends of its slope.
pub(crate) fn records(map: Option<&Map>, name: &str, bot: &Bot) -> Vec<NamedValue> {
    let found = Slope::of(bot).zip(map);
    let Some((slope, _)) = found.filter(|(slope, map)| ends(map, name, *slope).is_some()) else {
        return Vec::new();
    };
    let hitbox = &bot.character.hitbox;
    let level = slope.gap / slope.level - hitbox.radius;
    let height = slope.gap / slope.rise - half_body(hitbox);
    let sides = if slope.is_sideways {
        [level, 0.0]
    } else {
        [0.0, level]
    };
    let mut records = vec![("DisableWallDetection?", Value::Bool(false))];
    records.extend(SIDES.map(|key| (key, number(sides[0]))));
    records.extend(ENDS.map(|key| (key, number(sides[1]))));
    records.extend(HEIGHTS.map(|key| (key, number(height.max(0.0)))));
    records.push((SHARE, number(1.0)));
    records.push(("GameVersion", number(EXACT_LOOKS)));
    records
}

/// Returns the map with walls that are large enough at the ends of the slopes along which bots fly.
pub(crate) fn with_ends(mut map: Map, kinds: &[&BotKind], reasons: &mut Vec<&'static str>) -> Map {
    let bots = kinds
        .iter()
        .filter_map(|kind| Some((&kind.name, kind.profile.as_ref()?)));
    let mut stay = true;
    for (name, bot) in bots {
        stay &= widen(&mut map, name, &bot.value);
    }
    reasons.extend((!stay).then_some(LEAVES));
    map
}
