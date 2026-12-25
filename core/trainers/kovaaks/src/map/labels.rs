//! Reads text labels, and what somebody sees of a picture that is made of them (docs/builder.md).

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use crate::file::json::{placement, property};
use crate::file::value::Value;
use contracts::scenario::map::{Look, Patch};
use geometry::mesh::Placement;
use geometry::space::Point;

/// The name of a label.
pub(crate) const LABEL: &str = "TextLabel";

/// The sign that stands for a cell.
const SIGN: char = '|';

/// The distance between the middles of two such signs, as a share of the size of the letters.
const ADVANCE: f64 = 6.0 / 26.0;

/// The width of such a sign, as a share of this distance.
const WIDE: f64 = 0.4;

/// The height of such a sign, as a share of a line, which is as high as the size of the letters.
const HIGH: f64 = 0.69;

/// Parts of a unit that tell two places apart.
const PARTS: f64 = 1024.0;

/// A text label, in the unit of its map.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Label {
    /// Where its middle is.
    pub(crate) place: Placement,
    /// The number of its group, if it has any.
    pub(crate) group: Option<u64>,
    /// The size of its letters.
    size: f64,
    /// Its red, green and blue.
    colour: [u8; 3],
    /// Its text.
    text: String,
}

/// The left, the right, the lower and the upper end of a rectangle, seen from a point by somebody who reads the label.
type Bar = [f64; 4];

/// Returns the light that a part of a colour on a screen stands for. Both go from 0 to 255.
pub(crate) fn dimmed(part: u8) -> u8 {
    let part = f64::from(part) / 255.0;
    let light = if part <= 0.04045 {
        part / 12.92
    } else {
        ((part + 0.055) / 1.055).powf(2.4)
    };
    (light * 255.0).round() as u8
}

/// Returns the part of a colour on a screen that stands for some light. Both go from 0 to 255.
fn lit(light: u8) -> u8 {
    let light = f64::from(light) / 255.0;
    let part = if light <= 0.003_130_8 {
        light * 12.92
    } else {
        1.055 * light.powf(1.0 / 2.4) - 0.055
    };
    (part * 255.0).round() as u8
}

/// Reads a colour such as `ff8800`, which may have an opacity behind it.
pub(crate) fn parse(colour: &str) -> Option<[u8; 3]> {
    let part = |start: usize| u8::from_str_radix(colour.get(start..start + 2)?, 16).ok();
    Some([part(0)?, part(2)?, part(4)?])
}

/// Reads a label.
pub(crate) fn read(object: &Value) -> Option<Label> {
    if object["name"].as_str() != Some(LABEL) {
        return None;
    }
    Some(Label {
        place: placement(object)?,
        group: object["group"].as_u64(),
        size: property(object, "FontSize").as_f64()?,
        colour: parse(property(object, "TextColor").as_str()?)?.map(lit),
        text: property(object, "Text").as_str()?.to_owned(),
    })
}

impl Label {
    /// Returns the size of its letters.
    pub(crate) fn size(&self) -> f64 {
        self.size
    }

    /// Returns the distance between two signs and between two lines.
    fn steps(&self) -> [f64; 2] {
        let scale = self.place.scale;
        [self.size * ADVANCE * scale.y, self.size * scale.z]
    }

    /// Returns what its signs fill, seen from its middle.
    fn bars(&self) -> Vec<Bar> {
        let [wide, high] = self.steps();
        let count = self.text.split('\n').count() as f64;
        let rows = self.text.split('\n').enumerate();
        let bars = rows.flat_map(|(row, line)| {
            let half = line.chars().count() as f64 / 2.0;
            let up = (count / 2.0 - row as f64 - 0.5) * high;
            let signs = line.chars().enumerate().filter(|(_, sign)| *sign == SIGN);
            signs.map(move |(column, _)| {
                let right = (column as f64 + 0.5 - half) * wide;
                let [x, y] = [wide * WIDE / 2.0, high * HIGH / 2.0];
                [right - x, right + x, up - y, up + y]
            })
        });
        bars.collect()
    }

