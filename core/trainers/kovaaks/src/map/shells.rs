//! The flat sides of the brushes that have nothing behind them. The game's files say that most meshes of brushes stop things with their
//! triangles only, so that a round one has exactly the sides of its mesh, and none between the parts from which AimPort builds it. They
//! are measured in the triangles that these meshes have for the physics, and have the same area and volume as these. Four of them, such
//! as `Dome`, have sides in no order there. Only the files of the game have these, so the ones here are regular and a bit beside them.
//!
//! A mesh that is not in the list is one convex body, whose sides come from its corners.

use crate::KOVAAKS;
use constants::Numbers;
use geometry::maths::Maths;
use geometry::mesh::{Axis, Placement};
use geometry::space::Point;
use serde::Deserialize;
use std::collections::BTreeMap;

/// A flat side, by its corners. Seen from outside, they turn to the left on paper, where x leads to the right and y up.
pub(crate) type Side = Vec<Point>;

/// The forms of all meshes that are not one convex body.
static SHELLS: Numbers<BTreeMap<String, Vec<Form>>> = Numbers::new("kovaaks/shells");

/// Reads the forms of all meshes.
pub(crate) fn load() {
    SHELLS.load();
}

/// A piece of an outline.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Piece {
    /// A corner.
    Corner([f64; 2]),
    /// Corners on a part of a circle.
    Arc {
        /// The middle of the circle.
        middle: [f64; 2],
        /// Its radius.
        radius: f64,
        /// The angle of the first corner in degrees.
        from: f64,
        /// The angle of the last corner.
        to: f64,
        /// How many sides are between both.
        steps: u32,
    },
}

/// Some sides of a mesh. Outlines turn to the left around what is solid.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Form {
    /// A body with the same outline everywhere along an axis.
    Lifted {
        /// The axis.
        axis: Axis,
        /// Where the body begins and ends there.
        ends: [f64; 2],
        /// The outline, along the two axes that follow.
        outline: Vec<Piece>,
        /// Whether nothing is between the last corner and the first one.
        #[serde(default)]
        is_open: bool,
    },
    /// One flat side. Its outline turns to the right if it looks back along the axis.
    Flat {
        /// The axis at right angles to it.
        axis: Axis,
        /// Where it is there.
        at: f64,
        /// The outline, along the two axes that follow.
        outline: Vec<Piece>,
    },
    /// A body that an outline makes on its way around an axis.
    Turned {
        /// The axis.
        axis: Axis,
        /// Where the axis is, along the two that follow.
        middle: [f64; 2],
        /// The angle at which it begins, in degrees.
        from: f64,
        /// The angle at which it ends.
        to: f64,
        /// How many sides are between both.
        steps: u32,
        /// The outline: the distances of its corners from the axis, and where they are along it.
        outline: Vec<Piece>,
        /// Whether nothing is between the last corner and the first one, and at both ends.
        #[serde(default)]
        is_open: bool,
    },
    /// A body between the same corners at several places. The outline is flat along the first axis.
    Swept(Vec<Vec<[f64; 3]>>),
    /// A round body along the upright axis, from rings with a radius, a height, a number of corners and the angle of the first one.
    Rings(Vec<(f64, f64, u32, f64)>),
    /// The same sides several times.
    Repeated {
        /// How often.
        count: u32,
        /// How far each is turned around the upright axis from the one before, in degrees.
        turn: f64,
        /// How much higher each is.
        rise: f64,
        /// The sides.
        form: Box<Form>,
    },
}

/// Tells whether two points are at the same place.
fn is_same(one: Point, other: Point) -> bool {
    (one - other).length() < KOVAAKS.map_shells.same
}

/// Returns a place with this distance along an axis, and these along the two that follow.
fn along(axis: Axis, [aside, further]: [f64; 2], far: f64) -> Point {
    match axis {
        Axis::X => Point::new(far, aside, further),
        Axis::Y => Point::new(further, far, aside),
        Axis::Z => Point::new(aside, further, far),
        Axis::Left => Point::new(aside, -far, further),
    }
}

/// Returns a corner of a circle.
fn around([x, y]: [f64; 2], radius: f64, angle: f64) -> [f64; 2] {
    let (sine, cosine) = angle.to_radians().sine_cosine();
    [x + radius * cosine, y + radius * sine]
}

/// Returns the angle after a part of the steps from one to another.
fn between(from: f64, to: f64, step: u32, steps: u32) -> f64 {
    from + (to - from) * f64::from(step) / f64::from(steps)
}

