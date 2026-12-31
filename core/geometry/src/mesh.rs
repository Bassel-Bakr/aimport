//! The shapes that a game's blocks have: simple parts, measured from the origin
//! of a block, which a map moves, turns and stretches.

use super::solid::{Shape, Solid, Surface};
use super::space::{Point, Rotation, bounds};
use crate::GEOMETRY;
use serde::Deserialize;

/// A direction of a mesh.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    /// Forward.
    X,
    /// To the right.
    Y,
    /// Up.
    Z,
    /// To the left.
    Left,
}

impl Axis {
    /// Returns the step of length 1 in this direction.
    fn step(self) -> Point {
        match self {
            Self::X => Point::new(1.0, 0.0, 0.0),
            Self::Y => Point::new(0.0, 1.0, 0.0),
            Self::Z => Point::new(0.0, 0.0, 1.0),
            Self::Left => Point::new(0.0, -1.0, 0.0),
        }
    }
}

/// A simple part of a mesh. Its lengths are in any unit, of which a placement
/// says how long it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// Its shape.
    shape: Shape,
    /// Corner with the lowest distances.
    low: Point,
    /// Corner with the highest distances.
    high: Point,
    /// Where the axes of the shape are in the mesh.
    axes: [Axis; 3],
}

/// Where a block is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// Where the origin of its mesh is.
    pub position: Point,
    /// How it is turned.
    pub rotation: Rotation,
    /// How long a unit of the mesh is in each direction, in centimetres.
    pub scale: Point,
}

impl Part {
    /// Builds a part whose shape is not turned.
    pub fn new(shape: Shape, low: [f64; 3], high: [f64; 3]) -> Self {
        Self {
            shape,
            low: low.into(),
            high: high.into(),
            axes: [Axis::X, Axis::Y, Axis::Z],
        }
    }

    /// Returns the corners with the lowest and the highest distances.
    pub fn ends(&self) -> [Point; 2] {
        [self.low, self.high]
    }

    /// Returns its shape.
    pub fn shape(&self) -> &Shape {
        &self.shape
    }

    /// Builds a round part that stands in the middle between two heights.
    pub fn round(shape: Shape, radius: f64, bottom: f64, top: f64) -> Self {
        Self::new(shape, [-radius, -radius, bottom], [radius, radius, top])
    }

    /// Builds the smallest convex body around some points.
    pub fn convex(corners: &[Point]) -> Self {
        let (low, high) = bounds(corners);
        let middle = (low + high) * 0.5;
        let share = |length: f64| if length > 0.0 { 1.0 / length } else { 0.0 };
        let shares = Point::from((high - low).axes().map(share));
        let corners = corners
            .iter()
            .map(|corner| (*corner - middle).scaled(shares));
        let shape = Shape::Convex(corners.collect());
        Self::new(shape, low.axes(), high.axes())
    }

    /// Builds a convex body with the same outline everywhere between two ends
    /// along one axis. The outline has the distances along the two others, in
    /// their order.
    pub fn extruded(axis: Axis, ends: [f64; 2], outline: &[[f64; 2]]) -> Self {
        let corners = ends.into_iter().flat_map(|end| {
            outline.iter().map(move |[one, other]| {
                Point::from(match axis {
                    Axis::X => [end, *one, *other],
                    Axis::Y | Axis::Left => [*one, end, *other],
                    Axis::Z => [*one, *other, end],
                })
            })
        });
        Self::convex(&corners.collect::<Vec<_>>())
    }

    /// Turns the shape in the same box, so that its own axes have these
    /// directions.
    pub fn turned(self, axes: [Axis; 3]) -> Self {
        let [ahead, right, up] = axes.map(Axis::step);
        assert_eq!(ahead.cross(right), up, "a turn does not mirror");
        Self { axes, ..self }
    }

    /// Returns how the shape is turned in the mesh.
    fn turn(&self) -> Rotation {
        Rotation::from_axes(self.axes.map(Axis::step))
    }

    /// Returns how long something is in each direction of the shape, if it is
    /// this long in each one of the mesh.
    fn along_shape(&self, lengths: Point) -> Point {
        Point::from(self.axes.map(|axis| axis.step().dot(lengths).abs()))
    }

    /// Tells whether its shape stays the same if the block is mirrored, or only stands on its head then.
    pub fn is_even(&self) -> bool {
        self.shape.is_even()
    }

    /// Returns how long it is along each axis of its shape.
    pub fn lengths(&self) -> Point {
        self.along_shape(self.high - self.low)
    }

    /// Places the part in a map. It is at least as thick as conversions need.
    pub fn place(&self, block: &Placement, surface: Surface) -> Solid {
        let solid = self.fill(block, surface);
        let lengths = solid
            .size
            .axes()
            .map(|length| length.max(GEOMETRY.mesh.thinnest));
        Solid {
            size: lengths.into(),
            ..solid
        }
    }

