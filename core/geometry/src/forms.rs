//! How files describe the shapes of blocks (docs/constants.md).

use std::collections::BTreeMap;

use crate::mesh::{Axis, Part};
use crate::solid::Shape;
use crate::space::Point;
use serde::Deserialize;

/// The parts of some blocks, by the names of these.
pub type Forms = BTreeMap<String, Vec<Form>>;

/// The lowest and the highest corner of a part.
pub(crate) type Ends = [[f64; 3]; 2];

/// A simple part of a block. Its lengths are in any unit, of which a placement says how long it is.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Form {
    /// The whole box.
    Box(Ends),
    /// A ball.
    Ball(Ends),
    /// A pillar that stands upright.
    Cylinder(Ends),
    /// A pillar with a number of flat sides of its own.
    Pillar {
        /// How many it has.
        sides: usize,
        /// Its corners.
        ends: Ends,
    },
    /// A cone that stands on its base.
    Cone(Ends),
    /// A pillar whose upper side slopes down to its middle.
    Bowl {
        /// Share of its height that is left in its middle.
        left: f64,
        /// Its corners.
        ends: Ends,
    },
    /// A round wall that stands upright.
    Tube {
        /// Share of its width that is empty.
        hole: f64,
        /// Its corners.
        ends: Ends,
    },
    /// A quarter of a pillar.
    Quarter(Ends),
    /// What is left of the box without such a quarter.
    Cove(Ends),
    /// The smallest convex body around some points.
    Convex(Vec<[f64; 3]>),
    /// A convex body with the same outline everywhere.
    Extruded {
        /// The axis along which it goes.
        axis: Axis,
        /// Where it begins and ends there.
        ends: [f64; 2],
        /// The distances of its corners along the two other axes.
        outline: Vec<[f64; 2]>,
    },
    /// A round part, of which somebody knows how many flat sides the game gives it.
    Round {
        /// How many a full circle has.
        sides: usize,
        /// How many rings a ball has from pole to pole.
        #[serde(default)]
        rings: Option<usize>,
        /// The part.
        form: Box<Self>,
    },
    /// A part whose shape is turned in the same box.
    Turned {
        /// Where its own axes are.
        axes: [Axis; 3],
        /// The part.
        form: Box<Form>,
    },
}

impl Form {
    /// Builds the part.
    pub fn part(&self) -> Part {
        let filled = |shape, [low, high]: Ends| Part::new(shape, low, high);
        match self {
            Self::Box(ends) => filled(Shape::Box, *ends),
            Self::Ball(ends) => filled(Shape::Ball, *ends),
            Self::Cylinder(ends) => filled(Shape::Cylinder, *ends),
            Self::Pillar { sides, ends } => filled(Shape::Pillar(*sides), *ends),
            Self::Cone(ends) => filled(Shape::Cone, *ends),
            Self::Bowl { left, ends } => filled(Shape::Bowl(*left), *ends),
            Self::Tube { hole, ends } => filled(Shape::Tube(*hole), *ends),
            Self::Quarter(ends) => filled(Shape::Quarter, *ends),
            Self::Cove(ends) => filled(Shape::Cove, *ends),
            Self::Convex(corners) => {
                let corners = corners.iter().map(|corner| Point::from(*corner));
                Part::convex(&corners.collect::<Vec<_>>())
            }
            Self::Extruded {
                axis,
                ends,
                outline,
            } => Part::extruded(*axis, *ends, outline),
            Self::Round { form, .. } => form.part(),
            Self::Turned { axes, form } => form.part().turned(*axes),
        }
    }
}

/// Builds all parts of a block.
pub fn parts(forms: &[Form]) -> Vec<Part> {
    forms.iter().map(Form::part).collect()
}
