//! Sequences of poses, with the keys of each bone, and the pose of a model at some second of them (0x142a6ffa0 and 0x142a300d0).

use super::mixing::{alike, times, unit};
use crate::arena::skins::Bone;
use geometry::space::{Point, Rotation};

/// The values that something has during a sequence.
#[derive(Debug, Clone, PartialEq)]
pub struct Keys<T> {
    /// The values. Without any, the sequence does not say what it has.
    pub values: Vec<T>,
    /// The number of the frame of each value. Without any, all of them are equally far from each other.
    pub frames: Vec<u32>,
}

/// What a sequence says about a bone, seen from the bone that it hangs on.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Track {
    /// The name of the bone.
    pub bone: String,
    /// How it is turned.
    pub turns: Keys<Rotation>,
    /// Where it is.
    pub places: Keys<Point>,
    /// How big it is.
    pub scales: Keys<Point>,
}

/// A sequence of poses.
#[derive(Debug, Clone, PartialEq)]
pub struct Sequence {
    /// How many seconds it takes.
    pub length: f64,
    /// The number of its frames.
    pub frames: usize,
    /// How fast it plays, by its own file.
    pub pace: f64,
    /// Whether it only says what changes in another pose.
    pub is_extra: bool,
    /// Whether it says anything about scales.
    pub has_scales: bool,
    /// What it says about its bones. For all others, it says nothing.
    pub tracks: Vec<Track>,
}

/// A bone of a model, and what is needed to find it in a sequence.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slot {
    /// The number of its track in the sequence, if it has one.
    pub track: Option<usize>,
    /// Whether it keeps the place that it has in the model (mode 1 of the bones of a skeleton).
    pub is_fixed: bool,
    /// What it has without an animation.
    pub own: Bone,
}

impl<T> Default for Keys<T> {
    fn default() -> Self {
        Self {
            values: Vec::new(),
            frames: Vec::new(),
        }
    }
}

impl<T: Copy> Keys<T> {
    /// Returns the values around some share of a sequence, and how far it is from the first one to the second one (0x142a35210).
    fn around(&self, share: f64, frames: usize) -> Option<(T, T, f64)> {
        let last = self.values.len().checked_sub(1)?;
        if last == 0 || share <= 0.0 {
            return Some((self.values[0], self.values[0], 0.0));
        }
        if share >= 1.0 {
            return Some((self.values[last], self.values[last], 0.0));
        }
        let (first, far) = if self.frames.is_empty() {
            let at = share * last as f64;
            (at as usize, at.fract())
        } else {
            self.search(share * (frames - 1) as f64)
        };
        Some((self.values[first], self.values[(first + 1).min(last)], far))
    }

    /// Finds the last value that is not after a frame, and how far it is from there to the next one.
    fn search(&self, frame: f64) -> (usize, f64) {
        let whole = frame as u32;
        let first = self
            .frames
            .partition_point(|own| *own <= whole)
            .saturating_sub(1);
        let next = self.frames[(first + 1).min(self.frames.len() - 1)];
        let own = self.frames[first];
        (
            first,
            (frame - f64::from(own)) / f64::from(next.saturating_sub(own).max(1)),
        )
    }
}

impl Sequence {
    /// Returns the pose at some second, with the bones of a model that has a slot for each of them. If the first track is that of the first
    /// bone, this bone has its full size without a word about scales (0x142a2f850).
    pub fn pose(&self, slots: &[Slot], second: f64, pose: &mut Vec<Bone>) {
        let share = if self.length > 0.0 {
            second / self.length
        } else {
            0.0
        };
        pose.clear();
        pose.extend(slots.iter().map(|slot| self.bone(slot, share)));
        if let (Some(first), Some(0), false) = (
            pose.first_mut(),
            slots.first().and_then(|slot| slot.track),
            self.has_scales,
        ) {
            first.scale = Point::new(1.0, 1.0, 1.0);
        }
    }

    /// Returns a bone at some share of the sequence. One that the sequence says nothing about stays as the model has it, or does not change
    /// anything.
    fn bone(&self, slot: &Slot, share: f64) -> Bone {
        let still = if self.is_extra { NOTHING } else { slot.own };
        let Some(track) = slot.track.map(|track| &self.tracks[track]) else {
            return still;
        };
        let turn = track.turns.around(share, self.frames);
        let place = track.places.around(share, self.frames);
        let scale = track.scales.around(share, self.frames);
        Bone {
            place: if slot.is_fixed {
                still.place
            } else {
                place.map_or(Point::default(), between)
            },
            turn: turn.map_or(Rotation::default(), |(first, next, far)| {
                turned(first, next, far)
            }),
            scale: if self.has_scales {
                scale.map_or(Point::default(), between)
            } else {
                still.scale
            },
        }
    }
}

/// A bone that changes nothing when it is added.
const NOTHING: Bone = Bone {
    place: Point {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    },
    turn: Rotation {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        w: 1.0,
    },
    scale: Point {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    },
};

/// Returns a point on the way between two others.
fn between((first, next, far): (Point, Point, f64)) -> Point {
    first + (next - first) * far
}

/// Returns a turn between two others, on the shorter way.
fn turned(first: Rotation, next: Rotation, far: f64) -> Rotation {
    if first == next {
        return first;
    }
    let side = if alike(first, next) < 0.0 { -1.0 } else { 1.0 };
    let (first, next) = (times(first, (1.0 - far) * side), times(next, far));
    unit(Rotation {
        x: first.x + next.x,
        y: first.y + next.y,
        z: first.z + next.z,
        w: first.w + next.w,
    })
}
