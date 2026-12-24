//! Writes the zones of a map: hurt zones, teleporters and jump pads, with the waypoints to which the
//! last two lead.

#[cfg(test)]
mod tests;

use crate::map::write::Frame;
use crate::map::write::vector;
use crate::map::meshes::LENGTH;
use contracts::model::map::Effect;
use contracts::model::map::GRAVITY;
use contracts::model::map::Harm;
use contracts::model::map::Launch;
use contracts::model::map::Passage;
use contracts::model::map::Zone;
use geometry::space::Point;
use geometry::space::Rotation;
use serde_json::Value;
use serde_json::json;

/// Gravity below which nothing in KovaaKs throws a character.
const WEIGHTLESS: f64 = 1e-3;

/// Share of a number by which others may differ from it.
const SAME: f64 = 0.01;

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
            Effect::Hurt(harm) => vec![object("Hurt", zone, &hurt(&harm))],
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
    let mut values = vec![
        json!({"name": "Kill", "value": kills}),
        json!({"name": "Damage", "value": if kills { 0.0 } else { harm.damage }}),
        json!({"name": "Cooldown", "value": harm.pause}),
    ];
    let spares = harm.spares_player;
    values.extend(spares.then(|| json!({"name": "DoNotKillPlayer", "value": true})));
    Value::Array(values)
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

/// Returns the highest point to which a zone throws a character, if it does. The first one with gravity
/// counts.
fn peak(zone: &Zone, frames: &[Frame], reasons: &mut Vec<&'static str>) -> Option<Point> {
    let Launch { way, speed } = match zone.effect {
        Effect::Throw(peak) => return Some(peak),
        Effect::Launch(launch) => launch,
        Effect::Hurt(_) | Effect::Move(_) => return None,
    };
    let frame = frames.iter().find(|frame| frame.gravity > WEIGHTLESS)?;
    let velocity = way * speed.mean();
    let differs = |other: &Frame| (other.gravity - frame.gravity).abs() > SAME * frame.gravity;
    reasons.extend(frames.iter().any(differs).then_some(OTHERS));
    reasons.extend((speed.max - speed.min > SAME * speed.max).then_some(RANDOM));
    let time = velocity.z / (GRAVITY * frame.gravity);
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
        zone.size * (1.0 / LENGTH),
        properties,
    )
}

/// Builds a waypoint.
pub(crate) fn waypoint(name: &str, place: Point, rotation: Rotation) -> Value {
    let values = json!([
        {"name": "Name", "value": name},
        {"name": "BotPauseTimeMin", "value": 0.0},
        {"name": "BotPauseTimeMax", "value": 0.0},
    ]);
    game_object(
        "Waypoint",
        place,
        rotation,
        Point::new(1.0, 1.0, 1.0),
        &values,
    )
}

/// Builds an object that does something.
pub(crate) fn game_object(
    name: &str,
    position: Point,
    rotation: Rotation,
    scale: Point,
    properties: &Value,
) -> Value {
    json!({
        "location": vector(position),
        "name": name,
        "properties": properties,
        "rotation": vector(Point::from(rotation.degrees())),
        "scale": vector(scale),
        "type": "gameObject",
    })
}

