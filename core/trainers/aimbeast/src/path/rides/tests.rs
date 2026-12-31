//! Tests for bots that ride along their paths (docs/porting-followup.md, C-051).

use super::*;
use crate::spawn::samples::kind;
use geometry::solid::{Shape, Solid, Surface};

/// Returns a trip that leads 10 cm to the right in each step of 0.05 s. The bot appears so many seconds after the begin of the run.
fn trip(begin: f64) -> Trip {
    let places = (0..21).map(|step| Point::new(10.0 * f64::from(step), 0.0, 500.0));
    Trip {
        places: places.collect(),
        step: 0.05,
        loose: 0.2,
        look: 0.1,
        begin,
    }
}

/// The block is below the feet at first, and its first way leads over two steps, because its timer only ends after the first one.
#[test]
fn blocks_are_in_step_after_their_first_way() {
    let bot = kind("Bot", 0.0).profile.expect("it has one").value;
    let ride = along(&trip(0.0), &bot, &Obstacles::default(), 1.0).expect("it has places");
    let left = |block: &Block| block.position.x - ride.first.position.x;
    assert_eq!(ride.step, 0.1);
    assert!((ride.way - (0.1 - 1.0 / 30.0)).abs() < 1e-9);
    assert_eq!(ride.places.len(), 10);
    let ways: Vec<_> = ride.places.iter().map(left).collect();
    assert!(
        (ways[0] - 40.0).abs() < 1e-9 && (ways[8] - 200.0).abs() < 1e-9,
        "{ways:?}"
    );
}

/// A bot that appears later stays at its place until then.
#[test]
fn blocks_wait_for_bots_that_appear_later() {
    let bot = kind("Bot", 0.0).profile.expect("it has one").value;
    let ride = along(&trip(0.2), &bot, &Obstacles::default(), 1.0).expect("it has places");
    assert_eq!(ride.places[0].position, ride.first.position);
    assert!(ride.places[1].position.x > ride.first.position.x);
}

/// Returns a wall with its middle and its size.
fn wall(position: Point, size: Point) -> Solid {
    Solid {
        shape: Shape::Box,
        position,
        rotation: Rotation::default(),
        size,
        surface: Surface::Wall,
    }
}

/// Where the floor is closer below a bot than a walker can float, the bot is as high above it as a walker can float. So it stands on its block and not on that.
#[test]
fn blocks_are_above_the_floor() {
    let bot = kind("Bot", 0.0).profile.expect("it has one").value;
    let half = bot.character.hitbox.height / 2.0;
    let floor = wall(
        Point::new(100.0, 0.0, 500.0 - half - 5.0),
        Point::new(1000.0, 1000.0, 10.0),
    );
    let ride = along(&trip(0.0), &bot, &Obstacles::new([&floor]), 1.0);
    let ride = ride.expect("nothing is in the way");
    assert!((ride.start.z - 502.4).abs() < 0.2, "{:?}", ride.start);
    let top = ride.first.position.z + 2.0 * bot.character.hitbox.radius;
    assert!(top > 500.0 - half, "{top}");
}

/// Where a way cuts into the edge of a wall, its ends are farther away from that by as much.
#[test]
fn ways_lead_around_edges() {
    let bot = kind("Bot", 0.0).profile.expect("it has one").value;
    let radius = bot.character.hitbox.radius;
    let edge = wall(
        Point::new(100.0, 100.0 + radius - 3.0, 500.0),
        Point::new(5.0, 200.0, 1000.0),
    );
    let ride = along(&trip(0.0), &bot, &Obstacles::new([&edge]), 1.0);
    let ride = ride.expect("it gets past the edge");
    let least = ride.places.iter().map(|it| it.position.y);
    let least = least.fold(f64::INFINITY, f64::min) - ride.first.position.y;
    assert!((-radius..-3.0).contains(&least), "{least}");
}

/// A bot that slides along a wall is so close to it that rounding decides whether it touches it. On its block, it keeps the distance that the engine keeps from everything, so that nothing takes a part of its way.
#[test]
fn ways_keep_away_from_walls() {
    let bot = kind("Bot", 0.0).profile.expect("it has one").value;
    let radius = bot.character.hitbox.radius;
    let side = wall(
        Point::new(100.0, 50.0 + radius + 0.001, 500.0),
        Point::new(1000.0, 100.0, 1000.0),
    );
    let ride = along(&trip(0.0), &bot, &Obstacles::new([&side]), 1.0);
    let ride = ride.expect("nothing is in the way");
    let [apart, _] = PHYSICS.ground.back;
    let start = ride.first.position.y - ride.start.y;
    let blocks = std::iter::once(&ride.first).chain(&ride.places);
    for block in blocks {
        let middle = block.position.y - start;
        assert!((-0.15..=0.002 - apart).contains(&middle), "{middle}");
    }
}

/// Nothing carries a bot through a wall.
#[test]
fn walls_end_rides() {
    let bot = kind("Bot", 0.0).profile.expect("it has one").value;
    let wall = wall(
        Point::new(100.0, 0.0, 500.0),
        Point::new(5.0, 1000.0, 1000.0),
    );
    let ride = along(&trip(0.0), &bot, &Obstacles::new([&wall]), 1.0);
    assert_eq!(ride, None);
}

/// A bot that appears in a wall begins where the game puts it, also if that is farther away than its radius.
#[test]
fn bots_in_walls_begin_beside_them() {
    let bot = kind("Bot", 0.0).profile.expect("it has one").value;
    let radius = bot.character.hitbox.radius;
    let wall = wall(
        Point::new(-1.5 * radius, 0.0, 500.0),
        Point::new(4.0 * radius, 1000.0, 1000.0),
    );
    let ride = along(&trip(0.0), &bot, &Obstacles::new([&wall]), 1.0).expect("it gets out");
    assert!(ride.start.x > 1.4 * radius, "{:?}", ride.start);
}
