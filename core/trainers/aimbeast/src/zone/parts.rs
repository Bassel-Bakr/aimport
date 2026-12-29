//! Divides a zone into smaller ones for several launch pads.

use crate::AIMBEAST;
use contracts::scenario::map::Zone;
use geometry::maths::Maths;
use geometry::space::Point;

/// Returns the point of a zone that is nearest to a place.
pub(crate) fn nearest(zone: &Zone, place: Point) -> Point {
    let way = place - zone.position;
    let axes = zone.rotation.axes().into_iter().zip(zone.size.axes());
    axes.fold(zone.position, |point, (axis, length)| {
        point + axis * axis.dot(way).clamp(-length / 2.0, length / 2.0)
    })
}

/// Divides a zone, seen from above, into at most so many parts that are as small as possible, but not
/// smaller than bodies with a radius. With gaps between them, such a body seldom touches two, but it can also come to rest between them.
pub(crate) fn divided(zone: &Zone, radius: f64, most: f64, has_gaps: bool) -> Vec<Zone> {
    let axes = zone.rotation.axes();
    let sizes = zone.size.axes();
    let counts = |side: f64| {
        let axes = axes.iter().zip(sizes);
        let counts = axes.map(|(axis, size)| axis.x.hypotenuse(axis.y) * size / side);
        counts
            .map(|count| count.floor().max(1.0))
            .collect::<Vec<_>>()
    };
    let mut side = 2.0 * radius.max(1.0);
    while counts(side).iter().product::<f64>() > most {
        side *= AIMBEAST.zone_parts.growth;
    }
    let mut parts = vec![(zone.position, Vec::new())];
    for ((axis, size), count) in axes.iter().zip(sizes).zip(counts(side)) {
        let gap = if has_gaps {
            radius * AIMBEAST.zone_parts.apart
        } else {
            0.0
        };
        let spans = spans(size, count as usize, gap);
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
