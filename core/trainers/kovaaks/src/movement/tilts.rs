//! Splits the movement of bots that fly along the axes of a tilted spawn point into a level part and one up
//! and down, and divides a bot with several slopes into one kind for each (docs/porting-followup.md, C-073).

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::file::profiles::Profiles;
use contracts::scenario::map::{Area, SpawnGroup};
use contracts::scenario::profiles::{Bot, Directions, Flight, Half, Pattern, Start, Swing};
use contracts::scenario::{BotKind, Order, Scenario, Sourced};
use geometry::maths::Maths;
use geometry::space::{Point, Rotation};

/// Reason for a bot whose spawn points are tilted in different ways.
const DIFFERENT: &str = "its spawn points are tilted by different angles, along which it flies, so it flies level \
                         instead";

/// Reason for a bot that turns around at random times.
const APART: &str =
    "it flies along a slope, but its turns to the side and up or down come at different moments";

/// Reason for a bot whose first direction is random.
const MIRRORED: &str = "it flies along a slope, but may begin along the opposite one";

/// What stands between the name of a bot and the slope along which it flies.
const SLOPE: &str = " (slope ";

/// Returns the name that a bot has in the file, without a slope along which it flies.
pub(crate) fn own_name(name: &str) -> &str {
    name.rsplit_once(SLOPE).map_or(name, |(own, _)| own)
}

/// Reason for a bot with so many slopes that they are rounded.
const ROUNDED: &str =
    "it flies along slopes that are up to some degrees off, because each needs a bot of its own";

/// The movement that a bot makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Axis {
    /// To the left and to the right.
    Sideways,
    /// Ahead and back.
    Forward,
}

impl Axis {
    /// Returns the only one of all patterns of a bot, if there is one.
    fn of(patterns: &[Sourced<Pattern>]) -> Option<Self> {
        let all = |has: fn(&Pattern) -> bool| patterns.iter().all(|pattern| has(&pattern.value));
        if all(|it| it.sideways.is_some() && it.forward.is_none()) {
            Some(Self::Sideways)
        } else if all(|it| it.forward.is_some() && it.sideways.is_none()) {
            Some(Self::Forward)
        } else {
            None
        }
    }

    /// Returns the direction of the first half of the movement for somebody who is turned like this.
    fn there(self, rotation: Rotation) -> Point {
        let [ahead, right, _] = rotation.axes();
        match self {
            Self::Sideways => right * -1.0,
            Self::Forward => ahead,
        }
    }

    /// Returns the turn of somebody who stands upright and whose first half leads in the level part of a
    /// direction.
    fn upright(self, there: Point) -> Rotation {
        let yaw = there.y.arctangent_over(there.x).to_degrees();
        let yaw = match self {
            Self::Sideways => yaw + 90.0,
            Self::Forward => yaw,
        };
        Rotation::from_degrees(0.0, 0.0, yaw)
    }

    /// Returns the factors of the speed in both halves of the movement.
    fn factors(self, directions: &Directions) -> [f64; 2] {
        match self {
            Self::Sideways => [directions.sideways; 2],
            Self::Forward => [1.0, directions.back],
        }
    }

    /// Returns the first direction of a pattern along this axis, if it is known.
    fn start(self, pattern: &Pattern) -> Option<Half> {
        let first = match self {
            Self::Sideways => pattern.first.sideways,
            Self::Forward => pattern.first.forward,
        };
        first.map(|start| start.half)
    }

    /// Tells whether both halves of the movement of a pattern along this axis last equally long.
    fn is_even(self, pattern: &Pattern) -> bool {
        let swing = match self {
            Self::Sideways => pattern.sideways,
            Self::Forward => pattern.forward,
        };
        swing.is_some_and(|swing| swing.there == swing.back)
    }

    /// Returns the movement of a pattern along this axis with its first direction.
    fn parts(self, pattern: &mut Pattern) -> (&mut Option<Swing>, &mut Option<Start>) {
        match self {
            Self::Sideways => (&mut pattern.sideways, &mut pattern.first.sideways),
            Self::Forward => (&mut pattern.forward, &mut pattern.first.forward),
        }
    }
}

