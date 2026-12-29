//! The outside of round blocks with as many flat sides as their meshes in a game have. Those that go all around are turned on a lathe: an outline goes around an
//! axis in even steps (docs/porting-profiles.md).

use crate::GEOMETRY;
use crate::forms::{Ends, Form};
use crate::maths::Maths;
use crate::mesh::Placement;
use crate::solid::{Shape, Surface, quarter};
use crate::space::{Point, Rotation};
use std::f64::consts::{PI, TAU};

/// The flat sides of a mesh.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outside {
    /// Its corners.
    pub corners: Vec<Point>,
    /// The numbers of the corners of each side. Seen from outside, they turn to the left on paper, where x leads to the right and y up.
    pub sides: Vec<Vec<usize>>,
}

/// A place on an outline: how far it is from the axis, and its height.
type Spot = [f64; 2];

/// An edge of an outline. The body is to its left, where the axis is on the left and heights go up.
type Edge = [Spot; 2];

/// Returns the outside of a block in its own mesh, if it is round and somebody knows how many sides it has.
pub fn outside(forms: &[Form]) -> Option<Outside> {
    let rounds = forms.iter().map(|form| match form {
        Form::Round { sides, rings, form } => Some((*sides, *rings, &**form)),
        _ => None,
    });
    let rounds: Vec<_> = rounds.collect::<Option<_>>()?;
    let (sides, _, first) = *rounds.first()?;
    if let Some(corner) = corner(first, sides) {
        return Some(corner);
    }
    let outlines = rounds.iter().map(|(_, rings, form)| outline(form, *rings));
    let mut outlines: Vec<_> = outlines.collect::<Option<_>>()?;
    unite(&mut outlines);
    let [low, high] = ends(first)?.map(Point::from);
    Some(lathe(&joined(&outlines), (low + high) * 0.5, sides))
}

/// Returns the lowest and the highest corner of a part that goes all around.
fn ends(form: &Form) -> Option<Ends> {
    match form {
        Form::Cylinder(ends)
        | Form::Cone(ends)
        | Form::Ball(ends)
        | Form::Bowl { ends, .. }
        | Form::Tube { ends, .. } => Some(*ends),
        _ => None,
    }
}

/// Returns the outline of a part that goes all around, which has so many steps from pole to pole if it is a ball.
fn outline(form: &Form, rings: Option<usize>) -> Option<Vec<Spot>> {
    let [low, high] = ends(form)?;
    let (radius, bottom, top) = ((high[0] - low[0]) / 2.0, low[2], high[2]);
    match form {
        Form::Cylinder(_) => Some(vec![
            [0.0, bottom],
            [radius, bottom],
            [radius, top],
            [0.0, top],
        ]),
        Form::Cone(_) => Some(vec![[0.0, bottom], [radius, bottom], [0.0, top]]),
        Form::Bowl { left, .. } => Some(vec![
            [0.0, bottom],
            [radius, bottom],
            [radius, top],
            [0.0, bottom + (top - bottom) * left],
        ]),
        Form::Tube { hole, .. } => Some(vec![
            [radius * hole, bottom],
            [radius, bottom],
            [radius, top],
            [radius * hole, top],
        ]),
        _ => rings.map(|rings| {
            let inner = (1..rings).map(|ring| {
                let (out, up) = (PI * ring as f64 / rings as f64).sine_cosine();
                [
                    radius * out,
                    f64::midpoint(bottom, top) - (top - bottom) / 2.0 * up,
                ]
            });
            [[0.0, bottom]]
                .into_iter()
                .chain(inner)
                .chain([[0.0, top]])
                .collect()
        }),
    }
}

/// Makes places of outlines the same that only differ by rounding.
fn unite(outlines: &mut [Vec<Spot>]) {
    let mut known: Vec<Spot> = Vec::new();
    for spot in outlines.iter_mut().flatten() {
        let same = known.iter().find(|other| {
            (0..2).all(|axis| (other[axis] - spot[axis]).abs() <= GEOMETRY.rounds.same)
        });
        match same {
            Some(other) => *spot = *other,
            None => known.push(*spot),
        }
    }
}

/// Returns how far a place is along an edge, as a part of that, if it is in line with it.
fn along([from, to]: Edge, spot: Spot) -> Option<f64> {
    let way = [to[0] - from[0], to[1] - from[1]];
    let step = [spot[0] - from[0], spot[1] - from[1]];
    let square = way[0] * way[0] + way[1] * way[1];
    let aside = way[0] * step[1] - way[1] * step[0];
    let part = (way[0] * step[0] + way[1] * step[1]) / square;
    (aside.abs() <= GEOMETRY.rounds.same * square).then_some(part)
}

/// Returns what is left of an edge that another body touches with one of its own, which leads the other way.
fn bare(edge: Edge, other: Edge) -> Vec<Edge> {
    let near = GEOMETRY.rounds.same;
    let Some((end, start)) = along(edge, other[0]).zip(along(edge, other[1])) else {
        return vec![edge];
    };
    if start.max(0.0) + near >= end.min(1.0) {
        return vec![edge];
    }
    let before = (start > near).then_some([edge[0], other[1]]);
    let after = (end < 1.0 - near).then_some([other[0], edge[1]]);
    before.into_iter().chain(after).collect()
}

