//! Finds the way of a player whom others push around (docs/porting-followup.md, C-041).
//!
//! Without gravity and without own movement, the player flies straight on until somebody pushes them. So a run of the source is a list of bends. All pushes of a run depend on chance, so another run has other bends, but the same kind of way.

#[cfg(test)]
mod tests;

use crate::numbers::CONVERT;
use crate::rebounds::Played;
use contracts::scenario::Scenario;
use contracts::scenario::map::Effect;
use contracts::scenario::profiles::{Bend, Mirror};
use contracts::scene::{Scene, Show, Wish};
use geometry::maths::Maths;
use geometry::space::Point;
use simulation::session::finish;

/// Returns the bends of a run of a source, if others push its player and nothing else moves them. The speeds are those per second of the game, which can go faster than a run.
pub(crate) fn course(source: Played, scenario: &Scenario) -> Vec<Bend> {
    if is_pushed(scenario) {
        run(source, scenario)
    } else {
        Vec::new()
    }
}

/// Returns where walls throw the player of a source back in the air, if zones throw about a player without own movement.
pub(crate) fn mirrors(source: Played, scenario: &Scenario) -> Vec<Mirror> {
    if is_thrown(scenario) {
        mirrored(&run(source, scenario))
    } else {
        Vec::new()
    }
}

/// Plays a source, and returns the bends on the way of its player.
fn run(source: Played, scenario: &Scenario) -> Vec<Bend> {
    let numbers = &CONVERT.courses;
    let limit = scenario.time_limit.value;
    let wish = Wish {
        time: limit.min(numbers.longest),
        life: None,
        seed: numbers.seed,
        frames: None,
    };
    let Played {
        game,
        file,
        name,
        find_file,
    } = source;
    let played = finish(game.play(file, name, find_file, Show::Watch(wish)));
    let scene = played.and_then(Result::ok);
    scene.map_or_else(Vec::new, |scene| {
        let rate = scene.rate / scenario.time_scale.value;
        bends(&track(&scene), rate, numbers.same)
    })
}

/// Tells whether zones throw a player who does not move by themselves, and whom walls throw back.
fn is_thrown(scenario: &Scenario) -> bool {
    let is_adrift = scenario.player.as_ref().is_some_and(|player| {
        let movement = &player.value.character.movement;
        let is_still = movement.speed <= 0.0 || movement.acceleration <= 0.0;
        movement.bounces && is_still && player.value.possession.is_none()
    });
    let map = scenario.geometry.as_ref();
    let mut zones = map.into_iter().flat_map(|map| &map.value.zones);
    is_adrift && zones.any(|zone| matches!(zone.effect, Effect::Throw(_)))
}

/// Returns the bends at which the speed on the level stays the same. One that is only stopped by a wall keeps the part along the wall, so it gets slower by the cosine of the turn, and a zone makes the player faster.
fn mirrored(course: &[Bend]) -> Vec<Mirror> {
    let numbers = &CONVERT.courses;
    let level = |speed: Point| Point::new(speed.x, speed.y, 0.0);
    let pairs = course.windows(2);
    let found = pairs.filter_map(|pair| {
        let [before, after] = [level(pair[0].speed), level(pair[1].speed)];
        let turn = before.unit().dot(after.unit());
        let kept = after.length() / before.length();
        let is_turned = turn < numbers.turned.to_radians().cosine();
        let is_whole = kept > f64::midpoint(1.0, turn) && kept < numbers.thrown;
        (is_turned && is_whole).then(|| Mirror {
            place: pair[1].place,
            out: (after - before).unit(),
            speed: pair[1].speed,
        })
    });
    found.collect()
}

/// Tells whether bots push a player who does not move by themselves, and whom nothing pulls down.
fn is_pushed(scenario: &Scenario) -> bool {
    let kinds = scenario.bots.value.kinds.iter();
    let mut bots = kinds.filter_map(|kind| kind.profile.as_ref());
    let is_adrift = scenario.player.as_ref().is_some_and(|player| {
        let movement = &player.value.character.movement;
        let floats = movement.gravity == 0.0 && movement.flight.is_none();
        floats && movement.acceleration == 0.0 && player.value.possession.is_none()
    });
    is_adrift && bots.any(|bot| bot.value.shove.is_some())
}

