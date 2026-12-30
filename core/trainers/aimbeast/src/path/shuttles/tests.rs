//! Tests for bots that glide along a line (docs/porting-followup.md, C-051).

use super::*;
use crate::common::blocks::Block;
use crate::spawn::samples::kind;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::Rotation;

/// The longest frame of the game.
const LONGEST: f64 = 1.0 / 60.0;

/// Returns the line of a bot that begins in its middle, goes up or down first, and needs 2.05 s from one turn to the next one for 3,600 cm at 1,800 cm a second.
fn line(goes_up: bool) -> Line {
    let half = Point::new(0.0, 1080.0, if goes_up { 1440.0 } else { -1440.0 });
    let start = Point::new(3000.0, 0.0, 3000.0);
    Line {
        start,
        ends: [start + half, start - half],
        first: 1.2,
        time: 2.05,
        speed: 1800.0,
        loose: 0.1,
    }
}

/// Returns the blocks of a line without anything around it.
fn glide(line: &Line) -> [Ride; 2] {
    let bot = kind("Bot", 0.0).profile.expect("it has one").value;
    super::glide(line, &bot, &Obstacles::default(), 1.0).expect("nothing is in the way")
}

/// Returns where the bot is on a block, seen from the start of a line.
fn away(ride: &Ride, block: &Block, line: &Line) -> Point {
    let start = under(
        line.start,
        &kind("Bot", 0.0).profile.expect("it has one").value,
    );
    assert_eq!(ride.start, line.start);
    block.position - start.position
}

/// Tells whether two places are the same but for the small step between both blocks.
fn is_at(place: Point, wanted: Point) -> bool {
    (place - wanted).length() < 0.2
}

/// A bot that goes up first gets to the upper end and back to the lower one on the first block, in three equal steps, and the second one waits there. A block that waits at the upper end would be in the way from below.
#[test]
fn the_second_block_takes_over_at_the_lower_end() {
    let line = line(true);
    let [to, on] = glide(&line);
    let half = line.ends[0] - line.start;
    let places: Vec<_> = to.places.iter().map(|it| away(&to, it, &line)).collect();
    assert_eq!(places.len(), 3);
    assert!(is_at(places[0], half) && is_at(places[1], Point::default()));
    assert!(is_at(places[2], half * -1.0));
    assert!(is_at(away(&on, &on.first, &line), half * -1.0));
    assert!(is_at(away(&on, &on.places[0], &line), half));
    assert!(is_at(away(&on, &on.places[1], &line), half * -1.0));
    assert!(on.first.position.z > to.places[2].position.z);
    assert!(on.goes_round && !to.goes_round);
}

/// A bot that goes down first gets to the lower end in a single way, with its own speed.
#[test]
fn ways_down_need_a_single_step() {
    let line = line(false);
    let [to, on] = glide(&line);
    assert_eq!(to.places.len(), 1);
    assert!((to.way - 1.0).abs() < 1e-9, "{}", to.way);
    assert!(is_at(
        away(&on, &on.first, &line),
        line.ends[0] - line.start
    ));
}

/// The second block turns around when the source does and only rests for a frame of 1/60 s. The first one is there a longest frame before the second one leaves. Both timers end exactly when the next way begins, and before that while the block still moves.
#[test]
fn blocks_turn_around_with_the_source() {
    for goes_up in [true, false] {
        let line = line(goes_up);
        let [to, on] = glide(&line);
        let gets_there = to.begins + (to.places.len() - 1) as f64 * to.step + to.way;
        let turn = line.first + if goes_up { line.time } else { 0.0 };
        assert!((on.begins - (turn + LONGEST / 2.0)).abs() < 1e-9);
        assert!((on.begins - gets_there - LONGEST).abs() < 1e-9);
        assert!((on.way - (line.time - LONGEST)).abs() < 1e-9 && on.step == line.time);
        for (ride, rest) in [(to, LONGEST), (on, LONGEST)] {
            let ends = ride.step / ride.beat;
            assert!((ends - ends.round()).abs() < 1e-9 && ends > 1.0);
            assert!(
                (2.0 * rest..3.0 * rest).contains(&ride.beat),
                "{}",
                ride.beat
            );
        }
    }
}

