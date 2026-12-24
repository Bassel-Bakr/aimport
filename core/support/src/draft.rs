//! Helpers for what somebody can change about a copy of a scenario (docs/builder.md).
//!
//! Lengths are in centimetres as a scene has them, x leads ahead, y to the right and z up.

use contracts::draft::{Field, Item};
use geometry::mesh::{Part, Placement};
use geometry::space::{Point, Rotation, bounds};

/// Longest text of a setting.
const LONGEST: usize = 20_000;

/// Smallest length that somebody can give an item.
const SMALLEST: f64 = 0.1;

/// Farthest place of an item from the middle of the map.
const FARTHEST: f64 = 1e7;

/// Half the length of the box that stands for something without a size.
const MARK: f64 = 30.0;

/// Gap between something and its copy.
const GAP: f64 = 20.0;

/// How long something new is in each direction.
const NEW: f64 = 100.0;

/// Returns the middle, the size and the turn of something new.
pub fn fresh(middle: [f64; 3]) -> [[f64; 3]; 3] {
    [middle, [NEW; 3], [0.0; 3]]
}

/// A usual setting.
pub struct Usual {
    /// Its name in the file.
    pub key: &'static str,
    /// Its plain name.
    pub label: &'static str,
    /// The unit of its number, if it has any.
    pub unit: &'static str,
    /// The values that the game knows, if it has only some.
    pub options: &'static [&'static str],
}

/// Describes a usual setting.
pub const fn usual(key: &'static str, label: &'static str, unit: &'static str) -> Usual {
    Usual {
        key,
        label,
        unit,
        options: &[],
    }
}

/// Describes a usual setting that has one of these values.
pub const fn choice(
    key: &'static str,
    label: &'static str,
    options: &'static [&'static str],
) -> Usual {
    Usual {
        key,
        label,
        unit: "",
        options,
    }
}

/// Describes a setting with this value. The usual ones have a plain name.
pub fn setting(key: &str, value: String, kind: &'static str, usual: &[Usual]) -> Field {
    let mut usual = usual.iter();
    let found = usual.find(|usual| usual.key.eq_ignore_ascii_case(key));
    Field {
        key: key.to_owned(),
        value,
        kind,
        label: found.map(|usual| usual.label),
        unit: found.map_or("", |usual| usual.unit),
        options: found.map_or(&[], |usual| usual.options),
    }
}

/// Puts the usual settings first, in their order.
pub fn sort(fields: &mut [Field], usual: &[Usual]) {
    fields.sort_by_key(|field| {
        let mut usual = usual.iter();
        let found = usual.position(|usual| usual.key.eq_ignore_ascii_case(&field.key));
        found.unwrap_or(usize::MAX)
    });
}

/// Checks a new value of a setting that takes this.
pub fn check(kind: &str, value: &str) -> Result<(), String> {
    let is_valid = match kind {
        "number" => value.trim().parse().is_ok_and(f64::is_finite),
        "switch" => ["true", "false"].contains(&value),
        _ => value.len() <= LONGEST && !value.contains(char::is_control),
    };
    is_valid
        .then_some(())
        .ok_or_else(|| format!("{value:?} is no {kind}"))
}

/// Something in a map as its file has it.
#[derive(Debug, Clone, PartialEq)]
pub struct Body {
    /// Where the file puts it.
    pub place: Placement,
    /// The box around it before it is moved, turned and stretched.
    pub ends: [Point; 2],
    /// Whether the file has a size for it.
    pub can_size: bool,
}

impl Body {
    /// Describes something with corners that the file moves, turns and stretches.
    pub fn new(place: Placement, corners: &[Point]) -> Self {
        let (low, high) = bounds(corners);
        Self {
            place,
            ends: [low, high],
            can_size: true,
        }
    }

    /// Describes something of these parts, whose unit is this long.
    pub fn of_parts(place: Placement, parts: &[Part], unit: f64) -> Self {
        let corners = parts.iter().flat_map(Part::ends);
        let corners: Vec<_> = corners.map(|corner| corner * unit).collect();
        Self::new(place, &corners)
    }

    /// Describes something without a size, for which a small box stands.
    pub fn mark(place: Placement) -> Self {
        let end = Point::new(MARK, MARK, MARK);
        Self {
            place: Placement {
                scale: Point::new(1.0, 1.0, 1.0),
                ..place
            },
            ends: [end * -1.0, end],
            can_size: false,
        }
    }

    /// Returns the size of the box around it in its own directions.
    fn size(&self) -> Point {
        let [low, high] = self.ends;
        let size = (high - low).scaled(self.place.scale);
        Point::from(size.axes().map(f64::abs))
    }

    /// Returns the way from its place to the middle of the box around it, for a turn and a stretch.
    fn way(&self, rotation: Rotation, scale: Point) -> Point {
        let [low, high] = self.ends;
        rotation.apply(((low + high) * 0.5).scaled(scale))
    }

    /// Describes it for somebody who sees the map at this scale.
    pub fn item(&self, id: String, kind: &'static str, name: String, scale: f64) -> Item {
        let Placement {
            position, rotation, ..
        } = self.place;
        let middle = (position + self.way(rotation, self.place.scale)) * scale;
        Item {
            id,
            kind,
            name,
            middle: middle.axes(),
            size: (self.size() * scale).axes(),
            turn: rotation.degrees(),
            axes: rotation.axes().map(Point::axes),
            can_size: self.can_size,
            is_hidden: false,
            can_hide: false,
            change: None,
            mesh: None,
        }
    }

    /// Returns where the file must put it, so that the box around it is there in a map at this scale. What is mirrored
    /// stays so.
    pub fn put(
        &self,
        [middle, size, turn]: [[f64; 3]; 3],
        scale: f64,
    ) -> Result<Placement, String> {
        let numbers = [middle, size, turn];
        let mut numbers = numbers.as_flattened().iter();
        let is_usable = numbers.all(|number| number.is_finite() && number.abs() <= FARTHEST);
        if !is_usable || scale <= 0.0 {
            return Err("this is no usable place, size or turn".to_owned());
        }
        let [low, high] = self.ends;
        let [whole, old] = [(high - low).axes(), self.place.scale.axes()];
        let stretch = std::array::from_fn(|axis| {
            let is_flat = !self.can_size || whole[axis] <= 0.0;
            if is_flat {
                old[axis]
            } else {
                (size[axis].max(SMALLEST) / scale / whole[axis]).copysign(old[axis])
            }
        });
        let stretch = Point::from(stretch);
        let [roll, pitch, yaw] = turn;
        let rotation = Rotation::from_degrees(roll, pitch, yaw);
        Ok(Placement {
            position: Point::from(middle) * (1.0 / scale) - self.way(rotation, stretch),
            rotation,
            scale: stretch,
        })
    }

    /// Returns the place of a copy next to it.
    pub fn beside(&self) -> Placement {
        let way = Point::new(0.0, self.size().y + GAP, 0.0);
        Placement {
            position: self.place.position + self.place.rotation.apply(way),
            ..self.place
        }
    }
}

#[cfg(test)]
mod tests;
