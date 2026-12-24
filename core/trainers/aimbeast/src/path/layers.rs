//! Moves parts of tracks that come too close to each other to layers in depth, as the player sees them.

#[cfg(test)]
mod tests;

use crate::path::gates::ALLOWED;
use crate::path::gates::direction;
use crate::path::gates::reach;
use crate::path::track::NEIGHBOURS;
use crate::path::track::Track;
use geometry::space::Point;
use geometry::space::off_line;
use physics::obstacles::Obstacles;

/// Most layers in depth of all tracks.
const MOST_LAYERS: usize = 4;

/// Least distance of a layer to the player, as a share of that of the path.
const NEAREST: f64 = 0.5;

/// A point of a track in its layer.
struct Placed {
    /// Number of its track.
    track: usize,
    /// Its number along the track.
    index: usize,
    /// Number of points of the track.
    count: usize,
    /// The point before it on the track, if there is one.
    before: Option<Point>,
    /// Where it is.
    place: Point,
    /// Radius of the body that comes there.
    radius: f64,
}

impl Placed {
    /// Tells whether a body could touch the gates of both points at once, or, if the ways between the points count too,
    /// the gate of one on its way to the other. Points that follow each other on a track do not count.
    fn is_near(&self, other: &Self, with_ways: bool) -> bool {
        let apart = self.index.abs_diff(other.index);
        let apart = if self.track == other.track {
            apart.min(self.count - apart)
        } else {
            usize::MAX
        };
        let gap = reach(self.radius.max(other.radius));
        let is_on = |one: &Self, other: &Self| {
            let before = one.before.unwrap_or(one.place);
            off_line(other.place, before, one.place) <= gap
        };
        let is_close = (self.place - other.place).length() <= gap;
        let has_ways = with_ways && apart > NEIGHBOURS + 1;
        apart > NEIGHBOURS && is_close || has_ways && (is_on(self, other) || is_on(other, self))
    }
}

/// Gives the points of all tracks their layers in depth, away from the player, or towards the player if something
/// solid is in the way there. The ways between the points may count too. Returns for each track how much farther its farthest point lies, which is negative for
/// nearer ones, or nothing if a point finds no free layer.
pub(crate) fn layer(
    tracks: &mut [Track],
    eyes: Point,
    others: &[(Point, f64)],
    walls: &Obstacles,
    with_ways: bool,
) -> Option<Vec<f64>> {
    let (new, deeper) = [1.0, -1.0].into_iter().find_map(|side| {
        let mut new = tracks.to_vec();
        let deeper = stack(&mut new, eyes, others, side, with_ways)?;
        let is_clear = new.iter().all(|track| track.is_clear(walls));
        is_clear.then_some((new, deeper))
    })?;
    tracks.clone_from_slice(&new);
    Some(deeper)
}

/// Gives the points of all tracks their layers on one side: 1 is away from the eyes of the player, -1 is towards them.
/// The ways between the points may count too. Builds their gates. Returns how much farther the farthest point of each track lies, or nothing if a point finds no
/// free layer.
fn stack(
    tracks: &mut [Track],
    eyes: Point,
    obstacles: &[(Point, f64)],
    side: f64,
    with_ways: bool,
) -> Option<Vec<f64>> {
    let mut placed: Vec<Placed> = Vec::new();
    let mut deeper = Vec::with_capacity(tracks.len());
    for (number, track) in tracks.iter_mut().enumerate() {
        let count = track.points.len() - 1;
        let mut layers = Vec::with_capacity(count);
        let mut current = 0;
        let step = side * (reach(track.radius) + ALLOWED);
        for index in 0..count {
            let point = track.points[index];
            let moved = |layer: usize| point + direction(point - eyes) * (layer as f64 * step);
            let is_free = |layer: usize| {
                let place = moved(layer);
                let new = Placed {
                    track: number,
                    index,
                    count,
                    before: placed.last().filter(|_| index > 0).map(|last| last.place),
                    place,
                    radius: track.radius,
                };
                let mut earlier = placed.iter();
                let near_points = earlier.any(|other| new.is_near(other, with_ways));
                let mut fixed = obstacles.iter();
                let near_obstacle = fixed.any(|&(other_place, radius)| {
                    (other_place - place).length() <= reach(track.radius) / 2.0 + radius
                });
                let is_far = (place - eyes).length() >= NEAREST * (point - eyes).length();
                !near_points && !near_obstacle && is_far
            };
            if !is_free(current) {
                current = (0..MOST_LAYERS).find(|&layer| is_free(layer))?;
            }
            placed.push(Placed {
                track: number,
                index,
                count,
                before: placed.last().filter(|_| index > 0).map(|last| last.place),
                place: moved(current),
                radius: track.radius,
            });
            layers.push(current);
        }
        let old = track.points.clone();
        for (point, layer) in track.points.iter_mut().zip(&layers) {
            *point = *point + direction(*point - eyes) * (*layer as f64 * step);
        }
        let last = count;
        track.points[last] = track.points[0];
        track.keep_time(&old);
        let deepest = layers.iter().copied().max().unwrap_or_default();
        deeper.push(deepest as f64 * step);
    }
    Some(deeper)
}
