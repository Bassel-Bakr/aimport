//! Tests for the spawn points of the bots.

use super::*;

/// Points last if the other bots cannot block all of any group, wherever they
/// appear.
#[test]
fn points_last() {
    let place = |x| Spawn {
        position: Point::new(x, 0.0, 0.0),
        ..Spawn::default()
    };
    let mut points = Points {
        all: [0.0, 100.0, 200.0, 300.0, 400.0, 100.0].map(place).to_vec(),
        groups: vec![1, 1, 1, 1, 1, 2],
        ..Points::default()
    };
    assert!(points.last(1, 1000.0));
    assert!(!points.last(2, 0.0));
    points.groups = vec![1; 6];
    assert!(points.last(2, 100.0));
    assert!(!points.last(3, 100.0));
    assert!(!points.last(2, 400.0));
    assert!(points.last(3, 99.0));
    assert!(!points.last(i32::MAX, 0.0));
}

/// The player sees a wider part of the points that are farther away, but only within reach.
#[test]
fn the_view_is_wider_far_away() {
    let place = |x| Spawn {
        position: Point::new(x, 0.0, 0.0),
        ..Spawn::default()
    };
    let points = Points {
        all: [100.0, 300.0, 1000.0].map(place).to_vec(),
        groups: vec![1; 3],
        ..Points::default()
    };
    for (angle, reach, radius) in [
        (45.0, 300.0, 200.0),
        (45.0, 100.0, 100.0),
        (45.0, 99.0, 0.0),
        (90.0, 300.0, f64::INFINITY),
    ] {
        let view = ClearView {
            angle,
            reach,
            is_inverted: false,
        };
        let found = points.seen_radius(view, Point::default());
        assert!(found == radius || (found - radius).abs() < 1e-9, "{found}");
    }
}

/// Bots that only appear in the view get the points there: with one on each side of the player, the one ahead, and those that are too far away for the
/// rule. All points stay if those are too few for the bots, or if none is left for one of the groups (0x14111a7a0 of 3.9.16).
#[test]
fn bots_appear_ahead() {
    let sides = [[-4800.0, 0.0], [4800.0, 0.0], [0.0, 4800.0], [0.0, -4800.0]];
    let places = sides.map(|[x, y]| Point::new(x, y, -200.0));
    let points = |groups: [i32; 4]| Points {
        all: places
            .map(|place| Spawn {
                position: place + Point::new(0.0, 0.0, 200.0),
                ..Spawn::default()
            })
            .to_vec(),
        places: places.to_vec(),
        groups: groups.to_vec(),
        halves: vec![200.0; 4],
        stays: vec![None; 4],
    };
    let player = (Point::default(), Point::new(0.0, 1.0, 0.0));
    for (groups, angle, reach, bots, left) in [
        ([1; 4], 15.0, 7000.0, 1, vec![2]),
        ([1; 4], 90.0, 7000.0, 1, vec![0, 1, 2]),
        ([1; 4], 2.0, 7000.0, 1, vec![0, 1, 2, 3]),
        ([1; 4], 15.0, 4000.0, 1, vec![0, 1, 2, 3]),
        ([1; 4], 15.0, 7000.0, 2, vec![0, 1, 2, 3]),
        ([1, 1, 1, 2], 15.0, 7000.0, 1, vec![0, 1, 2, 3]),
    ] {
        let mut points = points(groups);
        points.show(
            &ClearView {
                angle,
                reach,
                is_inverted: true,
            },
            player,
            bots,
            0.0,
        );
        let expected: Vec<_> = left.iter().map(|index: &usize| places[*index]).collect();
        assert_eq!(
            points.places, expected,
            "{groups:?}, {angle} degrees, {reach} cm, {bots} bots"
        );
        assert_eq!(
            [points.all.len(), points.groups.len(), points.halves.len()],
            [left.len(); 3]
        );
    }
}

/// Bots that pass through each other meet at a point in the other game if their radius does not reach the bodies or no point is left
/// (0x141068ac0 and 0x141064600 of 3.9.16), and otherwise keep apart. Bots that block each other always do.
#[test]
fn bots_may_meet() {
    let place = |x| Spawn {
        position: Point::new(x, 0.0, 0.0),
        ..Spawn::default()
    };
    let points = Points {
        all: [0.0, 500.0, 1000.0].map(place).to_vec(),
        groups: vec![1; 3],
        ..Points::default()
    };
    for (count, room, nothing) in [
        (2, (0.0, true), true),
        (2, (0.0, false), false),
        (2, (100.0, true), false),
        (4, (100.0, true), true),
        (4, (100.0, false), false),
    ] {
        let found = blocked(&points, count, None, room, 0.0, &mut Vec::new());
        assert_eq!(found.nothing, nothing, "{count}, {room:?}");
    }
}

/// Bodies that stay behind block all points within their radius and 10 cm (`AI_Spawn` `IsAnyBotInRange?`). If they can take all points of a group, no
/// point is blocked at all. Nothing changes for a single bot, for one that takes its body along, or if a point is always left.
#[test]
fn bodies_that_stay_free_all_points() {
    let place = |x| Spawn {
        position: Point::new(x, 0.0, 0.0),
        ..Spawn::default()
    };
    let points = |others: [f64; 2], stays: Option<f64>| Points {
        all: [0.0, 5000.0, others[0], others[1]].map(place).to_vec(),
        groups: vec![1, 1, 2, 2],
        halves: vec![50.0; 4],
        stays: vec![stays, stays, None, None],
        ..Points::default()
    };
    let near = [55.0, 60.0];
    for (places, stays, count, nothing) in [
        (near, Some(50.0), 2, true),
        (near, Some(50.0), 1, false),
        (near, Some(49.0), 2, false),
        (near, None, 2, false),
        ([55.0, 500.0], Some(50.0), 2, false),
        ([55.0, 500.0], Some(50.0), 3, true),
    ] {
        let points = points(places, stays);
        let mut reasons = Vec::new();
        let found = blocked(&points, count, None, (0.0, false), 0.0, &mut reasons);
        assert_eq!(found.nothing, nothing, "{places:?}, {stays:?}, {count}");
        assert_eq!(reasons.contains(&STAYS), nothing);
    }
}
