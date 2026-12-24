//! Splits the movement of bots that fly along the axes of a tilted spawn point into a level part and one up
//! and down, and divides a bot with several slopes into one kind for each (docs/porting-followup.md, C-073).

use super::profiles::Profiles;
use crate::model::map::{Area, SpawnGroup};
use crate::model::profiles::{Bot, Directions, Flight, Half, Pattern, Start, Swing};
use crate::model::space::{Point, Rotation};
use crate::model::{BotKind, Order, Scenario, Sourced};

/// Reason for a bot whose spawn points are tilted in different ways.
const DIFFERENT: &str = "its spawn points are tilted by different angles, along which it flies, so it flies level \
                         instead";

/// Reason for a bot that turns around at random times.
const APART: &str =
    "it flies along a slope, but its turns to the side and up or down come at different moments";

/// Reason for a bot whose first direction is random.
const MIRRORED: &str = "it flies along a slope, but may begin along the opposite one";

/// Reason for a bot with so many slopes that they are rounded.
const ROUNDED: &str =
    "it flies along slopes that are up to some degrees off, because each needs a bot of its own";

/// Steps in degrees to which the angles of slopes are rounded. The last one always leaves few enough.
const STEPS: [f64; 4] = [1.0, 2.0, 5.0, 10.0];

/// Longest step in degrees that nobody notices.
const FINE: f64 = 2.0;

/// Highest number of kinds into which a bot is divided.
const MOST_KINDS: usize = 40;

/// Smallest part of a direction that counts.
const PART: f64 = 0.02;

