//! Tests for the way of a player whom others push around (docs/porting-followup.md, C-041).

use super::*;

/// A way with two bends between places that are written down 30 times in a second: the bends are found where they are, although no place is exactly there.
#[test]
fn bends_are_between_the_places() {
    let corners = [
        Point::new(0.0, 0.0, 0.0),
        Point::new(505.0, 0.0, 0.0),
        Point::new(505.0, 707.0, 100.0),
        Point::new(0.0, 900.0, 0.0),
    ];
    let speed = 600.0;
    let legs: Vec<_> = corners
        .windows(2)
        .map(|pair| {
            let way = pair[1] - pair[0];
            (pair[0], way.unit() * speed, way.length() / speed)
        })
        .collect();
    let at = |time: f64| {
        let mut left = time;
        for (from, speed, whole) in &legs {
            if left <= *whole {
                return *from + *speed * left;
            }
            left -= whole;
        }
        corners[3]
    };
    let whole: f64 = legs.iter().map(|(.., time)| time).sum();
    let count = (whole * 30.0) as usize;
    let track: Vec<_> = (0..count).map(|moment| at(moment as f64 / 30.0)).collect();
    let found = bends(&track, 30.0, 30.0);
    assert_eq!(found.len(), 3);
    for (bend, (from, speed, _)) in found.iter().zip(&legs) {
        assert!((bend.place - *from).length() < 1.0, "{bend:?}");
        assert!((bend.speed - *speed).length() < 1.0, "{bend:?}");
    }
    let time = found[2].time - found[1].time;
    assert!((time - legs[1].2).abs() < 0.01, "{time}");
}

/// Nobody who stands still has a bend.
#[test]
fn still_players_have_no_course() {
    assert!(bends(&[Point::new(1.0, 2.0, 3.0); 50], 30.0, 30.0).is_empty());
}

/// A way begins where the player rests, and not where they are fast after two slower moments. After a long rest, it begins so slowly that the player gets to the first bend at its end.
#[test]
fn ways_begin_at_the_rest() {
    let rest = Point::new(-896.0, 0.0, 2.0);
    let steps = [0.0; 10].into_iter().chain([13.0, 17.0]).chain([18.0; 20]);
    let places = steps.scan(rest, |place, step| {
        *place = *place + Point::new(step, 0.0, 0.0);
        Some(*place)
    });
    let track: Vec<_> = places.collect();
    let found = bends(&track, 60.0, 30.0);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].place, rest);
    let later = late(found.clone(), 1.5);
    assert_eq!((later.len(), later[0].place), (2, rest));
    let time = (later[1].place - rest).length() / later[0].speed.length();
    assert!((time - 1.5).abs() < 1e-9);
    assert_eq!(later[1].speed, found[0].speed);
    assert!((found[0].speed.x - 1080.0).abs() < 1e-6);
}

/// A wall that throws somebody back turns the way and keeps the speed. One that only stops them takes the part into the wall away, a zone makes them faster, and a floor does not turn them on the level.
#[test]
fn only_walls_that_throw_back_are_mirrors() {
    CONVERT.load();
    let bend = |x: f64, y: f64, z: f64| Bend {
        place: Point::new(x, y, z),
        speed: Point::new(x, y, z),
        time: 0.0,
    };
    let stopped = 1000.0 * 11.25_f64.to_radians().cosine();
    let course = [
        bend(1000.0, 0.0, 200.0),
        bend(1000.0, 0.0, -200.0),
        bend(600.0, 800.0, -200.0),
        bend(1000.0, 0.0, 0.0),
        bend(stopped * 0.980_785, stopped * 0.195_09, 0.0),
        bend(-800.0, 900.0, 200.0),
    ];
    let found = mirrored(&course);
    let speeds: Vec<_> = found.iter().map(|it| it.speed).collect();
    assert_eq!(speeds, [course[2].speed, course[3].speed]);
    let out = Point::new(-400.0, 800.0, 0.0).unit();
    assert!((found[0].out - out).length() < 1e-9);
}
