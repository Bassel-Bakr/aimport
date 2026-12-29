//! Throws a player back from walls whom a recording moves (docs/porting-followup.md, C-094).
//!
//! Walls of Aimbeast only stop a player. So each wall that throws the player back in the source gets launch pads that do it with about the same speeds.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::zone::things::{PAD, Pad};
use contracts::scenario::map::Map;
use contracts::scenario::profiles::Player;
use geometry::maths::Maths;
use geometry::space::{Point, Rotation};
use physics::obstacles::Obstacles;
use simulation::zones::rebounds::{Rebound, rebounds};

/// Returns the launch pads before the walls that throw a player back.
pub(crate) fn pads(player: &Player, map: &Map, obstacles: &Obstacles) -> Vec<Pad> {
    let Some(spawn) = map.player_spawns.first() else {
        return Vec::new();
    };
    let mut left = rebounds(player, spawn, map, obstacles);
    let least = (left.len() as f64 * AIMBEAST.zone_walls.least).max(1.0);
    let hitbox = &player.character.hitbox;
    let mut pads = Vec::new();
    while let Some(first) = left.first().copied() {
        let is_same = |other: &Rebound| is_same_wall(first, *other);
        let (own, others): (Vec<_>, Vec<_>) = left.into_iter().partition(is_same);
        left = others;
        if own.len() as f64 > least {
            pads.extend(wall(&own, [hitbox.radius, hitbox.height / 2.0]));
        }
    }
    pads
}

/// Tells whether two bodies came from the same wall.
fn is_same_wall(one: Rebound, other: Rebound) -> bool {
    let numbers = &AIMBEAST.zone_walls;
    let apart = one.out.dot(other.place - one.place).abs();
    one.out.dot(other.out) > numbers.angle.to_radians().cosine() && apart < numbers.apart
}

/// Returns the launch pads before a wall for a body with a radius and half a height: one above the other, so that the new body always touches just one of them, and each with the speeds that the old one had at that height. They stand where the wall reaches farthest into the room, because the new body could not get to any that are deeper in an uneven one.
fn wall(own: &[Rebound], [radius, half]: [f64; 2]) -> Vec<Pad> {
    let numbers = &AIMBEAST.zone_walls;
    let bodies = &AIMBEAST.common_bodies;
    let count = own.len() as f64;
    let out = own
        .iter()
        .fold(Point::default(), |sum, it| sum + it.out)
        .unit();
    let along = Point::new(-out.y, out.x, 0.0);
    let [_, depth] = ends(own.iter().map(|it| it.place.dot(out)));
    let [low, high] = ends(own.iter().map(|it| it.place.dot(along)));
    let [lowest, highest] = ends(own.iter().map(|it| it.place.z - half));
    let step = 2.0 * bodies.half_player + numbers.thickness;
    let layers = ((highest - lowest) / step).floor() as usize + 1;
    let inner = depth - bodies.player_radius.min(radius - numbers.thickness);
    let middle = out * (inner - numbers.thickness / 2.0) + along * f64::midpoint(low, high);
    let speeds = |test: &dyn Fn(&&Rebound) -> bool| {
        let speeds: Vec<_> = own.iter().filter(test).map(|it| it.speed).collect();
        let speeds = speeds.iter().map(|it| [it.dot(out), it.z, it.dot(along)]);
        speeds.collect::<Vec<_>>()
    };
    let all = speeds(&|_| true);
    let layer = |number: usize| {
        let feet = lowest + number as f64 * step;
        let found = speeds(&|it| (feet..feet + step).contains(&(it.place.z - half)));
        let found = if found.is_empty() { &all } else { &found };
        let height = feet + 2.0 * bodies.half_player;
        Pad {
            block: PAD.fill(
                middle + Point::new(0.0, 0.0, height),
                Rotation::from_degrees(0.0, 0.0, out.y.arctangent_over(out.x).to_degrees()),
                Point::new(
                    numbers.thickness,
                    high - low + 2.0 * bodies.player_radius,
                    numbers.thickness,
                ),
            ),
            speed: out * mean(found, |[back, ..]| back),
            range: deviation(found),
            spreads: [1, 2].map(|axis| even(found, axis)),
            is_straight: false,
        }
    };
    if count > 0.0 {
        (0..layers).map(layer).collect()
    } else {
        Vec::new()
    }
}

/// Returns the lowest and the highest number.
fn ends(numbers: impl Iterator<Item = f64>) -> [f64; 2] {
    numbers.fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], it| {
        [low.min(it), high.max(it)]
    })
}

/// Returns the mean of something about some speeds.
fn mean(speeds: &[[f64; 3]], number: impl Fn([f64; 3]) -> f64) -> f64 {
    speeds.iter().map(|it| number(*it)).sum::<f64>() / speeds.len() as f64
}

/// Returns how far an even draw goes to both sides of 0 so that it gives the same speed on one axis on average, and never a higher one than there is.
fn even(speeds: &[[f64; 3]], axis: usize) -> f64 {
    let most = speeds.iter().map(|it| it[axis].abs()).fold(0.0, f64::max);
    (3.0 * mean(speeds, |it| it[axis] * it[axis]))
        .sqrt()
        .min(most)
}

/// Returns how far an even draw goes to both sides of the mean speed away from the wall so that it differs as much on average.
fn deviation(speeds: &[[f64; 3]]) -> f64 {
    let middle = mean(speeds, |[back, ..]| back);
    let square = mean(speeds, |[back, ..]| (back - middle) * (back - middle));
    (3.0 * square).sqrt().min(middle.max(0.0))
}