/// Splits the movement of each bot that keeps the view of a tilted spawn point and flies along it. The only
/// target is divided if it has several slopes.
pub(crate) fn apply(profiles: &Profiles, scenario: &mut Scenario) {
    let Some(map) = &mut scenario.geometry else {
        return;
    };
    let bots = &mut scenario.bots.value;
    let targets = bots.kinds.iter().filter(|kind| is_target(kind)).count();
    let is_free = targets == 1 && bots.order != Order::InTurn;
    for kind in std::mem::take(&mut bots.kinds) {
        let may_divide = is_free && is_target(&kind);
        let new = lean(profiles, &mut map.value.spawn_groups, kind, may_divide);
        if new.len() > 1 {
            bots.order = Order::Random;
        }
        bots.kinds.extend(new);
    }
}

/// Tells whether a bot is a target, not only a helper.
fn is_target(kind: &BotKind) -> bool {
    let bot = kind.profile.as_ref();
    bot.is_some_and(|bot| !bot.value.is_helper)
}

/// Returns what takes the place of a bot: the bot itself with its movement split if it flies along a slope,
/// or one kind for each of its slopes if it may be divided.
fn lean(
    profiles: &Profiles,
    groups: &mut Vec<SpawnGroup>,
    mut kind: BotKind,
    may_divide: bool,
) -> Vec<BotKind> {
    let mut all = groups.iter().enumerate();
    let index = all.find_map(|(index, group)| group.bots.contains(&kind.name).then_some(index));
    let Some((index, bot)) = index.zip(kind.profile.as_mut()) else {
        return vec![kind];
    };
    let body = profiles.character(&bot.value.character.name);
    if !follows(&bot.value) || !body.flag("FlightObeysPitch") {
        return vec![kind];
    }
    if may_divide && let Some(slopes) = Slopes::of(&bot.value, &groups[index].areas) {
        groups[index].bots.retain(|name| *name != kind.name);
        let (kinds, new) = slopes.divide(&kind);
        groups.retain(|group| !group.bots.is_empty());
        groups.extend(new);
        return kinds;
    }
    split(bot, &mut groups[index].areas);
    vec![kind]
}

/// A slope along which a bot flies from some of its spawn points.
#[derive(Debug, Clone, PartialEq)]
struct Slope {
    /// Angle in degrees by which the first half of the movement leads up, or down if it is negative.
    angle: f64,
    /// Spawn points that stand upright, so that the level part of the first half of the movement leads along
    /// the slope.
    areas: Vec<Area>,
}

/// The slopes of a bot whose spawn points are tilted by different angles, or that begins in a random
/// direction.
#[derive(Debug, Clone, PartialEq)]
struct Slopes {
    /// The movement that leads along them.
    axis: Axis,
    /// Whether the first direction is random.
    is_random: bool,
    /// Whether the bot begins with the second half of its movement.
    is_reversed: bool,
    /// Whether the angles are so far off that the report has to say it.
    is_rough: bool,
    /// The slopes, at least one.
    all: Vec<Slope>,
}

impl Slopes {
    /// Returns those of a bot with these spawn points, if it has several and all of its patterns begin alike.
    fn of(bot: &Bot, areas: &[Area]) -> Option<Self> {
        let axis = Axis::of(&bot.patterns)?;
        let starts = bot
            .patterns
            .iter()
            .map(|pattern| axis.start(&pattern.value));
        let mut starts = starts.collect::<Vec<_>>();
        starts.dedup();
        let is_random = starts == [None];
        let is_even = bot.patterns.iter().all(|it| axis.is_even(&it.value));
        if starts.len() != 1 || (is_random && !is_even) {
            return None;
        }
        let ways = areas.iter().map(|area| (*area, axis.there(area.rotation)));
        let ways = ways.collect::<Vec<_>>();
        let sorted = |step: &f64| (*step, sort(axis, &ways, is_random, *step));
        let mut sorted = KOVAAKS.movement_tilts.steps.iter().map(sorted);
        let (step, all) = sorted.find(|(_, all)| all.len() <= KOVAAKS.movement_tilts.most_kinds)?;
        (all.len() > 1).then_some(Self {
            axis,
            is_random,
            is_reversed: starts == [Some(Half::Back)],
            is_rough: step > KOVAAKS.movement_tilts.fine,
            all,
        })
    }

