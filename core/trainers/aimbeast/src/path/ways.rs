//! Decides at which points along a path the gates of a track stand: spread evenly, or only where the path bends.

#[cfg(test)]
mod tests;

use crate::path::gates::direction;
use crate::path::track::Track;
use contracts::model::map::Path;
use geometry::space::Point;
use geometry::space::bends;
use geometry::space::off_line;

/// Sharpest bend in degrees at a gate. At a sharper one, the bot would touch the gate before it again.
const SHARPEST: f64 = 135.0;

/// Bend in degrees from which on a way turns back, which the layers resolve instead.
const REVERSAL: f64 = 170.0;

/// Most rounds of leaving out the points at sharper bends.
const MOST_CUTS: usize = 20;

/// Distance in centimetres from a straight way within which a point gets no gate.
pub(crate) const STRAIGHT: f64 = 2.0;

/// Farthest that a track with gates only at bends may lie beside its path, in centimetres.
const BESIDE: f64 = 20.0;

/// Returns points along a closed path, all equally far apart and at most so far, from its first point on
/// and back to it.
pub(crate) fn even_points(corners: &[Point], spacing: f64) -> Vec<Point> {
    let mut closed = corners.to_vec();
    closed.extend(corners.first());
    let lengths = Vec::from_iter(closed.windows(2).map(|pair| (pair[1] - pair[0]).length()));
    let total: f64 = lengths.iter().sum();
    let count = (total / spacing).ceil().max(1.0) as usize;
    let step = total / count as f64;
    let mut found = Vec::with_capacity(count + 1);
    let (mut leg, mut start) = (0, 0.0);
    for number in 0..count {
        let distance = number as f64 * step;
        while leg + 1 < lengths.len() && start + lengths[leg] < distance {
            start += lengths[leg];
            leg += 1;
        }
        let share = if lengths[leg] > 0.0 {
            (distance - start) / lengths[leg]
        } else {
            0.0
        };
        found.push(closed[leg] + (closed[leg + 1] - closed[leg]) * share);
    }
    found.extend(corners.first());
    found
}

/// Leaves out the points of a closed path at bends of more than the sharpest, and spreads the others
/// evenly again with a spacing, until no bend is that sharp.
pub(crate) fn blunt(mut points: Vec<Point>, spacing: f64) -> Vec<Point> {
    for _ in 0..MOST_CUTS {
        let count = points.len() - 1;
        let way = |index: usize| direction(points[(index + 1) % count] - points[index % count]);
        let is_sharp = |index: usize| {
            let turn = way(index + count - 1).dot(way(index));
            turn < SHARPEST.to_radians().cos() && turn > REVERSAL.to_radians().cos()
        };
        let kept = Vec::from_iter(
            (0..count)
                .filter(|&index| !is_sharp(index))
                .map(|index| points[index]),
        );
        if kept.len() == count || kept.len() < 3 {
            break;
        }
        points = even_points(&kept, spacing);
    }
    points
}

/// Returns the points of a path with its first one again at the end.
pub(crate) fn closed(mut points: Vec<Point>) -> Vec<Point> {
    points.extend(points.first().copied());
    points
}

/// Returns the length of the way along points.
pub(crate) fn length(points: &[Point]) -> f64 {
    let ways = points.windows(2);
    ways.map(|ends| (ends[1] - ends[0]).length()).sum()
}

/// Returns a track for a body of a radius with gates only where a path bends. Leaves out gates without enough room, as
/// long as the track stays close to the path, so some of them may remain.
pub(crate) fn bent(path: &Path, radius: f64) -> Option<Track> {
    let way = closed(path.points.clone());
    let mut kept = bends(&path.points, STRAIGHT);
    loop {
        let points = closed(kept.iter().map(|&index| way[index]).collect());
        let track = Track::new(points, radius, path);
        let blocked = track.blocked().into_iter().filter(|&gate| gate > 0);
        let detours = blocked.map(|gate| (gate, detour(&way, &kept, gate)));
        let small = detours.filter(|(_, beside)| *beside <= BESIDE);
        let Some((gate, _)) = small.min_by(|one, other| one.1.total_cmp(&other.1)) else {
            return (kept.len() > 1).then_some(track);
        };
        kept.remove(gate);
    }
}

/// Returns how far a way lies beside a track along some of its points if the track leaves out one of them.
fn detour(way: &[Point], kept: &[usize], left_out: usize) -> f64 {
    let from = kept[left_out - 1];
    let to = kept.get(left_out + 1).copied().unwrap_or(way.len() - 1);
    let between = way[from..to].iter();
    between
        .map(|point| off_line(*point, way[from], way[to]))
        .fold(0.0, f64::max)
}