/// Time in seconds after which a bot that keeps its direction does so for its whole life.
const LONG: f64 = 60.0;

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
        let yaw = there.y.atan2(there.x).to_degrees();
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
pub(super) fn apply(profiles: &Profiles, scenario: &mut Scenario) {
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
        let mut sorted = STEPS.iter().map(sorted);
        let (step, all) = sorted.find(|(_, all)| all.len() <= MOST_KINDS)?;
        (all.len() > 1).then_some(Self {
            axis,
            is_random,
            is_reversed: starts == [Some(Half::Back)],
            is_rough: step > FINE,
            all,
        })
    }

    /// Divides a bot into one kind for each slope, and returns them with their spawn points.
    fn divide(&self, kind: &BotKind) -> (Vec<BotKind>, Vec<SpawnGroup>) {
        let places: usize = self.all.iter().map(|slope| slope.areas.len()).sum();
        let kinds = self.all.iter().map(|slope| BotKind {
            name: self.name(&kind.name, slope.angle),
            weight: kind.weight * slope.areas.len() as f64 / places as f64,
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
            0.0 => format!("{bot} (slope 0)"),
            up if up > 0.0 => format!("{bot} (slope {up} up)"),
            down => format!("{bot} (slope {} down)", -down),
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
        let caveats = tilt(&mut bot.value, self.axis, angle.to_radians().sin());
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
            let angle = way.z.clamp(-1.0, 1.0).asin().to_degrees();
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
    if ways.iter().any(|way| (way.z - rise).abs() > PART) {
        bot.caveats.push(DIFFERENT);
        return;
    }
    if rise.abs() < PART {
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
    let level = if level < PART { 0.0 } else { level };
    let movement = &mut bot.character.movement;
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
            first.returns |= own.there.min.min(own.back.min) >= LONG;
        }
        let start = *first;
        if level == 0.0 {
            (*swing, *first) = (None, None);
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

/// Tests for tilted spawn points.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::heights::pushed::samples::sphere;
    use crate::model::profiles::{First, Range};

    /// Returns a bot that first flies to the right with 1000 cm/s, at a spawn point with some roll.
    fn tilted(roll: f64) -> (Sourced<Bot>, Vec<Area>) {
        let mut bot = sphere();
        bot.keeps_view = true;
        bot.character.movement.speed = 1000.0;
        bot.character.movement.acceleration = 5000.0;
        let time = Range::new(99.0, 99.0);
        bot.patterns = vec![Sourced::unsourced(Pattern {
            weight: 1.0,
            sideways: Some(Swing {
                there: time,
                back: time,
                ..Swing::default()
            }),
            first: First {
                sideways: Some(Start {
                    half: Half::Back,
                    returns: false,
                }),
                ..First::default()
            },
            ..Pattern::default()
        })];
        let area = Area {
            rotation: Rotation::from_degrees(roll, 0.0, 30.0),
            ..Area::default()
        };
        let mut areas = vec![area];
        let mut bot = Sourced::unsourced(bot);
        split(&mut bot, &mut areas);
        (bot, areas)
    }

    /// A roll of 90 degrees leaves only the way up or down, and one of 30 degrees both parts.
    #[test]
    fn tilted_bots_fly_along_a_slope() {
        for (roll, level, height) in [
            (90.0, 0.0, 1000.0),
            (30.0, 866.0, 500.0),
            (150.0, 866.0, 500.0),
        ] {
            let right = Rotation::from_degrees(roll, 0.0, 30.0).axes()[1];
            let (bot, areas) = tilted(roll);
            let movement = &bot.value.character.movement;
            let flight = movement.flight.expect("it flies");
            assert!((movement.speed - level).abs() < 1.0, "{roll}");
            assert!((flight.up_speed - height).abs() < 1.0, "{roll}");
            let pattern = &bot.value.patterns[0].value;
            assert_eq!(pattern.sideways.is_some(), level > 0.0);
            let half = pattern.first.upward.expect("it is known").half;
            assert_eq!(half == Half::There, right.z > 0.0, "{roll}");
            assert_eq!(pattern.slope, Some(other(half)), "{roll}");
            let [_, now, up] = areas[0].rotation.axes();
            assert!((up.z - 1.0).abs() < 1e-9);
            assert!(
                level == 0.0 || now.dot(right) > 0.86,
                "{roll}: {now:?} {right:?}"
            );
            assert!(bot.caveats.is_empty());
        }
    }

    /// A bot that is faster back than ahead also flies faster in that direction.
    #[test]
    fn factors_of_directions_count_for_the_flight() {
        let mut bot = sphere();
        bot.character.movement.speed = 1000.0;
        bot.character.movement.directions.back = 2.0;
        for (rise, speeds) in [(0.5, [500.0, 1000.0]), (-0.5, [1000.0, 500.0])] {
            let mut bot = bot.clone();
            tilt(&mut bot, Axis::Forward, rise);
            let flight = bot.character.movement.flight.expect("it flies");
            assert_eq!([flight.up_speed, flight.down_speed], speeds);
        }
    }

    /// Nothing changes at a spawn point that stands upright.
    #[test]
    fn upright_bots_stay_the_same() {
        let (bot, _) = tilted(0.0);
        assert_eq!(bot.value.character.movement.speed, 1000.0);
        assert_eq!(bot.value.patterns[0].value.upward, None);
    }

    /// Returns a bot whose first direction is random or to its right, and the spawn points with some rolls.
    fn rolled(is_random: bool, rolls: &[f64]) -> (Bot, Vec<Area>) {
        let mut bot = tilted(0.0).0.value;
        if is_random {
            bot.patterns[0].value.first = First::default();
        }
        let areas = rolls.iter().map(|roll| Area {
            rotation: Rotation::from_degrees(*roll, 0.0, 30.0),
            ..Area::default()
        });
        (bot, areas.collect())
    }

    /// Returns the kinds into which such a bot is divided, with their spawn points.
    fn divided(is_random: bool, rolls: &[f64]) -> Option<(Vec<BotKind>, Vec<SpawnGroup>)> {
        let (bot, areas) = rolled(is_random, rolls);
        let kind = BotKind {
            name: "Bot".to_owned(),
            weight: 4.0,
            profile: Some(Sourced::unsourced(bot.clone())),
        };
        Slopes::of(&bot, &areas).map(|slopes| slopes.divide(&kind))
    }

    /// Returns the first direction of a kind from one of its spawn points, with its speed in cm/s.
    fn first_way(kind: &BotKind, area: &Area) -> Point {
        let bot = &kind.profile.as_ref().expect("it has a profile").value;
        let first = bot.patterns[0].value.first;
        let movement = &bot.character.movement;
        let side = |start: Option<Start>, there: f64| match start.map(|start| start.half) {
            Some(Half::There) => there,
            Some(Half::Back) => -there,
            None => 0.0,
        };
        let up = movement.flight.map_or(0.0, |flight| flight.up_speed);
        let level = area.rotation.axes()[1] * (side(first.sideways, -1.0) * movement.speed);
        level + Point::new(0.0, 0.0, side(first.upward, 1.0) * up)
    }

    /// Bots with several tilts become one kind for each angle, which appears as often as before.
    #[test]
    fn several_tilts_make_several_kinds() {
        let (kinds, groups) = divided(false, &[20.0, 0.0, 20.0, -40.0]).expect("it has slopes");
        let names: Vec<_> = kinds.iter().map(|kind| kind.name.as_str()).collect();
        assert_eq!(
            names,
            ["Bot (slope 40 up)", "Bot (slope 0)", "Bot (slope 20 down)"]
        );
        let weights: Vec<_> = kinds.iter().map(|kind| kind.weight).collect();
        assert_eq!(weights, [1.0, 1.0, 2.0]);
        for (kind, group) in kinds.iter().zip(&groups) {
            assert_eq!(group.bots, [kind.name.as_str()]);
            assert_eq!(group.areas.len() as f64, kind.weight);
            let up = first_way(kind, &group.areas[0]).z;
            assert_eq!(kind.name.ends_with("up)"), up > 1.0, "{} {up}", kind.name);
        }
    }

    /// If the first direction is random, a kind begins at each spawn point along both of its ways.
    #[test]
    fn random_starts_make_a_kind_for_each_way() {
        let (kinds, groups) = divided(true, &[20.0, -20.0, 90.0]).expect("it has slopes");
        let places = kinds.iter().zip(&groups);
        let ways = places.flat_map(|(kind, group)| {
            let areas = group.areas.iter();
            areas.map(|area| first_way(kind, area)).collect::<Vec<_>>()
        });
        let ways: Vec<_> = ways.collect();
        assert_eq!(ways.len(), 6);
        assert_eq!(kinds.len(), 4);
        for roll in [20.0, -20.0, 90.0] {
            let right = Rotation::from_degrees(roll, 0.0, 30.0).axes()[1] * 1000.0;
            for wanted in [right, right * -1.0] {
                let found = ways.iter().any(|way| (*way - wanted).length() < 1.0);
                assert!(found, "{roll}: {wanted:?} {ways:?}");
            }
        }
    }

    /// A bot with one slope and a known first direction stays one kind, as does one whose random halves
    /// differ.
    #[test]
    fn single_slopes_are_not_divided() {
        assert!(divided(false, &[20.0, 20.0]).is_none());
        assert!(divided(true, &[0.0, 0.0]).is_none());
        let (mut bot, areas) = rolled(true, &[20.0, 40.0]);
        let swing = bot.patterns[0].value.sideways.as_mut();
        swing.expect("it moves").there = Range::new(1.0, 1.0);
        assert_eq!(Slopes::of(&bot, &areas), None);
    }

    /// Many angles are rounded, so that there are never too many kinds.
    #[test]
    fn many_tilts_are_rounded() {
        let rolls: Vec<_> = (-90..=90).map(f64::from).collect();
        let (bot, areas) = rolled(false, &rolls);
        let slopes = Slopes::of(&bot, &areas).expect("it has slopes");
        assert_eq!(slopes.all.len(), 37);
        assert!(slopes.is_rough);
    }
}
