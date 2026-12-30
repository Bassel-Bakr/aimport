//! Throws a player back from walls whom zones throw about (docs/porting-followup.md, C-041).
//!
//! In the source, a wall mirrors the speed of who meets it in the air. Walls of Aimbeast only stop the player, so a launch pad right before the wall gives the speed that the player has after that in a run of the source.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::zone::things::{PAD, Pad};
use contracts::scenario::profiles::{Mirror, Player};
use geometry::maths::Maths;
use geometry::space::{Point, Rotation};

/// Reason for a player who bounces off walls between zones, each time elsewhere.
pub(crate) const SLOWED: &str =
    "walls do not throw an Aimbeast player back, so zones move the player a bit slower along them";

/// Reason for the same if launch pads stand before the walls.
pub(crate) const MIRRORED: &str = "walls do not throw an Aimbeast player back, so launch pads before them do, with the speed of the source";

/// Returns the launch pads before the walls that throw back a player. The middle of the new body gets as low and as high as two heights.
pub(crate) fn pads(player: &Player, way: [f64; 2]) -> Vec<Pad> {
    let heads = way.map(|middle| middle + AIMBEAST.common_bodies.half_player);
    let radius = player.character.hitbox.radius;
    let all = groups(player.mirrors.clone());
    all.iter()
        .filter_map(|own| pad(own, radius, heads))
        .collect()
}

/// Puts those together that are near each other and lead in about the same direction. There are none if the player does not come back to the same few places each time, because a launch pad would throw them elsewhere then.
fn groups(mut left: Vec<Mirror>) -> Vec<Vec<Mirror>> {
    let numbers = &AIMBEAST.zone_mirrors;
    let all = left.len() as f64;
    let turned = numbers.angle.to_radians().cosine();
    let mut groups = Vec::new();
    while let Some(first) = left.first().copied() {
        let is_same = |other: &Mirror| {
            let ways = first.speed.unit().dot(other.speed.unit());
            (first.place - other.place).length() < numbers.wide / 2.0 && ways > turned
        };
        let (own, others): (Vec<_>, Vec<_>) = left.into_iter().partition(is_same);
        left = others;
        if own.len() as f64 >= numbers.least * all {
            groups.push(own);
        }
    }
    let count = groups.iter().map(Vec::len).sum::<usize>() as f64;
    if count < numbers.whole * all {
        groups.clear();
    }
    groups
}

/// Returns the launch pad for a wall that throws a body with a radius back again and again. The head of the new body is at the first height while it is on the ground, and at the second one at most. The pad only reaches down to a bit above the first one, because the player comes by on the ground too. It is wide, because the new body is, so it meets the wall a bit elsewhere.
fn pad(own: &[Mirror], radius: f64, [low, high]: [f64; 2]) -> Option<Pad> {
    let numbers = &AIMBEAST.zone_mirrors;
    let bottom = low + numbers.above;
    let height = high - bottom;
    if height < numbers.above {
        return None;
    }
    let mean = |value: &dyn Fn(&Mirror) -> Point| {
        let sum = own.iter().fold(Point::default(), |sum, it| sum + value(it));
        sum * (1.0 / own.len() as f64)
    };
    let out = mean(&|it| it.out).unit();
    let place = mean(&|it| it.place);
    let middle = place - out * (radius - numbers.thickness / 2.0);
    Some(Pad {
        block: PAD.fill(
            Point::new(middle.x, middle.y, f64::midpoint(bottom, high)),
            Rotation::from_degrees(0.0, 0.0, out.y.arctangent_over(out.x).to_degrees()),
            Point::new(numbers.thickness, numbers.wide, height),
        ),
        speed: mean(&|it| it.speed),
        range: 0.0,
        spreads: [0.0; 2],
        is_straight: false,
    })
}