/// Returns where the eyes of the player are at each moment of a scene.
fn track(scene: &Scene) -> Vec<Point> {
    let places = scene.player.as_chunks::<3>().0.iter();
    let places = places.map(|place| Point::from(place.map(f64::from)));
    places.collect()
}

/// Finds the straight parts of a way with so many places in a second, and returns where each one meets the next. Speeds that differ by less than a limit are the same. Parts that are too short to tell their speed count to the bend.
fn bends(track: &[Point], rate: f64, same: f64) -> Vec<Bend> {
    let numbers = &CONVERT.courses;
    let speeds: Vec<_> = track
        .windows(2)
        .map(|pair| (pair[1] - pair[0]) * rate)
        .collect();
    let mut parts: Vec<(Point, Point)> = Vec::new();
    let mut ends: Vec<[usize; 2]> = Vec::new();
    let mut start = 0;
    for index in 1..=speeds.len() {
        let goes_on = speeds
            .get(index)
            .is_some_and(|speed| (*speed - speeds[index - 1]).length() < same);
        if goes_on {
            continue;
        }
        let count = index - start;
        if count >= numbers.least {
            let speed = (track[index] - track[start]) * (rate / count as f64);
            parts.push((track[start], speed));
            ends.push([start, index]);
        }
        start = index;
    }
    let mut found: Vec<Bend> = Vec::new();
    let count = |index: usize| ends[index][1] - ends[index][0];
    for (index, (place, speed)) in parts.iter().enumerate() {
        let before = index.checked_sub(1).map(|index| parts[index]);
        let from = *place;
        let place = before.map_or(from, |before| leaving(before, (from, *speed)));
        let late = (from - place).dot(speed.unit()) / speed.length();
        let is_new = found
            .last()
            .is_none_or(|last| (last.speed - *speed).length() >= same);
        if is_new && speed.length() > numbers.still {
            found.push(Bend {
                place,
                speed: *speed,
                time: ends[index][0] as f64 / rate - late,
            });
        }
    }
    let rest = parts
        .first()
        .filter(|part| part.1.length() <= numbers.still);
    let rest = rest.map_or(0.0, |_| count(0) as f64 / rate);
    late(found, rest)
}

/// Lets a player who rests for some seconds first set off as late. They go to the first bend so slowly that nobody sees it, and get there at the end of that time.
fn late(mut course: Vec<Bend>, rest: f64) -> Vec<Bend> {
    let numbers = &CONVERT.courses;
    let Some(first) = course.first_mut().filter(|_| rest >= numbers.patience) else {
        return course;
    };
    let speed = first.speed.unit() * numbers.creeping;
    let begin = Bend {
        place: first.place,
        speed,
        time: 0.0,
    };
    first.place = first.place + speed * rest;
    course.insert(0, begin);
    course
}

/// Returns where a straight way after another one begins. After a rest, that is the place of the rest.
fn leaving(last: (Point, Point), next: (Point, Point)) -> Point {
    if last.1.length() <= CONVERT.courses.still {
        last.0
    } else {
        meeting(last, next)
    }
}

/// Returns where two straight ways are nearest to each other, each by a place and a speed. If they are parallel, that is where the second one begins.
fn meeting((one, along): (Point, Point), (other, onward): (Point, Point)) -> Point {
    let (first, second, both) = (along.dot(along), onward.dot(onward), along.dot(onward));
    let whole = first * second - both * both;
    if whole <= CONVERT.courses.parallel * first * second {
        return other;
    }
    let apart = other - one;
    let time = (apart.dot(onward) * first - apart.dot(along) * both) / whole;
    let ahead = (apart.dot(along) * second - apart.dot(onward) * both) / whole;
    let [near, far] = [one + along * ahead, other - onward * time];
    (near + far) * 0.5
}
