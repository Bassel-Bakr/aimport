//! Compares where the player starts in a scenario and in its conversion.

use aimport_core::model::Scenario;
use aimport_core::model::map::{Map, Spawn};
use aimport_core::model::profiles::{Character, Range};

/// Largest difference in centimetres between equal heights. A player may be 2 cm above the
/// ground.
const NEAR: f64 = 2.5;

/// How deep in centimetres a body may be in a block because numbers are rounded.
const TOUCH: f64 = 1.0;

/// Where a player is at the start.
struct Start {
    /// Height of the feet.
    feet: f64,
    /// Height of the eyes.
    eyes: f64,
    /// How far the feet are above what is below, or 0 for feet that are in it. The game pushes
    /// such a body out.
    fall: Option<f64>,
    /// How far the top of the body is below what is above, or less than 0 if it is in it.
    gap: Option<f64>,
    /// Whether a part of the body is in a block.
    is_in_block: bool,
}

impl Start {
    /// Finds out where a player is who appears somewhere in a map.
    fn new(spawn: &Spawn, player: &Character, map: &Map) -> Self {
        let middle = spawn.position;
        let half = player.hitbox.height / 2.0;
        let [feet, top] = [middle.z - half, middle.z + half];
        let column = map.obstacles().column(middle.x, middle.y);
        let is_hit = |solid: &Range| solid.min < top - TOUCH && solid.max > feet + TOUCH;
        let (below, above): (Vec<&Range>, Vec<&Range>) =
            column.iter().partition(|solid| solid.min <= feet + TOUCH);
        let ground = below.last().map(|solid| solid.max);
        Self {
            feet,
            eyes: middle.z + player.eye_height,
            fall: ground.map(|ground| (feet - ground).max(0.0)),
            gap: above.first().map(|solid| solid.min - top),
            is_in_block: column.iter().any(is_hit),
        }
    }

    /// Tells whether there is too little room here for a body of some height.
    fn is_too_low(&self, height: f64, body: f64) -> bool {
        let [Some(fall), Some(gap)] = [self.fall, self.gap] else {
            return false;
        };
        fall + body + gap < height + 2.0 * NEAR
    }
}

/// Returns the spawn point of a map that is nearest to a place, seen from above.
fn nearest<'a>(map: &'a Map, place: &Spawn) -> Option<&'a Spawn> {
    let distance = |spawn: &&Spawn| {
        let step = spawn.position - place.position;
        (step.x.hypot(step.y), step.z.abs())
    };
    let spawns = map.player_spawns.iter();
    spawns.min_by(|one, other| {
        let [one, other] = [one, other].map(distance);
        one.0.total_cmp(&other.0).then(one.1.total_cmp(&other.1))
    })
}

/// Compares the start of the player in a conversion to the source, if both have a place: the
/// height of the feet above the ground, or the height of the eyes of a player who floats. Only
/// the size of the new body may change that, because it has to be on the ground and below a
/// ceiling, or a block that the body is in at first. Returns what it found, or what is wrong.
pub fn compare(before: &Scenario, after: &Scenario) -> Option<Result<&'static str, String>> {
    let [old_map, new_map] = [before, after].map(|it| Some(&it.geometry.as_ref()?.value));
    let [old, new] = [before, after].map(|it| Some(&it.player.as_ref()?.value.character));
    let (old_map, new_map, old, new) = (old_map?, new_map?, old?, new?);
    let spawn = new_map.player_spawns.first()?;
    let first = Start::new(nearest(old_map, spawn)?, old, old_map);
    let last = Start::new(spawn, new, new_map);
    let floats = old.movement.floats();
    let step = match (floats, first.fall, last.fall) {
        (true, ..) => last.eyes - first.eyes,
        (false, Some(first), Some(last)) => last - first,
        (false, ..) => last.feet - first.feet,
    };
    let is_near = |distance: Option<f64>| distance.is_some_and(|it| it <= NEAR);
    let is_too_low = first.is_too_low(new.hitbox.height, old.hitbox.height);
    let found = if last.is_in_block && first.is_in_block {
        Some("is in a block, as in the source")
    } else if last.is_in_block {
        is_too_low.then_some("does not fit between the ground and the ceiling")
    } else if step.abs() <= NEAR && floats {
        Some("has the eyes at the same height")
    } else if step.abs() <= NEAR {
        Some("has the feet at the same height above the ground")
    } else if first.is_in_block && (is_near(last.fall) || is_near(last.gap)) {
        Some("is moved out of a block")
    } else if step > 0.0 && is_near(last.fall) {
        Some("is higher to stand on the ground")
    } else if step < 0.0 && is_near(last.gap) {
        Some("is lower to fit below a ceiling")
    } else {
        None
    };
    let Start { feet, eyes, .. } = first;
    Some(found.ok_or_else(|| {
        format!(
            "the player starts {step:+.1} cm higher, with the feet at {} instead of {feet} and \
             the eyes at {} instead of {eyes}",
            last.feet, last.eyes
        )
    }))
}
