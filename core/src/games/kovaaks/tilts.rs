//! Splits the movement of bots that fly along the axes of a tilted spawn point into a level part and one up
//! and down (docs/porting-followup.md, C-073).

use super::profiles::Profiles;
use crate::model::map::Area;
use crate::model::profiles::{Bot, Flight, Half, Pattern, Start, Swing};
use crate::model::space::{Point, Rotation};
use crate::model::{Scenario, Sourced};

/// Reason for a bot whose spawn points are tilted in different ways.
const DIFFERENT: &str = "its spawn points are tilted by different angles, along which it flies, so it flies level \
                         instead";

/// Reason for a bot that turns around at random times.
const APART: &str =
    "it flies along a slope, but its turns to the side and up or down come at different moments";

/// Reason for a bot whose first direction is random.
const MIRRORED: &str = "it flies along a slope, but may begin along the opposite one";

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

    /// Returns the movement of a pattern along this axis with its first direction.
    fn parts(self, pattern: &mut Pattern) -> (&mut Option<Swing>, &mut Option<Start>) {
        match self {
            Self::Sideways => (&mut pattern.sideways, &mut pattern.first.sideways),
            Self::Forward => (&mut pattern.forward, &mut pattern.first.forward),
        }
    }
}

/// Splits the movement of each bot that keeps the view of a tilted spawn point and flies along it.
pub(super) fn apply(profiles: &Profiles, scenario: &mut Scenario) {
    let Some(map) = &mut scenario.geometry else {
        return;
    };
    for kind in &mut scenario.bots.value.kinds {
        let Some(bot) = &mut kind.profile else {
            continue;
        };
        let groups = map.value.spawn_groups.iter_mut();
        let mut groups = groups.filter(|group| group.bots.contains(&kind.name));
        let Some(group) = groups.next() else {
            continue;
        };
        let body = profiles.character(&bot.value.character.name);
        if follows(&bot.value) && body.flag("FlightObeysPitch") {
            split(bot, &mut group.areas);
        }
    }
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
    let [speed, acceleration] =
        [movement.speed, movement.acceleration].map(|value| value * rise.abs());
    movement.flight = Some(Flight {
        up_speed: speed,
        down_speed: speed,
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

    /// Nothing changes at a spawn point that stands upright.
    #[test]
    fn upright_bots_stay_the_same() {
        let (bot, _) = tilted(0.0);
        assert_eq!(bot.value.character.movement.speed, 1000.0);
        assert_eq!(bot.value.patterns[0].value.upward, None);
    }
}