/// Returns the corners of an outline, each once.
fn corners(outline: &[Piece]) -> Vec<[f64; 2]> {
    let mut found: Vec<[f64; 2]> = Vec::new();
    let flat = |[x, y]: [f64; 2]| Point::new(x, y, 0.0);
    let all = outline.iter().flat_map(|piece| match *piece {
        Piece::Corner(corner) => vec![corner],
        Piece::Arc {
            middle,
            radius,
            from,
            to,
            steps,
        } => {
            let angles = (0..=steps).map(|step| between(from, to, step, steps));
            angles.map(|angle| around(middle, radius, angle)).collect()
        }
    });
    for corner in all {
        if !found
            .last()
            .is_some_and(|last| is_same(flat(*last), flat(corner)))
        {
            found.push(corner);
        }
    }
    if found.len() > 1 && is_same(flat(found[0]), flat(found[found.len() - 1])) {
        found.pop();
    }
    found
}

/// Cuts an outline into triangles, which turn like it does.
fn triangles(outline: &[[f64; 2]]) -> Vec<[usize; 3]> {
    let turn = |[a, b, c]: [usize; 3]| {
        let [from, to, other] = [outline[a], outline[b], outline[c]];
        (to[0] - from[0]) * (other[1] - from[1]) - (to[1] - from[1]) * (other[0] - from[0])
    };
    let whole: f64 = (2..outline.len())
        .map(|index| turn([0, index - 1, index]))
        .sum();
    let mut left: Vec<_> = (0..outline.len()).collect();
    if whole < 0.0 {
        left.reverse();
    }
    let mut found = Vec::new();
    while left.len() > 2 {
        let count = left.len();
        let ear = (0..count).find(|index| {
            let [a, b, c] = [
                left[(index + count - 1) % count],
                left[*index],
                left[(index + 1) % count],
            ];
            let is_in = |other: usize| {
                [[a, b, other], [b, c, other], [c, a, other]]
                    .map(&turn)
                    .iter()
                    .all(|turn| *turn >= -KOVAAKS.map_shells.flat)
            };
            let mut others = left.iter().filter(|other| ![a, b, c].contains(other));
            turn([a, b, c]) > KOVAAKS.map_shells.flat && !others.any(|other| is_in(*other))
        });
        let Some(index) = ear else {
            break;
        };
        let [a, c] = [left[(index + count - 1) % count], left[(index + 1) % count]];
        let b = left.remove(index);
        found.push(if whole < 0.0 { [c, b, a] } else { [a, b, c] });
    }
    found
}

/// Returns a side without corners that it has twice, if any side is left.
fn side(corners: impl IntoIterator<Item = Point>) -> Option<Side> {
    let mut found = Side::new();
    for corner in corners {
        if !found.iter().any(|known| is_same(*known, corner)) {
            found.push(corner);
        }
    }
    (found.len() > 2).then_some(found)
}

/// Returns the sides between two outlines with the same number of corners.
fn walls(one: &[Point], other: &[Point], is_open: bool) -> Vec<Side> {
    let count = one.len();
    let all = (0..count - usize::from(is_open)).filter_map(|index| {
        let next = (index + 1) % count;
        side([one[index], one[next], other[next], other[index]])
    });
    all.collect()
}

/// Returns the sides at both ends of a body that is cut like this outline.
fn ends(outline: &[[f64; 2]], first: &[Point], last: &[Point]) -> Vec<Side> {
    let pieces = triangles(outline).into_iter().flat_map(|[a, b, c]| {
        [
            vec![last[a], last[b], last[c]],
            vec![first[c], first[b], first[a]],
        ]
    });
    pieces.collect()
}

/// Returns the sides between two rings. Each corner of the finer one belongs to the nearest one of the other.
fn belt(low: &(f64, f64, u32, f64), high: &(f64, f64, u32, f64)) -> Vec<Side> {
    let place = |ring: &(f64, f64, u32, f64), index: u32| {
        let angle = between(ring.3, ring.3 + 360.0, index, ring.2);
        let [x, y] = around([0.0; 2], ring.0, angle);
        Point::new(x, y, ring.1)
    };
    let is_turned = low.2 < high.2;
    let (fine, rough) = if is_turned { (high, low) } else { (low, high) };
    let nearest = |index: u32| {
        let angle = between(fine.3, fine.3 + 360.0, index, fine.2) - rough.3;
        let share = angle / 360.0 * f64::from(rough.2);
        (share - KOVAAKS.map_shells.same)
            .round()
            .rem_euclid(f64::from(rough.2)) as u32
    };
    let all = (0..fine.2).filter_map(|index| {
        let (here, next) = (nearest(index), nearest(index + 1));
        side([
            place(fine, index),
            place(fine, index + 1),
            place(rough, next),
            place(rough, here),
        ])
    });
    let all = all.flat_map(|found| {
        let is_flat = fine.2 == rough.2 || found.len() < 4;
        if is_flat {
            vec![found]
        } else {
            vec![
                vec![found[0], found[1], found[3]],
                vec![found[1], found[2], found[3]],
            ]
        }
    });
    all.map(|mut found| {
        if is_turned {
            found.reverse();
        }
        found
    })
    .collect()
}

