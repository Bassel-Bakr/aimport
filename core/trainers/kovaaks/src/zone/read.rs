//! Reads the zones of a map: hurt zones, teleporters and jump pads.

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::common::engine::body_scale;
use crate::common::waypoints::Waypoints;
use crate::file::json::{UNUSABLE, any_placement, has_places_inside, property};
use crate::file::value::Value;
use contracts::scenario::map::{Effect, Harm, Passage, Zone};
use geometry::mesh::Placement;
use geometry::space::Point;
use physics::obstacles::{taken_lengths, taken_scale};

/// Returns where the place of a zone is in it, as a share of its size from its middle. Maps before version
/// 1.0.0 have it in the middle, and newer ones in the first corner.
pub(crate) fn origin(map: &Value) -> f64 {
    if has_places_inside(map) { 0.0 } else { -0.5 }
}

/// Builds the zone of an object in a map with this origin.
pub(crate) fn read(object: &Value, origin: f64, effect: Effect) -> Result<Zone, &'static str> {
    let Placement {
        position,
        rotation,
        scale,
    } = any_placement(object).ok_or(UNUSABLE)?;
    let size = scale * KOVAAKS.file_json.length;
    Ok(Zone {
        position: position - rotation.apply(size * origin),
        rotation,
        size: size.axes().map(f64::abs).into(),
        effect,
    })
}

/// Returns the scale of an object that can be read as a zone. It is below 0 on an axis that mirrors it.
pub(crate) fn scale(object: &Value) -> Point {
    any_placement(object)
        .map(|placement| placement.scale)
        .unwrap_or_default()
}

/// Returns a zone with this scale in its map as large as its box is in the game (0x142e731e0, 0x142e8a520).
pub(crate) fn bodily(zone: Zone, own: Point) -> Zone {
    let zone = grown(zone, own, body_scale(own));
    Zone {
        size: taken_lengths(zone.size),
        ..zone
    }
}

/// Returns the box around the triangles of a zone with this scale, if it has some. Only the mesh of a zone that hurts does, and it does not take over each
/// scale (0x142e731e0).
pub(crate) fn meshed(zone: Zone, own: Point) -> Option<Zone> {
    let has_mesh = matches!(zone.effect, Effect::Hurt(_));
    has_mesh.then(|| grown(zone, own, taken_scale(body_scale(own))))
}

/// Returns a zone whose body has another scale than its object. The box of a jump pad or a teleporter keeps its middle, and the mesh of a zone that hurts
/// its first corner.
fn grown(zone: Zone, own: Point, body: Point) -> Zone {
    if body == own {
        return Zone {
            size: zone.size.axes().map(f64::abs).into(),
            ..zone
        };
    }
    let length = KOVAAKS.file_json.length;
    let keeps_corner = matches!(zone.effect, Effect::Hurt(_));
    let step = if keeps_corner {
        (body - own) * (length * 0.5)
    } else {
        Point::default()
    };
    Zone {
        position: zone.position + zone.rotation.apply(step),
        size: (body * length).axes().map(f64::abs).into(),
        ..zone
    }
}

/// Reads what a zone does, or nothing if an object is no zone.
pub(crate) fn effect(
    object: &Value,
    name: &str,
    waypoints: &Waypoints,
) -> Result<Option<Effect>, &'static str> {
    Ok(Some(match name {
        "Hurt" => Effect::Hurt(harm(object)),
        "Teleporter" => {
            let target = waypoints.target(object)?;
            let delay = property(object, "TeleportDelay").as_f64();
            Effect::Move(Passage {
                place: target.position,
                rise: 1.0,
                rotation: target.rotation,
                delay: delay.unwrap_or_default(),
            })
        }
        "JumpPad" => Effect::Throw(waypoints.target(object)?.position),
        _ => return Ok(None),
    }))
}

/// Tells whether a zone takes nothing away, so that only bots notice it.
pub(crate) fn is_idle(zone: &Zone) -> bool {
    matches!(zone.effect, Effect::Hurt(harm) if harm.damage <= 0.0)
}

/// Reads how a zone hurts. No map can keep the player from it: the game knows a setting for that, but not in its maps (0x1409b6d60 and
/// 0x1409dc090).
fn harm(object: &Value) -> Harm {
    let number = |name| property(object, name).as_f64().unwrap_or_default();
    let kills = property(object, "Kill").as_bool() == Some(true);
    let damage = if kills {
        f64::INFINITY
    } else {
        number("Damage")
    };
    Harm {
        damage,
        pause: number("Cooldown").max(0.0),
        spares_player: false,
    }
}
