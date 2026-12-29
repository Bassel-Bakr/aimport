//! Full bodies with flat sides that belong to somebody else and move with that one, such as the trunk of a character.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::{Body, Capsule, Hull};
use crate::PHYSICS;
use crate::ground::Hit;
use geometry::mesh::Placement;
use geometry::solid::Solid;
use geometry::space::{Point, Rotation};
use std::cell::{Cell, Ref, RefCell};

/// Such a body.
#[derive(Debug, Clone)]
pub struct Trunk {
    /// The number of its form.
    form: usize,
    /// How it is before anything stretches, turns and moves it.
    shape: Body,
    /// The farthest of the corners of that from its origin.
    far: f64,
    /// Where it is now, if somebody has put it somewhere.
    place: Option<Placement>,
    /// How it was when somebody last came near it.
    body: RefCell<Body>,
    /// Whether it still is like that.
    is_there: Cell<bool>,
}

/// What gives such a body its form.
#[derive(Debug, Clone, Copy)]
pub enum Form<'a> {
    /// Another one.
    Trunk(&'a Trunk),
    /// A convex body that a game has prepared, which stays where it is in memory.
    Hull(&'a Hull),
}

impl Form<'_> {
    /// Returns its number, which is that of its place in memory for a prepared one.
    fn number(&self) -> usize {
        match self {
            Self::Trunk(trunk) => trunk.form,
            Self::Hull(hull) => std::ptr::from_ref(*hull).addr(),
        }
    }

    /// Returns a body of this form.
    pub fn trunk(&self) -> Trunk {
        match self {
            Self::Trunk(trunk) => (*trunk).clone(),
            Self::Hull(hull) => {
                let place = Placement {
                    position: Point::default(),
                    rotation: Rotation::default(),
                    scale: Point::new(1.0, 1.0, 1.0),
                };
                let shape = hull.body(&place);
                Trunk::of(self.number(), shape)
            }
        }
    }
}

impl Trunk {
    /// Returns one with the number of its form, the shape of a solid and how long the unit of that is in its mesh, or nothing if that has no body.
    pub fn new(form: usize, solid: &Solid, unit: f64) -> Option<Self> {
        let mut shape = Body::all(solid).into_iter().next()?;
        shape
            .shares
            .extend(std::iter::repeat_n(unit, shape.sides.len()));
        Some(Self::of(form, shape))
    }

    /// Returns one with the number of its form that is where its shape is.
    fn of(form: usize, shape: Body) -> Self {
        let far = shape
            .corners
            .iter()
            .map(|corner| corner.length())
            .fold(0.0, f64::max);
        Self {
            form,
            far,
            place: None,
            body: RefCell::new(shape.clone()),
            is_there: Cell::new(true),
            shape,
        }
    }

    /// Takes over a form, and goes to a place, unless it is that already.
    pub fn put(&mut self, form: &Form<'_>, place: &Placement) {
        if self.form != form.number() {
            *self = form.trunk();
        }
        if self.place == Some(*place) {
            return;
        }
        self.place = Some(*place);
        self.is_there.set(false);
    }

    /// Returns it as it is now. Only the first one who asks after it went somewhere has to wait for that.
    pub(super) fn body(&self) -> Ref<'_, Body> {
        if let Some(place) = self.place.filter(|_| !self.is_there.replace(true)) {
            let mut body = self.body.borrow_mut();
            body.follow(&self.shape, &place, thinnest());
            for (own, (normal, distance)) in
                body.unstretched.iter_mut().zip(&self.shape.unstretched)
            {
                let normal = place.rotation.apply(*normal);
                *own = (normal, distance + normal.dot(place.position));
            }
        }
        self.body.borrow()
    }

    /// Returns it as it is now, unless it is too far from something on a way that reaches this far to each side of a point. That is not close, so that no rounding decides it.
    pub(super) fn near(&self, from: Point, way: Point, reach: f64) -> Option<Ref<'_, Body>> {
        let is_far = self.place.is_some_and(|place| {
            let longest = self
                .shape
                .scale_at(&place, thinnest())
                .into_iter()
                .map(f64::abs)
                .fold(0.0, f64::max);
            let all = self.far * longest + way.length() / 2.0 + reach;
            (from + way * 0.5 - place.position).length()
                > all * PHYSICS.obstacles_trunks.wider + PHYSICS.obstacles_trunks.spare
        });
        (!is_far).then(|| self.body())
    }

    /// Returns what a capsule meets of it on a way, if it has this number among all others. Nobody can step on a character.
    pub(super) fn stop(&self, other: usize, capsule: &Capsule, way: Point) -> Option<Hit> {
        let hit = self
            .near(capsule.middle, way, capsule.half + capsule.radius)?
            .hit(capsule, way)?;
        Some(Hit {
            other: Some(other),
            can_step: false,
            ..hit
        })
    }
}

/// Returns how long such a body is along each axis at least.
fn thinnest() -> f64 {
    2.0 * PHYSICS.obstacles_solids.least
}