/// If the bot of the source moves before a new one surely stands on its block, both blocks wait for that, and stay in step with each other.
#[test]
fn blocks_wait_until_the_bot_stands() {
    let late = line(true);
    let early = Line {
        first: late.first - 0.2,
        ..late
    };
    let [late, early] = [late, early].map(|line| glide(&line));
    assert_eq!(early[0].begins, stands(LONGEST));
    let apart = |rides: &[Ride; 2]| rides[1].begins - rides[0].begins;
    assert!((apart(&late) - apart(&early)).abs() < 1e-9);
}

/// The first way consists of whole steps. One from the middle needs two for a whole way, and one from an end only one.
#[test]
fn steps_fit_the_first_way() {
    let line = line(true);
    assert_eq!(steps(&line, 1.0), Some([1.0, 2.0]));
    assert_eq!(steps(&line, 2.0), Some([1.0, 1.0]));
    assert_eq!(steps(&line, 0.7), Some([1.0, 3.0]));
    assert_eq!(steps(&line, 1.4), Some([2.0, 3.0]));
}

/// Walls that both ends of a line touch end it there, and it stays as straight as before.
#[test]
fn lines_end_before_walls() {
    let line = line(true);
    let bot = kind("Bot", 0.0).profile.expect("it has one").value;
    let half = bot.character.hitbox.height / 2.0;
    let wall = |end: Point, side: f64| Solid {
        shape: Shape::Box,
        position: end + Point::new(0.0, 0.0, side * (half + 99.0)),
        rotation: Rotation::default(),
        size: Point::new(1000.0, 1000.0, 200.0),
        surface: Surface::Wall,
    };
    let [ceiling, floor] = [wall(line.ends[0], 1.0), wall(line.ends[1], -1.0)];
    let new = cleared(&line, &bot, &Obstacles::new([&ceiling, &floor])).expect("the ends move");
    let along = (line.ends[0] - line.ends[1]).unit();
    for (new, old) in new.ends.iter().zip(line.ends) {
        let way = *new - old;
        assert!((1.0..5.0).contains(&way.length()), "{way:?}");
        assert!((way.unit().dot(along).abs() - 1.0).abs() < 1e-9, "{way:?}");
    }
    assert_eq!(new.start, line.start);
}

/// A block is as fast as the source in the middle of its way. For one that turns around fast, that is almost an even speed, and for one that speeds up for half of each way a curve with a power of 2, which is the same movement: 1,800 cm in 2 s with up to
/// 1,800 cm a second. The frame at rest makes it a bit less.
#[test]
fn blocks_are_as_fast_as_the_source() {
    let fast = line(true);
    let start = fast.start;
    let half = (fast.ends[0] - start).unit() * 900.0;
    let slow = Line {
        ends: [start + half, start - half],
        time: 2.0,
        ..fast
    };
    let [_, on] = glide(&fast);
    assert!((1.0..1.03).contains(&on.power), "{}", on.power);
    let [_, on] = glide(&slow);
    assert!((1.95..=2.0).contains(&on.power), "{}", on.power);
}

/// A bot with a wall in its way keeps its own movement.
#[test]
fn walls_stop_blocks() {
    let line = line(true);
    let bot = kind("Bot", 0.0).profile.expect("it has one").value;
    let wall = Solid {
        shape: Shape::Box,
        position: line.start + (line.ends[0] - line.start) * 0.5,
        rotation: Rotation::default(),
        size: Point::new(100.0, 100.0, 100.0),
        surface: Surface::Wall,
    };
    let walls = Obstacles::new([&wall]);
    assert_eq!(super::glide(&line, &bot, &walls, 1.0), None);
}
