//! Reads the zones of a map: hurt zones, teleporters and jump pads.

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::common::waypoints::Waypoints;
use crate::file::json::{UNUSABLE, placement, property};
use crate::file::value::Value;
use contracts::scenario::map::{Effect, Harm, Passage, Zone};
use geometry::mesh::Placement;

/// Returns where the place of a zone is in it, as a share of its size from its middle. Maps before version
/// 1.0.0 have it in the middle, and newer ones in the first corner.
pub(crate) fn origin(map: &Value) -> f64 {
    let version = map["version"].as_str().unwrap_or_default();
    if version.starts_with("0.") { 0.0 } else { -0.5 }
}

/// Builds the zone of an object in a map with this origin.
pub(crate) fn read(object: &Value, origin: f64, effect: Effect) -> Result<Zone, &'static str> {
    let Placement {
        position,
        rotation,
        scale,
    } = placement(object).ok_or(UNUSABLE)?;
    let size = scale * KOVAAKS.file_json.length;
    Ok(Zone {
        position: position - rotation.apply(size * origin),
        rotation,
        size,
        effect,
    })
}

/// Reads what a zone does, or nothing if an object is no zone.
pub(crate) fn effect(
    object: &Value,
    name: &str,
    waypoints: &Waypoints,
) -> Result<Option<Effect>, &'static str> {
    Ok(Some(match name {
        "Hurt" => Effect::Hurt(harm(object)?),
        "Teleporter" => {
            let target = waypoints.target(object)?;
            let delay = property(object, "TeleportDelay").as_f64();
            Effect::Move(Passage {
                place: target.position,
                rise: 1.0,
                rotation: target.rotation,
                delay: delay.unwrap_or_default().max(0.0),
            })
        }
        "JumpPad" => Effect::Throw(waypoints.target(object)?.position),
        _ => return Ok(None),
    }))
}

/// Reads how a zone hurts.
fn harm(object: &Value) -> Result<Harm, &'static str> {
    let number = |name| property(object, name).as_f64().unwrap_or_default();
    let kills = property(object, "Kill").as_bool() == Some(true);
    let damage = if kills {
        f64::INFINITY
    } else {
        number("Damage")
    };
    let harm = Harm {
        damage,
        pause: number("Cooldown").max(0.0),
        spares_player: property(object, "DoNotKillPlayer").as_bool() == Some(true),
    };
    (damage > 0.0)
        .then_some(harm)
        .ok_or("it does nothing, because it has no damage")
}