impl Form {
    /// Returns its sides.
    fn sides(&self) -> Vec<Side> {
        match self {
            Self::Lifted {
                axis,
                ends: [from, to],
                outline,
                is_open,
            } => {
                let outline = corners(outline);
                let [low, high] = [from, to].map(|far| {
                    outline
                        .iter()
                        .map(|it| along(*axis, *it, *far))
                        .collect::<Vec<_>>()
                });
                [walls(&low, &high, *is_open), ends(&outline, &low, &high)].concat()
            }
            Self::Flat { axis, at, outline } => {
                let outline = corners(outline);
                let pieces = triangles(&outline).into_iter();
                pieces
                    .map(|piece| {
                        piece
                            .map(|index| along(*axis, outline[index], *at))
                            .to_vec()
                    })
                    .collect()
            }
            Self::Turned {
                axis,
                middle,
                from,
                to,
                steps,
                outline,
                is_open,
            } => {
                let outline = corners(outline);
                let places: Vec<Vec<_>> = (0..=*steps)
                    .map(|step| {
                        let angle = between(*to, *from, step, *steps);
                        outline
                            .iter()
                            .map(|[radius, far]| {
                                along(*axis, around(*middle, *radius, angle), *far)
                            })
                            .collect()
                    })
                    .collect();
                let mut found: Vec<_> = places
                    .windows(2)
                    .flat_map(|pair| walls(&pair[0], &pair[1], *is_open))
                    .collect();
                if !is_open && (to - from).abs() < 360.0 {
                    found.extend(ends(&outline, &places[0], &places[places.len() - 1]));
                }
                found
            }
            Self::Swept(places) => {
                let outline: Vec<_> = places[0]
                    .iter()
                    .map(|[_, aside, further]| [*aside, *further])
                    .collect();
                let places: Vec<Vec<_>> = places
                    .iter()
                    .map(|place| place.iter().map(|it| Point::from(*it)).collect())
                    .collect();
                let walls = places
                    .windows(2)
                    .flat_map(|pair| walls(&pair[0], &pair[1], false));
                walls
                    .chain(ends(&outline, &places[0], &places[places.len() - 1]))
                    .collect()
            }
            Self::Rings(rings) => rings
                .windows(2)
                .flat_map(|pair| belt(&pair[0], &pair[1]))
                .collect(),
            Self::Repeated {
                count,
                turn,
                rise,
                form,
            } => {
                let sides = form.sides();
                let copies = (0..*count).flat_map(|copy| {
                    let (sine, cosine) = (turn * f64::from(copy)).to_radians().sine_cosine();
                    let place = move |it: &Point| {
                        Point::new(
                            it.x * cosine - it.y * sine,
                            it.x * sine + it.y * cosine,
                            it.z + rise * f64::from(copy),
                        )
                    };
                    sides
                        .iter()
                        .map(move |side| side.iter().map(place).collect())
                });
                copies.collect()
            }
        }
    }
}

/// Returns the sides of a mesh in a map, if it is known and not one convex body.
pub(crate) fn of_mesh(mesh: &str, placement: &Placement) -> Option<Vec<Side>> {
    let sides = SHELLS.get(mesh)?.iter().flat_map(Form::sides);
    let place = |corner: &Point| {
        placement.position + placement.rotation.apply(corner.scaled(placement.scale))
    };
    let is_mirrored = placement.scale.axes().iter().product::<f64>() < 0.0;
    let placed = sides.map(|side| {
        let mut side: Side = side.iter().map(place).collect();
        if is_mirrored {
            side.reverse();
        }
        side
    });
    Some(placed.collect())
}

/// Returns the sides of a mesh of its own in a map, from its corners there or their numbers, and its triangles. These turn to the right seen
/// from outside, as those of all meshes in the game's files do. The library turns them around (0x140a03030, 0x142ec7990 and 0x1429e7fd0).
pub(crate) fn of_triangles<T: Copy>(
    corners: &[T],
    triangles: &[[usize; 3]],
    placement: &Placement,
) -> Vec<Vec<T>> {
    let is_mirrored = placement.scale.axes().iter().product::<f64>() < 0.0;
    let sides = triangles.iter().map(|triangle| {
        let mut side = triangle.map(|index| corners[index]).to_vec();
        if !is_mirrored {
            side.reverse();
        }
        side
    });
    sides.collect()
}

#[cfg(test)]
mod tests;
