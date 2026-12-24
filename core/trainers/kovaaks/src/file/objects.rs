//! Writes the objects of a JSON map that do something (docs/kovaaks-sce-format.md, section 5).

use geometry::space::{Point, Rotation};
use serde_json::{Value, json};

/// Writes three numbers.
pub(crate) fn vector_text(point: Point) -> String {
    format!("{:.6}, {:.6}, {:.6}", point.x, point.y, point.z)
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
        "location": vector_text(position),
        "name": name,
        "properties": properties,
        "rotation": vector_text(Point::from(rotation.degrees())),
        "scale": vector_text(scale),
        "type": "gameObject",
    })
}
