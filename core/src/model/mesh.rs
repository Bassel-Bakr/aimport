//! The shapes that a game's blocks have: simple parts, measured from the origin
//! of a block, which a map moves, turns and stretches.

use super::solid::{Shape, Solid, Surface};
use super::space::{Point, Rotation, bounds};

/// Smallest length of a solid in centimetres. Some blocks are flat.
const THINNEST: f64 = 1.0;

/// Largest difference between two corners that count as the same, as a share of
/// the length of a shape.
const NEAR: f64 = 1e-3;

/// A direction of a mesh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    /// directions. The third one must be the cross product of the first two.
    pub fn turned(self, axes: [Axis; 3]) -> Self {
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

    /// Places the part in a map.
    pub fn place(&self, block: &Placement, surface: Surface) -> Solid {
        let middle = (self.low + self.high) * 0.5;
        let lengths = self.along_shape((self.high - self.low).scaled(block.scale));
        Solid {
            shape: self.shape.clone(),
            position: block.position + block.rotation.apply(middle.scaled(block.scale)),
            rotation: block.rotation.after(self.turn()),
            size: Point::from(lengths.axes().map(|length| length.max(THINNEST))),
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
        corners.any(|other| (*other - corner).length() < NEAR)
    };
    let back = turn.inverse();
    one.iter().all(|corner| is_in(turn.apply(*corner), other))
        && other.iter().all(|corner| is_in(back.apply(*corner), one))
}

/// Tests for the parts of meshes.
#[cfg(test)]
mod tests {
    use super::*;

    /// A block that is turned, moved and stretched.
    fn block() -> Placement {
        Placement {
            position: Point::new(10.0, 20.0, 30.0),
            rotation: Rotation::from_degrees(20.0, 40.0, 70.0),
            scale: Point::new(2.0, 3.0, 4.0),
        }
    }

    /// The block for a solid has the same corners, also if the shape of the mesh
    /// is the same after a turn.
    #[test]
    fn blocks_are_found() {
        let ramp = Part::extruded(Axis::X, [0.0, 1.0], &[[0.0, 0.0], [0.0, 1.0], [1.0, 0.0]]);
        let other = Part::extruded(Axis::Z, [0.0, 2.0], &[[5.0, 5.0], [5.0, 1.0], [9.0, 5.0]]);
        let quarter = Part::new(Shape::Quarter, [0.0; 3], [1.0, 2.0, 3.0]);
        let turned = quarter.clone().turned([Axis::Y, Axis::Z, Axis::X]);
        let left = quarter.clone().turned([Axis::Left, Axis::X, Axis::Z]);
        for (part, source) in [
            (&ramp, &ramp),
            (&ramp, &other),
            (&other, &ramp),
            (&quarter, &turned),
            (&turned, &left),
            (&left, &quarter),
        ] {
            let solid = source.place(&block(), Surface::Wall);
            let found = part.find(&solid).expect("the shapes are the same");
            let rebuilt = part.place(&found, Surface::Wall);
            let [expected, rebuilt] = [solid, rebuilt].map(|solid| solid.bodies().concat());
            for corner in &expected {
                let mut corners = rebuilt.iter();
                assert!(corners.any(|other| (*other - *corner).length() < 1e-6));
            }
            assert!(found.scale.axes().iter().all(|length| *length > 0.0));
        }
    }

    /// Other shapes do not fill a solid.
    #[test]
    fn other_shapes_are_not_found() {
        let ramp = Part::extruded(Axis::X, [0.0, 1.0], &[[0.0, 0.0], [0.0, 1.0], [1.0, 0.0]]);
        let cube = Part::new(Shape::Box, [0.0; 3], [1.0; 3]);
        assert_eq!(ramp.find(&cube.place(&block(), Surface::Wall)), None);
        assert_eq!(cube.find(&ramp.place(&block(), Surface::Wall)), None);
    }

    /// A shape with other directions has its lengths along them.
    #[test]
    fn shapes_are_turned() {
        let part = Part::new(Shape::Cove, [0.0, -2.0, 0.0], [1.0, 0.0, 3.0]);
        let part = part.turned([Axis::Left, Axis::X, Axis::Z]);
        let place = Placement {
            position: Point::default(),
            rotation: Rotation::default(),
            scale: Point::new(100.0, 100.0, 100.0),
        };
        let solid = part.place(&place, Surface::Wall);
        assert!((solid.size - Point::new(200.0, 100.0, 300.0)).length() < 1e-9);
        let corner = solid.place(Point::new(-0.5, -0.5, -0.5));
        assert!(corner.length() < 1e-9, "{corner:?}");
    }
}
