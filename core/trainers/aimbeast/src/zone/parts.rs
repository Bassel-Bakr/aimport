//! Divides a zone into smaller ones for several launch pads.

use contracts::scenario::map::Zone;
use geometry::space::Point;

/// How fast the parts of a zone grow until there are not too many.
const GROWTH: f64 = 1.05;

/// Share of the radius of a body by which the parts of a zone end before their neighbours begin. Then a
/// body always touches one of them, and seldom another one.
const APART: f64 = 0.7;

/// Returns the point of a zone that is nearest to a place.
pub(crate) fn nearest(zone: &Zone, place: Point) -> Point {
    let way = place - zone.position;
    let axes = zone.rotation.axes().into_iter().zip(zone.size.axes());
    axes.fold(zone.position, |point, (axis, length)| {
        point + axis * axis.dot(way).clamp(-length / 2.0, length / 2.0)
    })
}

/// Divides a zone, seen from above, into at most so many parts that are as small as possible, but not
/// smaller than bodies with a radius.
pub(crate) fn divided(zone: &Zone, radius: f64, most: f64) -> Vec<Zone> {
    let axes = zone.rotation.axes();
    let sizes = zone.size.axes();
    let counts = |side: f64| {
        let axes = axes.iter().zip(sizes);
        let counts = axes.map(|(axis, size)| axis.x.hypot(axis.y) * size / side);
        counts
            .map(|count| count.floor().max(1.0))
            .collect::<Vec<_>>()
    };
    let mut side = 2.0 * radius.max(1.0);
    while counts(side).iter().product::<f64>() > most {
        side *= GROWTH;
    }
    let mut parts = vec![(zone.position, Vec::new())];
    for ((axis, size), count) in axes.iter().zip(sizes).zip(counts(side)) {
        let spans = spans(size, count as usize, radius * APART);
        let longer = parts.iter().flat_map(|(place, lengths)| {
            spans.iter().map(|[middle, length]| {
                let lengths = lengths.iter().copied().chain([*length]).collect();
                (*place + *axis * *middle, lengths)
            })
        });
        parts = longer.collect();
    }
    let parts = parts.into_iter().map(|(position, lengths)| Zone {
        position,
        size: Point::new(lengths[0], lengths[1], lengths[2]),
        ..zone.clone()
    });
    parts.collect()
}

/// Divides a length around 0 into parts with a gap to each side of where they meet, and returns the
/// middle and the length of each.
fn spans(length: f64, count: usize, gap: f64) -> Vec<[f64; 2]> {
    let step = length / count as f64;
    let spans = (0..count).map(|index| {
        let begin = index as f64 * step + if index > 0 { gap } else { 0.0 };
        let end = (index + 1) as f64 * step - if index + 1 < count { gap } else { 0.0 };
        [(begin + end - length) / 2.0, end - begin]
    });
    spans.collect()
}