/// Returns the edges around some bodies together, without those on the axis. Those in line with each other become one.
fn joined(outlines: &[Vec<Spot>]) -> Vec<Edge> {
    let edges = outlines.iter().enumerate().flat_map(|(body, outline)| {
        let nexts = outline.iter().cycle().skip(1);
        outline
            .iter()
            .zip(nexts)
            .map(move |(from, to)| (body, [*from, *to]))
    });
    let edges: Vec<_> = edges
        .filter(|(_, [from, to])| from[0] > 0.0 || to[0] > 0.0)
        .collect();
    let left = edges.iter().flat_map(|(body, edge)| {
        let others = edges.iter().filter(|(other, _)| other != body);
        others.fold(vec![*edge], |left, (_, other)| {
            left.into_iter()
                .flat_map(|edge| bare(edge, *other))
                .collect()
        })
    });
    let mut left: Vec<Edge> = left.collect();
    while let Some([one, next]) = in_line(&left) {
        left[one][1] = left[next][1];
        left.remove(next);
    }
    left
}

/// Returns the numbers of two edges of which one goes on with the other in the same direction, if there are any.
fn in_line(edges: &[Edge]) -> Option<[usize; 2]> {
    let pairs = edges.iter().enumerate().flat_map(|(one, own)| {
        edges
            .iter()
            .enumerate()
            .map(move |(next, other)| ([one, next], own, other))
    });
    let mut pairs = pairs.filter(|(_, own, other)| {
        own[1] == other[0] && along(**own, other[1]).is_some_and(|part| part > 1.0)
    });
    pairs.next().map(|(pair, ..)| pair)
}

/// Turns an outline around an upright axis in so many steps.
fn lathe(outline: &[Edge], axis: Point, steps: usize) -> Outside {
    let mut spots: Vec<Spot> = Vec::new();
    outline.iter().flatten().for_each(|spot| {
        if !spots.contains(spot) {
            spots.push(*spot)
        }
    });
    let mut firsts = Vec::new();
    let mut all = Outside::default();
    for [far, height] in &spots {
        firsts.push(all.corners.len());
        let count = if *far > 0.0 { steps } else { 1 };
        all.corners.extend((0..count).map(|step| {
            let (sin, cos) = (TAU * step as f64 / steps as f64).sine_cosine();
            Point::new(axis.x + far * cos, axis.y + far * sin, *height)
        }));
    }
    let place = |spot: &Spot| {
        spots
            .iter()
            .position(|other| other == spot)
            .unwrap_or_default()
    };
    for [from, to] in outline {
        let corner = |spot: &Spot, step: usize| {
            firsts[place(spot)] + if spot[0] > 0.0 { step % steps } else { 0 }
        };
        all.sides.extend((0..steps).map(|step| {
            let mut side = vec![
                corner(from, step),
                corner(from, step + 1),
                corner(to, step + 1),
                corner(to, step),
            ];
            side.dedup();
            side
        }));
    }
    all
}

/// Returns the outside of a quarter of a pillar, or of what is left without one, with a part of this many sides of a full circle.
fn corner(form: &Form, sides: usize) -> Option<Outside> {
    let part = form.part();
    let outline = match part.shape() {
        Shape::Quarter => [[-0.5; 2]]
            .into_iter()
            .chain(quarter(sides / 4).map(|(x, y)| [x - 0.5, y - 0.5]))
            .collect::<Vec<_>>(),
        Shape::Cove => [[-0.5; 2]]
            .into_iter()
            .chain(quarter(sides / 4).rev().map(|(x, y)| [0.5 - x, 0.5 - y]))
            .collect(),
        _ => return None,
    };
    let still = Placement {
        position: Point::default(),
        rotation: Rotation::default(),
        scale: Point::new(1.0, 1.0, 1.0),
    };
    let solid = part.fill(&still, Surface::Wall);
    let count = outline.len();
    let corners = [-0.5, 0.5]
        .into_iter()
        .flat_map(|z| outline.iter().map(move |[x, y]| Point::new(*x, *y, z)));
    let ends = (1..count - 1).flat_map(|index| {
        [
            vec![0, index + 1, index],
            vec![count, count + index, count + index + 1],
        ]
    });
    let walls = (0..count).map(|index| {
        let next = (index + 1) % count;
        vec![index, next, count + next, count + index]
    });
    Some(Outside {
        corners: corners.map(|corner| solid.place(corner)).collect(),
        sides: ends.chain(walls).collect(),
    })
}

/// Returns the outside of a quarter of a cone with a part of this many sides of a full circle. Its axis is at the first one of its lowest and highest corners.
pub fn quarter_cone([foot, top]: [Point; 2], arc: impl Iterator<Item = Point>) -> Outside {
    let mut corners = vec![foot, top];
    corners.extend(arc);
    let last = corners.len() - 1;
    let sides = (2..last).flat_map(|index| [vec![0, index + 1, index], vec![index, index + 1, 1]]);
    let sides = sides.chain([vec![0, 2, 1], vec![last, 0, 1]]);
    Outside {
        sides: sides.collect(),
        corners,
    }
}

#[cfg(test)]
mod tests;