    /// Returns how the shape is turned in the mesh of a block with this scale, which can let it stand on its head.
    fn turn_in(&self, scale: Point) -> Rotation {
        let up = self.axes[2].step();
        let is_down = self.shape.stands() && up.scaled(up).dot(scale) < 0.0;
        if is_down {
            self.turn().after(Rotation {
                x: 1.0,
                y: 0.0,
                z: 0.0,
                w: 0.0,
            })
        } else {
            self.turn()
        }
    }

    /// Returns the shape and its axes in a block that a scale mirrors, if that is not the same shape then. Two mirrored directions are a turn. With one or
    /// three, a convex body gets other corners, and a shape with a quarter of a circle is the same again if its directions along that change places.
    fn mirrored(&self, scale: Point) -> Option<(Shape, [Point; 3])> {
        let signs = Point::from(
            scale
                .axes()
                .map(|length| if length < 0.0 { -1.0 } else { 1.0 }),
        );
        if self.is_even() || signs.axes() == [1.0; 3] {
            return None;
        }
        let [ahead, right, up] = self.axes.map(|axis| axis.step().scaled(signs));
        let is_turned = signs.axes().iter().product::<f64>() > 0.0;
        Some(match &self.shape {
            shape if is_turned => (shape.clone(), [ahead, right, up]),
            Shape::Convex(corners) => {
                let corners = corners.iter().map(|it| Point { x: -it.x, ..*it });
                (Shape::Convex(corners.collect()), [ahead * -1.0, right, up])
            }
            shape => (shape.clone(), [right, ahead, up]),
        })
    }

    /// Places the part in a map, as thin as it is.
    pub fn fill(&self, block: &Placement, surface: Surface) -> Solid {
        let middle = (self.low + self.high) * 0.5;
        let lengths = (self.high - self.low).scaled(block.scale);
        let (shape, turn, size) = match self.mirrored(block.scale) {
            Some((shape, axes)) => {
                let size = axes.map(|axis| axis.dot(lengths).abs());
                (shape, Rotation::from_axes(axes), size.into())
            }
            None => (
                self.shape.clone(),
                self.turn_in(block.scale),
                self.along_shape(lengths),
            ),
        };
        Solid {
            shape,
            position: block.position + block.rotation.apply(middle.scaled(block.scale)),
            rotation: block.rotation.after(turn),
            size,
            surface,
        }
    }

    /// Finds the block that fills a solid with this part, if their shapes are the
    /// same.
    pub fn find(&self, solid: &Solid) -> Option<Placement> {
        let turn = quarter_turns().find(|turn| is_same(&self.shape, &solid.shape, *turn))?;
        let rotation = solid.rotation.after(turn).after(self.turn().inverse());
        let own = turn.after(self.turn().inverse()).inverse();
        let lengths = Point::from(own.apply(solid.size).axes().map(f64::abs));
        let share = |axis: usize| lengths.axes()[axis] / (self.high - self.low).axes()[axis];
        let scale = Point::from([0, 1, 2].map(share));
        let middle = ((self.low + self.high) * 0.5).scaled(scale);
        Some(Placement {
            position: solid.position - rotation.apply(middle),
            rotation,
            scale,
        })
    }
}

/// Returns all turns by quarters of a circle, starting with none.
fn quarter_turns() -> impl Iterator<Item = Rotation> {
    let tilts = [
        (0.0, 0.0),
        (90.0, 0.0),
        (180.0, 0.0),
        (270.0, 0.0),
        (0.0, 90.0),
        (0.0, -90.0),
    ];
    let yaws = [0.0, 90.0, 180.0, 270.0].into_iter();
    tilts.into_iter().flat_map(move |(roll, pitch)| {
        let yaws = yaws.clone();
        yaws.map(move |yaw| Rotation::from_degrees(roll, pitch, yaw))
    })
}

/// Tells whether a shape becomes another one after a turn. Only convex bodies are
/// turned.
fn is_same(one: &Shape, other: &Shape, turn: Rotation) -> bool {
    let (Shape::Convex(one), Shape::Convex(other)) = (one, other) else {
        return one == other && turn == Rotation::default();
    };
    let is_in = |corner: Point, corners: &[Point]| {
        let mut corners = corners.iter();
        corners.any(|other| (*other - corner).length() < GEOMETRY.mesh.near)
    };
    let back = turn.inverse();
    one.iter().all(|corner| is_in(turn.apply(*corner), other))
        && other.iter().all(|corner| is_in(back.apply(*corner), one))
}

#[cfg(test)]
mod tests;
