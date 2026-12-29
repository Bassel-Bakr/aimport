//! Writes the zones of a map: hurt zones, teleporters and jump pads, with the waypoints to which the
//! last two lead.

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::common::engine::pull;
use crate::file::objects::{game_object, waypoint};
use contracts::scenario::map::{Effect, Harm, Launch, Passage, Zone};
use contracts::scenario::profiles::Character;
use geometry::space::{Point, Rotation};
use serde_json::{Value, json};

/// Reason for zones that hurt others, but not the player.
const SPARES: &str = "a zone in KovaaKs that hurts bots hurts the player too";

/// Reason for launch pads that nobody can use.
const NO_THROW: &str =
    "launch pads that do not throw up, or only throw characters without gravity, are left out";

/// Reason for launch pads that different characters use.
const OTHERS: &str =
    "a jump pad in KovaaKs throws everybody equally high, so not everybody gets the same speed";

/// Reason for launch pads with a random speed.
const RANDOM: &str = "a jump pad in KovaaKs has no random speed, so it is the mean one";

/// Reason for teleporters that different characters use.
const HEIGHTS: &str =
    "characters of another height than the player leave teleporters higher or lower";

/// The body of a character, as far as a map must know it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Frame {
    /// Half its height.
    pub(crate) half: f64,
    /// Its gravity in cm/s².
    pub(crate) gravity: f64,
    /// Whether it can get to a zone by itself.
    pub(crate) moves: bool,
}

impl Frame {
    /// Returns that of a character.
    pub(crate) fn of(character: &Character) -> Self {
        Self {
            half: character.hitbox.height / 2.0,
            gravity: character.movement.gravity,
            moves: character.movement.speed > 0.0,
        }
    }
}

/// Writes zones for some characters, of which the first one is the player.
pub(crate) fn write(
    zones: &[Zone],
    frames: &[Frame],
    reasons: &mut Vec<&'static str>,
) -> Vec<Value> {
    let mut objects = Vec::new();
    for (zone, number) in zones.iter().zip(1..) {
        let target = format!("Zone {number}");
        let objects_of_zone = match zone.effect {
            Effect::Hurt(harm) => {
                reasons.extend(harm.spares_player.then_some(SPARES));
                vec![object("Hurt", zone, &hurt(&harm))]
            }
            Effect::Pad(_) | Effect::Gate(_) => continue,
            Effect::Move(passage) => {
                let place = entrance(&passage, frames, reasons);
                let values = json!([
                    {"name": "Target", "value": target},
                    {"name": "TeleportDelay", "value": passage.delay},
                ]);
                vec![
                    object("Teleporter", zone, &values),
                    waypoint(&target, place, passage.rotation),
                ]
            }
            Effect::Throw(_) | Effect::Launch(_) => {
                let Some(peak) = peak(zone, frames, reasons) else {
                    reasons.push(NO_THROW);
                    continue;
                };
                let values = json!([{"name": "Target", "value": target}]);
                vec![
                    object("JumpPad", zone, &values),
                    waypoint(&target, peak, Rotation::default()),
                ]
            }
        };
        objects.extend(objects_of_zone);
    }
    reasons.dedup();
    objects
}

/// Returns how many objects are no waypoints.
pub(crate) fn count(objects: &[Value]) -> usize {
    let zones = objects.iter().filter(|object| object["name"] != "Waypoint");
    zones.count()
}

/// Returns the properties of a zone that hurts.
fn hurt(harm: &Harm) -> Value {
    let kills = harm.damage.is_infinite();
    json!([
        {"name": "Kill", "value": kills},
        {"name": "Damage", "value": if kills { 0.0 } else { harm.damage }},
        {"name": "Cooldown", "value": harm.pause},
    ])
}

/// Returns where the waypoint of a teleporter must be: the game puts the middle of a character its whole
/// height above that.
fn entrance(passage: &Passage, frames: &[Frame], reasons: &mut Vec<&'static str>) -> Point {
    let height = frames.first().map_or(0.0, |frame| 2.0 * frame.half);
    let share = passage.rise - 1.0;
    let differs = |frame: &Frame| (2.0 * frame.half - height).abs() * share.abs() > 1.0;
    reasons.extend(frames.iter().any(differs).then_some(HEIGHTS));
    passage.place + Point::new(0.0, 0.0, share * height)
}

/// Returns the highest point to which a zone throws a character, if it does. The first one with gravity that can get there counts, because the
/// jump pad takes the speed from the gravity of whom it throws (`SpawnableJumpPad`, offset 789). Without one, it is the first one with gravity.
fn peak(zone: &Zone, frames: &[Frame], reasons: &mut Vec<&'static str>) -> Option<Point> {
    let Launch { way, speed } = match zone.effect {
        Effect::Throw(peak) => return Some(peak),
        Effect::Launch(launch) => launch,
        Effect::Hurt(_) | Effect::Move(_) | Effect::Pad(_) | Effect::Gate(_) => return None,
    };
    let falls = |frame: &&Frame| frame.gravity > KOVAAKS.zone_write.weightless * pull();
    let walks = |frame: &&Frame| frame.moves && falls(frame);
    let first = frames.iter().find(walks);
    let frame = first.or_else(|| frames.iter().find(falls))?;
    let velocity = way * speed.mean();
    let differs = |other: &Frame| {
        (other.gravity - frame.gravity).abs() > KOVAAKS.zone_write.same * frame.gravity
    };
    let mut users = frames.iter().filter(|frame| frame.moves);
    reasons.extend(users.any(differs).then_some(OTHERS));
    reasons.extend((speed.max - speed.min > KOVAAKS.zone_write.same * speed.max).then_some(RANDOM));
    let time = velocity.z / frame.gravity;
    let middle = zone.position + Point::new(0.0, 0.0, frame.half - zone.height() / 2.0);
    let way = Point::new(velocity.x, velocity.y, velocity.z / 2.0) * time;
    (velocity.z > 0.0).then(|| middle + way)
}

/// Builds an object with the box of a zone. Its place is the first corner of the box.
fn object(name: &str, zone: &Zone, properties: &Value) -> Value {
    let corner = zone.position - zone.rotation.apply(zone.size * 0.5);
    game_object(
        name,
        corner,
        zone.rotation,
        zone.size * (1.0 / KOVAAKS.file_json.length),
        properties,
    )
}
