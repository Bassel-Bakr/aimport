//! Tests for bots that fly along slopes. `core/tests/conversions/rides.rs` plays them.

use super::*;
use contracts::scenario::Sourced;
use contracts::scenario::map::SpawnGroup;
use contracts::scenario::profiles::{First, Flight, Start, WallTurn};
use geometry::maths::Maths;
use geometry::space::Rotation;
use physics::heights::pushed::samples::sphere;

/// Returns a bot that flies to its right and up with 1800 cm/s, so many degrees above the level.
fn climber(angle: f64, acceleration: f64) -> Bot {
    let [rise, level] = [angle.to_radians().sine(), angle.to_radians().cosine()];
    let start = |half| {
        Some(Start {
            half,
            returns: true,
        })
    };
    let mut bot = sphere();
    bot.keeps_view = true;
    bot.character.movement.speed = 1800.0 * level;
    bot.character.movement.acceleration = acceleration * level;
    bot.character.movement.flight = Some(Flight {
        up_speed: 1800.0 * rise,
        down_speed: 1800.0 * rise,
        up_acceleration: acceleration * rise,
        down_acceleration: acceleration * rise,
        ..Flight::default()
    });
    let swing = Some(Swing {
        there: Range::new(99.0, 99.0),
        back: Range::new(99.0, 99.0),
        ..Swing::default()
    });
    bot.patterns = vec![Sourced::unsourced(Pattern {
        sideways: swing,
        upward: swing,
        slope: Some(Half::Back),
        walls: Some(WallTurn {
            delay: Range::default(),
            speed: None,
            gap: 0.0,
            ahead: false,
        }),
        first: First {
            sideways: start(Half::Back),
            upward: start(Half::There),
            ..First::default()
        },
        ..Pattern::default()
    })];
    bot
}

/// Returns a map with a small invisible wall across the slope at each end, 18 m from the bot.
fn small_walls(angle: f64) -> Map {
    let [rise, level] = [angle.to_radians().sine(), angle.to_radians().cosine()];
    let wall = |side: f64| Solid {
        shape: Shape::Box,
        position: Point::new(0.0, level, rise) * (1800.0 * side),
        rotation: Rotation::from_degrees(-angle, 0.0, 0.0),
        size: Point::new(200.0, 10.0, 200.0),
        surface: Surface::CharacterClip,
    };
    Map {
        solids: vec![wall(1.0), wall(-1.0)],
        spawn_groups: vec![SpawnGroup {
            bots: vec!["A".to_owned()],
            areas: vec![Area::default()],
            path: None,
        }],
        ..Map::default()
    }
}

/// Returns how far a wall is in a direction, if a look hits it.
fn look(wall: &Solid, from: Point, way: Point) -> Option<f64> {
    let size = [wall.size.x, wall.size.y, wall.size.z];
    let (mut near, mut far) = (0.0_f64, f64::MAX);
    for (axis, size) in wall.rotation.axes().into_iter().zip(size) {
        let [place, part] = [axis.dot(from - wall.position), axis.dot(way)];
        let ends = [-1.0, 1.0].map(|side| (side * size / 2.0 - place) / part);
        near = near.max(ends[0].min(ends[1]));
        far = far.min(ends[0].max(ends[1]));
    }
    (near <= far).then_some(near)
}

/// Returns how a bot keeps its parts together on a map.
fn lead(bot: &Bot, map: &Map) -> Option<Lead> {
    Lead::of(bot, map.areas("A"), map, &Obstacles::of(map))
}

/// The part leads that sees the walls more directly. A bot that waits for a hit is led by its flight.
#[test]
fn the_part_that_sees_the_walls_leads() {
    for (angle, waits, part) in [
        (5.0, false, Part::Level),
        (40.0, false, Part::Level),
        (50.0, false, Part::Upright),
        (85.0, false, Part::Upright),
        (5.0, true, Part::Upright),
    ] {
        let mut bot = climber(angle, 25_600.0);
        bot.waits = waits;
        let found = lead(&bot, &small_walls(angle)).map(|lead| lead.part);
        assert_eq!(found, Some(part), "{angle} {waits}");
    }
}

/// The leading look hits its wall as soon as the bot has only the way left that it needs to slow down, for steep and shallow slopes. The other part looks for nothing.
#[test]
fn looks_end_where_the_bot_has_to_turn() {
    for angle in [5.0, 20.0, 45.0, 70.0, 85.0] {
        for acceleration in [25_600.0, 5_000.0] {
            let bot = climber(angle, acceleration);
            let kind = BotKind {
                profile: Some(Sourced::unsourced(bot.clone())),
                ..crate::spawn::samples::kind("A", 0.0)
            };
            let map = with_ends(small_walls(angle), &[&kind], &mut Vec::new());
            let own = lead(&bot, &map).expect("it sees both walls");
            let slope = Slope::of(&bot).expect("it flies along one");
            for way in slope.ways(&Area::default()) {
                let index = usize::from(match own.part {
                    Part::Level => !way.is_first,
                    Part::Upright => way.along.z < 0.0,
                });
                let direction = match own.part {
                    Part::Level => way.level,
                    Part::Upright => Point::new(0.0, 0.0, way.along.z.signum()),
                };
                let size = match own.part {
                    Part::Level => slope.size[0],
                    Part::Upright => slope.size[1],
                };
                let (far, _) = slope
                    .turn(&way, &Obstacles::of(&map))
                    .expect("a wall is there");
                let place = way.along * far + direction * size;
                let found = map
                    .solids
                    .iter()
                    .find_map(|wall| look(wall, place, direction));
                let found = found.expect("the wall is large enough");
                assert!(
                    (found - own.ranges[index]).abs() < 1e-6,
                    "{angle} {acceleration}: {found} {own:?}"
                );
            }
        }
    }
}

/// With a level floor at one end and an upright wall at the other one, no single look sees both. The map stays as it is, and the report says that the bot leaves its slope.
#[test]
fn a_floor_and_a_wall_lead_nobody() {
    let bot = climber(45.0, 25_600.0);
    let mut map = small_walls(45.0);
    for (solid, place) in map.solids.iter_mut().zip([
        Point::new(0.0, 1000.0, 1000.0),
        Point::new(0.0, -1000.0, -1000.0),
    ]) {
        solid.position = place;
        solid.rotation = Rotation::default();
        solid.surface = Surface::Wall;
    }
    map.solids[0].size = Point::new(1000.0, 10.0, 1000.0);
    map.solids[1].size = Point::new(1000.0, 1000.0, 10.0);
    assert_eq!(lead(&bot, &map), None);
    let kind = BotKind {
        profile: Some(Sourced::unsourced(bot)),
        ..crate::spawn::samples::kind("A", 0.0)
    };
    let mut reasons = Vec::new();
    assert_eq!(with_ends(map.clone(), &[&kind], &mut reasons), map);
    assert_eq!(reasons, [LEAVES]);
}

/// A flight that follows is sent nowhere, so that its turns up and down take equally long.
#[test]
fn flights_that_follow_are_sent_nowhere() {
    let own = lead(&climber(5.0, 25_600.0), &small_walls(5.0)).expect("it is led");
    let event = own.event();
    assert_eq!(event.names, ["ON DIRECTION CHANGED (L/R)", "FLY UP/DOWN"]);
    assert_eq!(event.power, Some(Range::new(0.0, 0.0)));
    let records = own.records();
    let shortest = records
        .iter()
        .find(|(name, _)| *name == "MinimumDistanceThreshold");
    assert_eq!(shortest.map(|(_, value)| value), Some(&number(0.0)));
}