    /// Divides a bot into one kind for each slope, and returns them with their spawn points.
    fn divide(&self, kind: &BotKind) -> (Vec<BotKind>, Vec<SpawnGroup>) {
        let places: usize = self.all.iter().map(|slope| slope.areas.len()).sum();
        let share = |weight: f64, slope: &Slope| weight * slope.areas.len() as f64 / places as f64;
        let kinds = self.all.iter().map(|slope| BotKind {
            name: self.name(&kind.name, slope.angle),
            weight: share(kind.weight, slope),
            places: kind
                .places
                .iter()
                .map(|weight| share(*weight, slope))
                .collect(),
            profile: kind.profile.as_ref().map(|bot| self.bot(bot, slope.angle)),
        });
        let kinds: Vec<_> = kinds.collect();
        let pairs = kinds.iter().zip(&self.all);
        let groups = pairs.map(|(kind, slope)| SpawnGroup {
            bots: vec![kind.name.clone()],
            areas: slope.areas.clone(),
            path: None,
        });
        let groups = groups.collect();
        (kinds, groups)
    }

    /// Returns the name of the kind that a bot gets for a slope. It says where the kind first flies.
    fn name(&self, bot: &str, angle: f64) -> String {
        let first = if self.is_reversed { -angle } else { angle };
        match first {
            0.0 => format!("{bot}{SLOPE}0)"),
            up if up > 0.0 => format!("{bot}{SLOPE}{up} up)"),
            down => format!("{bot}{SLOPE}{} down)", -down),
        }
    }

    /// Returns a bot whose first half leads so many degrees up.
    fn bot(&self, bot: &Sourced<Bot>, angle: f64) -> Sourced<Bot> {
        let mut bot = bot.clone();
        bot.caveats.extend(self.is_rough.then_some(ROUNDED));
        if angle == 0.0 {
            return bot;
        }
        for pattern in bot.value.patterns.iter_mut().filter(|_| self.is_random) {
            let (_, first) = self.axis.parts(&mut pattern.value);
            *first = Some(Start {
                half: Half::There,
                returns: true,
            });
        }
        let caveats = tilt(&mut bot.value, self.axis, angle.to_radians().sine());
        bot.caveats.extend(caveats);
        bot
    }
}

/// Sorts spawn points by the angle at which the first half of the movement leads from them, rounded to a
/// step in degrees. If the first direction is random, each spawn point also gets the opposite way.
fn sort(axis: Axis, ways: &[(Area, Point)], is_random: bool, step: f64) -> Vec<Slope> {
    let mut slopes: Vec<Slope> = Vec::new();
    for (area, there) in ways {
        let sides = if is_random { &[1.0, -1.0][..] } else { &[1.0] };
        for side in sides {
            let way = *there * *side;
            let angle = way.z.clamp(-1.0, 1.0).arcsine().to_degrees();
            let angle = (angle / step).round() * step;
            let rotation = axis.upright(way);
            let area = Area { rotation, ..*area };
            match slopes.iter_mut().find(|slope| slope.angle == angle) {
                Some(slope) => slope.areas.push(area),
                None => slopes.push(Slope {
                    angle,
                    areas: vec![area],
                }),
            }
        }
    }
    slopes.sort_by(|one, other| one.angle.total_cmp(&other.angle));
    slopes
}

/// Tells whether a bot flies along the axes of its spawn point.
fn follows(bot: &Bot) -> bool {
    let movement = &bot.character.movement;
    bot.keeps_view && movement.flight.is_some() && bot.moves_level()
}

