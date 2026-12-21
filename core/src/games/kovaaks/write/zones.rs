//! Writes the zones of a map: hurt zones, teleporters and jump pads, with the waypoints to which the
//! last two lead.

use serde_json::{Value, json};

use super::map_data::{Frame, vector};
use crate::games::kovaaks::map::meshes::LENGTH;
use crate::model::map::{Effect, GRAVITY, Harm, Launch, Passage, Zone};
use crate::model::space::{Point, Rotation};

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
pub(super) fn write(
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
pub(super) fn count(objects: &[Value]) -> usize {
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
pub(super) fn waypoint(name: &str, place: Point, rotation: Rotation) -> Value {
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
pub(super) fn game_object(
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

/// Tests for new zones.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::kovaaks::format;
    use crate::games::kovaaks::map::Layout;
    use crate::model::profiles::Range;

    /// A player and a bot.
    const FRAMES: [Frame; 2] = [
        Frame {
            half: 85.0,
            gravity: 1.5,
        },
        Frame {
            half: 85.0,
            gravity: 0.0,
        },
    ];

    /// Builds a zone that is turned around all axes.
    fn zone(effect: Effect) -> Zone {
        Zone {
            position: Point::new(300.0, -200.0, 500.0),
            rotation: Rotation::from_degrees(25.0, -35.0, 50.0),
            size: Point::new(400.0, 300.0, 20.0),
            effect,
        }
    }

    /// Writes zones and reads them again.
    fn round(zones: &[Zone], frames: &[Frame]) -> (Vec<Zone>, Vec<&'static str>) {
        let mut reasons = Vec::new();
        let objects = write(zones, frames, &mut reasons);
        let text = json!({"objects": objects, "version": "1.0.0"}).to_string();
        let layout = Layout::read(&format::Map::Json(text.into()), 1.0);
        (layout.zones, reasons)
    }

    /// Zones stay the same.
    #[test]
    fn zones_are_kept() {
        let harm = |damage, spares_player| {
            Effect::Hurt(Harm {
                damage,
                pause: 0.5,
                spares_player,
            })
        };
        let zones = [
            harm(f64::INFINITY, true),
            harm(25.0, false),
            Effect::Throw(Point::new(100.0, 200.0, 900.0)),
            Effect::Move(Passage {
                place: Point::new(-100.0, 20.0, 30.0),
                rise: 1.0,
                rotation: Rotation::from_degrees(0.0, 0.0, 90.0),
                delay: 2.5,
            }),
        ];
        let zones = zones.map(zone);
        let (found, reasons) = round(&zones, &FRAMES);
        assert_eq!(reasons, [""; 0]);
        assert_eq!(found.len(), zones.len());
        for (found, zone) in found.iter().zip(&zones) {
            assert!((found.position - zone.position).length() < 1e-3);
            assert!((found.size - zone.size).length() < 1e-3);
            match (found.effect, zone.effect) {
                (Effect::Move(found), Effect::Move(passage)) => {
                    assert!((found.place - passage.place).length() < 1e-3);
                    assert_eq!((found.rise, found.delay), (passage.rise, passage.delay));
                }
                (found, effect) => assert_eq!(found, effect),
            }
        }
    }

    /// A launch pad gives the player who stands in it the same speed, and a teleporter from a game
    /// without such a rise puts the player at the same place.
    #[test]
    fn launches_become_throws() {
        let way = Point::new(0.6, 0.0, 0.8);
        let launch = |way| {
            let speed = Range::new(1000.0, 1000.0);
            zone(Effect::Launch(Launch { way, speed }))
        };
        let pad = launch(way);
        let (found, reasons) = round(std::slice::from_ref(&pad), &FRAMES);
        assert_eq!(reasons, [OTHERS]);
        let middle = pad.position + Point::new(0.0, 0.0, 85.0 - pad.height() / 2.0);
        let speed = found[0].effect.speed(middle, 1.5).expect("it throws");
        assert!((speed - way * 1000.0).length() < 0.01, "{speed:?}");
        for (way, frames) in [(way * -1.0, &FRAMES[..1]), (way, &FRAMES[1..])] {
            let (found, reasons) = round(&[launch(way)], frames);
            assert_eq!((found.len(), reasons), (0, vec![NO_THROW]));
        }
        let passage = Passage {
            place: Point::new(5.0, 6.0, 700.0),
            rise: 0.0,
            rotation: Rotation::default(),
            delay: 0.0,
        };
        let (found, reasons) = round(&[zone(Effect::Move(passage))], &FRAMES);
        assert_eq!(reasons, [""; 0]);
        let Effect::Move(passage) = found[0].effect else {
            panic!("it moves characters");
        };
        assert_eq!(passage.place, Point::new(5.0, 6.0, 530.0));
    }
}