    /// Returns what it fills. Letters count as large as the text.
    fn filled(&self) -> Vec<Bar> {
        let bars = self.bars();
        if !bars.is_empty() {
            return bars;
        }
        let [wide, high] = self.steps();
        let longest = self.text.split('\n').map(|line| line.chars().count()).max();
        let x = longest.unwrap_or_default() as f64 * wide / 2.0;
        let y = self.text.split('\n').count() as f64 * high / 2.0;
        vec![[-x, x, -y, y]]
    }

    /// Returns where its middle is for somebody at the middle of another one who looks as that one stands: ahead, to the
    /// right and up.
    pub(crate) fn seen_from(&self, other: &Placement) -> Point {
        let way = self.place.position - other.position;
        Point::from(other.rotation.axes().map(|axis| axis.dot(way)))
    }

    /// Returns the corners of what it fills in the same way. Those of labels in one plane have the same depth.
    pub(crate) fn corners(&self, other: &Placement) -> Vec<Point> {
        let middle = self.seen_from(other);
        let depth = (middle.x * PARTS).round() / PARTS;
        let middle = Point { x: depth, ..middle };
        let bars = self.filled().into_iter();
        let corners = bars.flat_map(|[left, right, low, high]| {
            [(left, low), (right, high)].map(|(x, z)| middle + Point::new(0.0, -x, z))
        });
        corners.collect()
    }

    /// Tells whether another label goes on where this one leaves gaps.
    fn is_continued(&self, other: &Self) -> bool {
        let is_same = self.group == other.group
            && self.colour == other.colour
            && self.size == other.size
            && self.place.scale == other.place.scale
            && self.place.rotation == other.place.rotation;
        is_same && other.seen_from(&self.place).x.abs() * PARTS < 1.0
    }
}

/// Joins rectangles that have the same ends in one direction and touch each other in the other one.
fn merge(mut bars: Vec<Bar>, [from, to, low, high]: [usize; 4]) -> Vec<Bar> {
    let key = |bar: &Bar| [from, to, low].map(|end| (bar[end] * PARTS).round() as i64);
    bars.sort_by_key(key);
    let mut joined: Vec<Bar> = Vec::with_capacity(bars.len());
    for bar in bars {
        match joined.last_mut() {
            Some(last)
                if key(last)[..2] == key(&bar)[..2] && bar[low] <= last[high] + 1.0 / PARTS =>
            {
                last[high] = last[high].max(bar[high]);
            }
            _ => joined.push(bar),
        }
    }
    joined
}

/// Returns the triangles that somebody sees of labels in one plane.
fn triangles(labels: &[Label]) -> Vec<[Point; 3]> {
    let Some(Label { place, .. }) = labels.first() else {
        return Vec::new();
    };
    let bars = labels.iter().flat_map(|label| {
        let way = label.seen_from(place);
        let bars = label.bars().into_iter();
        bars.map(move |[left, right, low, high]| {
            [left - way.y, right - way.y, low + way.z, high + way.z]
        })
    });
    let bars = merge(merge(bars.collect(), [2, 3, 0, 1]), [0, 1, 2, 3]);
    let corner = |x: f64, z: f64| place.position + place.rotation.apply(Point::new(0.0, -x, z));
    let triangles = bars.into_iter().flat_map(|[left, right, low, high]| {
        let [a, b] = [corner(left, low), corner(right, low)];
        let [c, d] = [corner(right, high), corner(left, high)];
        [[a, b, c], [a, c, d]]
    });
    triangles.collect()
}

/// Returns what somebody sees of the cells of labels.
pub(crate) fn look(labels: &[Label]) -> Option<Look> {
    let mut parts: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for labels in labels.chunk_by(Label::is_continued) {
        let triangles = triangles(labels);
        if !triangles.is_empty() {
            parts.entry(labels[0].colour).or_default().extend(triangles);
        }
    }
    let parts = parts.into_iter().map(|(colour, triangles)| Patch {
        colour: Some(colour),
        triangles,
    });
    let parts: Vec<_> = parts.collect();
    (!parts.is_empty()).then_some(Look {
        solids: 0..0,
        parts,
    })
}