/// Splits the movement of a bot if all of its spawn points are tilted alike, and stands them upright.
fn split(bot: &mut Sourced<Bot>, areas: &mut [Area]) {
    let Some(axis) = Axis::of(&bot.value.patterns) else {
        return;
    };
    let ways = areas.iter().map(|area| axis.there(area.rotation));
    let ways: Vec<_> = ways.collect();
    let rise = ways[0].z;
    if ways
        .iter()
        .any(|way| (way.z - rise).abs() > KOVAAKS.movement_tilts.part)
    {
        bot.caveats.push(DIFFERENT);
        return;
    }
    if rise.abs() < KOVAAKS.movement_tilts.part {
        return;
    }
    let caveats = tilt(&mut bot.value, axis, rise);
    bot.caveats.extend(caveats);
    for (area, way) in areas.iter_mut().zip(ways) {
        area.rotation = axis.upright(way);
    }
}

/// Gives a bot a part of its movement up and down instead, for a first half that rises so much for each
/// centimetre. Returns what is not the same.
fn tilt(bot: &mut Bot, axis: Axis, rise: f64) -> Vec<&'static str> {
    let level = (1.0 - rise * rise).max(0.0).sqrt();
    let level = if level < KOVAAKS.movement_tilts.part {
        0.0
    } else {
        level
    };
    let movement = &mut bot.character.movement;
    let flight = movement.divide().and(movement.flight).unwrap_or_default();
    let acceleration = movement.acceleration * rise.abs();
    let factors = axis.factors(&movement.directions);
    let [there, back] = factors.map(|factor| movement.speed * factor * rise.abs());
    let [up_speed, down_speed] = if rise > 0.0 {
        [there, back]
    } else {
        [back, there]
    };
    movement.flight = Some(Flight {
        up_speed,
        down_speed,
        up_acceleration: acceleration,
        down_acceleration: acceleration,
        ..flight
    });
    movement.speed *= level;
    movement.acceleration *= if level > 0.0 { level } else { 1.0 };
    let mut caveats = Vec::new();
    for pattern in &mut bot.patterns {
        let (swing, first) = axis.parts(&mut pattern.value);
        let Some(own) = *swing else {
            continue;
        };
        if let Some(first) = first.as_mut() {
            first.returns |= own.there.min.min(own.back.min) >= KOVAAKS.movement_tilts.long;
        }
        let start = *first;
        if level == 0.0 {
            (*swing, *first) = (None, None);
            if let Some(renewal) = &mut pattern.value.renewal {
                renewal.returns = [renewal.returns[axis as usize]; 2];
            }
        } else {
            let varies = own.there.min < own.there.max || own.back.min < own.back.max;
            caveats.extend(varies.then_some(APART));
            caveats.extend(start.is_none().then_some(MIRRORED));
        }
        pattern.value.upward = Some(if rise > 0.0 { own } else { swapped(own) });
        pattern.value.slope = slope(&pattern.value, axis, rise);
        pattern.value.first.upward = start.map(|start| Start {
            half: if rise > 0.0 {
                start.half
            } else {
                other(start.half)
            },
            ..start
        });
    }
    caveats.dedup();
    caveats
}

/// Returns the half of the way up and down that comes with the first half of the other part. A bot that only
/// moves up and down needs none if walls would not turn it around.
fn slope(pattern: &Pattern, axis: Axis, rise: f64) -> Option<Half> {
    let turns = axis == Axis::Sideways || pattern.walls.is_some_and(|walls| walls.ahead);
    let half = if rise > 0.0 { Half::There } else { Half::Back };
    (turns || pattern.has_direction()).then_some(half)
}

/// Returns a movement whose halves change places.
fn swapped(swing: Swing) -> Swing {
    Swing {
        there: swing.back,
        back: swing.there,
        ..swing
    }
}

/// Returns the other half of a movement.
fn other(half: Half) -> Half {
    match half {
        Half::There => Half::Back,
        Half::Back => Half::There,
    }
}
