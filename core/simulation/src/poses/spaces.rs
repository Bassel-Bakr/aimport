//! Sequences on a grid of two values, such as the direction and the speed, between which a model walks or aims (`BlendSpacePlayer`).

use super::mixing;
use crate::SIMULATION;
use crate::arena::skins::Bone;

/// One of the two values of a grid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Axis {
    /// The least and the largest value.
    pub ends: [f64; 2],
    /// The number of parts between these.
    pub parts: usize,
}

/// A corner of the grid: up to three sequences, with how much of each there is.
pub type Corner = [Option<(usize, f64)>; 3];

/// A sequence of a grid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sequence {
    /// The number of its animation. A grid can have the same one more than once.
    pub animation: usize,
    /// How many seconds it takes.
    pub length: f64,
    /// How fast it plays, by its own file.
    pub own_pace: f64,
    /// How many times as fast the grid plays it.
    pub pace: f64,
}

/// A grid of sequences.
#[derive(Debug, Clone, PartialEq)]
pub struct Space {
    /// Both values.
    pub axes: [Axis; 2],
    /// All corners: those of the first value of the first axis, then those of the second one, and so on.
    pub corners: Vec<Corner>,
    /// All sequences.
    pub sequences: Vec<Sequence>,
    /// Whether they begin again after their end.
    pub repeats: bool,
}

/// How much there is of a sequence.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Piece {
    /// The number of the sequence.
    sequence: usize,
    /// How much of it there is.
    weight: f64,
    /// How many times as fast the grid plays it.
    pace: f64,
}

/// Plays a grid of sequences.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Player {
    /// The sequences that play now, from the one that there is most of on.
    pieces: Vec<Piece>,
    /// How far all of them are, from 0 to 1.
    far: f64,
    /// The two values that it took last.
    values: [f64; 2],
}

impl Axis {
    /// Returns between which parts a value is (0x142a97350).
    fn at(&self, value: f64) -> f64 {
        let [least, most] = self.ends;
        (value.clamp(least, most) - least) * self.parts as f64 / (most - least)
    }
}

impl Space {
    /// Returns the four corners around two values, with how much of each there is (0x142a96940).
    fn around(&self, values: [f64; 2]) -> impl Iterator<Item = (&Corner, f64)> {
        let [across, along] = [0, 1].map(|axis| self.axes[axis].at(values[axis]));
        let [column, row] = [across, along].map(f64::trunc);
        let [right, up] = [across - column, along - row];
        let rows = self.axes[1].parts + 1;
        let corners = [
            (0, 0, (1.0 - up) * (1.0 - right)),
            (1, 0, (1.0 - up) * right),
            (0, 1, (1.0 - right) * up),
            (1, 1, up * right),
        ];
        corners
            .into_iter()
            .filter_map(move |(aside, above, weight)| {
                let index = (column as usize + aside) * rows + row as usize + above;
                Some((self.corners.get(index)?, weight))
            })
    }
}

impl Player {
    /// Lets some time pass, multiplied by the pace of the node, with the two values that are wanted now (0x142aa8640). The blend spaces of
    /// KovaaKs name no time in which these values or the weights follow, and their sequences have no marks for the feet.
    /// In a frame of nearly no length, such as the first one of a model, it keeps the values that it has (0x142a52ed0).
    pub fn step(&mut self, space: &Space, values: [f64; 2], [frame, pace]: [f64; 2]) {
        if frame > SIMULATION.poses.moment {
            self.values = values;
        }
        let time = frame * pace;
        self.choose(space, self.values);
        if self.pieces.is_empty() {
            return;
        }
        let length = self.length(space);
        if length == 0.0 {
            self.far = 0.0;
            return;
        }
        self.far = onward(self.far * length + time, length, space.repeats) / length;
    }

    /// Begins anew, also with its values.
    pub fn restart(&mut self) {
        self.far = 0.0;
        self.values = [0.0; 2];
    }

    /// Finds the sequences for two values and how much of each there is (0x142a9ad20).
    fn choose(&mut self, space: &Space, values: [f64; 2]) {
        self.pieces.clear();
        for (corner, weight) in space.around(values) {
            for &(sequence, share) in corner.iter().flatten() {
                let more = weight * share;
                if let Some(piece) = self
                    .pieces
                    .iter_mut()
                    .find(|piece| piece.sequence == sequence)
                {
                    piece.weight += more;
                } else {
                    let pace = space.sequences[sequence].pace;
                    self.pieces.extend([Piece {
                        sequence,
                        weight: more,
                        pace,
                    }]);
                }
            }
        }
        self.unite(space);
        self.pieces
            .sort_unstable_by(|one, other| other.weight.total_cmp(&one.weight));
        self.pieces
            .retain(|piece| piece.weight >= SIMULATION.poses.nothing);
        let total: f64 = self.pieces.iter().map(|piece| piece.weight).sum();
        for piece in &mut self.pieces {
            piece.weight /= total;
        }
    }

    /// Makes one of the sequences that have the same animation.
    fn unite(&mut self, space: &Space) {
        let animation = |piece: &Piece| space.sequences[piece.sequence].animation;
        let mut index = 0;
        while index < self.pieces.len() {
            let piece = self.pieces[index];
            let same = self.pieces[..index]
                .iter_mut()
                .find(|first| animation(first) == animation(&piece));
            let Some(first) = same else {
                index += 1;
                continue;
            };
            let total = first.weight + piece.weight;
            if total > SIMULATION.poses.flat {
                first.pace = (first.weight * first.pace + piece.weight * piece.pace) / total;
            }
            first.weight = total;
            self.pieces.remove(index);
        }
    }

    /// Returns how many seconds the sequences take together (0x142a936d0).
    fn length(&self, space: &Space) -> f64 {
        let length = |piece: &Piece| {
            let Sequence {
                length, own_pace, ..
            } = space.sequences[piece.sequence];
            let pace = piece.pace * own_pace;
            let pace = if pace == 0.0 { 1.0 } else { pace.abs() };
            length / pace * piece.weight
        };
        self.pieces.iter().map(length).sum()
    }

    /// Returns the sequences that play now, with the second that each is at and how much of it there is.
    pub fn playing<'a>(&'a self, space: &'a Space) -> impl Iterator<Item = (usize, f64, f64)> + 'a {
        self.pieces.iter().map(
            |&Piece {
                 sequence, weight, ..
             }| {
                let Sequence {
                    length,
                    own_pace,
                    pace,
                    ..
                } = space.sequences[sequence];
                let far = if pace * own_pace < 0.0 {
                    1.0 - self.far
                } else {
                    self.far
                };
                (sequence, far * length, weight)
            },
        )
    }

    /// Mixes the poses of the sequences that play now, in their order (0x142a939b0).
    pub fn mix(&self, poses: &[Vec<Bone>], pose: &mut Vec<Bone>) {
        let weights = self.pieces.iter().map(|piece| piece.weight);
        mixing::mix(poses.iter().map(Vec::as_slice).zip(weights), pose);
        mixing::tidy(pose);
    }
}

/// Returns the second that a sequence is at after it has moved on (0x142a147c0).
pub fn onward(second: f64, length: f64, repeats: bool) -> f64 {
    if (0.0..=length).contains(&second) {
        return second;
    }
    if !repeats {
        return second.clamp(0.0, length);
    }
    second.rem_euclid(length)
}
