//! What the explosion of a ball of the player finds (`AB_Projectile` 3852 to 5841, the way of length 0 at 0x142b4f190, and what the library
//! for physics makes of it at 0x180112500, 0x18010f090 and 0x180033880).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::shapes::Form;
use crate::SIMULATION;
use crate::stage::Stage;
use crate::zones::actor::Actor;
use contracts::scenario::profiles::Shape;
use geometry::maths::Maths;
use geometry::space::Point;
use physics::obstacles::{Capsule, Obstacles};
use physics::walls::Rule;

/// An explosion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blast {
    /// Its middle.
    pub middle: Point,
    /// Its radius.
    pub radius: f64,
}

/// What an explosion finds of a bot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Found {
    /// The place on the bot that counts for its push.
    pub place: Point,
    /// Whether it is the head.
    pub is_head: bool,
}

/// A part of a bot that is seen, around its own middle. It has only an outside.
#[derive(Debug, Clone, Copy)]
enum Part {
    /// A ball with a radius.
    Ball(f64),
    /// The upper half of a ball with a radius, or the lower one if the sign after it is negative.
    Dome(f64, f64),
    /// The round side of an upright tube with a radius and half of a height.
    Tube(f64, f64),
    /// A box with half of its sizes.
    Crate([f64; 3]),
}

/// Returns a way without what it has along a direction.
fn held(way: Point, direction: Point) -> Point {
    way - direction * way.dot(direction).max(0.0)
}

/// Returns a way without its height.
fn level(way: Point) -> Point {
    Point::new(way.x, way.y, 0.0)
}

/// Returns the sides of a box: the axis and the sign of each.
fn sides() -> impl Iterator<Item = (usize, f64)> {
    (0..3).flat_map(|axis| [(axis, -1.0), (axis, 1.0)])
}

impl Part {
    /// Returns the way from its middle to a place, as far as its outside looks that way.
    fn lean(self, place: Point) -> Point {
        match self {
            Self::Dome(_, sign) => held(place, Point::new(0.0, 0.0, -sign)),
            Self::Tube(..) => level(place),
            Self::Ball(_) | Self::Crate(_) => place,
        }
    }

    /// Returns how far a place is from those of its sides that do not look along a direction, which is level.
    fn gap(self, place: Point, direction: Point) -> f64 {
        let round = |from: Point, radius: f64| {
            let near = held(self.lean(place), direction).length();
            let square = from.dot(from) + radius * radius - 2.0 * radius * near;
            square.max(0.0).sqrt()
        };
        match self {
            Self::Ball(radius) | Self::Dome(radius, _) => round(place, radius),
            Self::Tube(radius, half) => {
                let above = (place.z.abs() - half).max(0.0);
                round(level(place), radius).hypotenuse(above)
            }
            Self::Crate(half) => {
                let sides = sides().filter(|(axis, sign)| direction.axes()[*axis] * sign <= 0.0);
                let gaps = sides.map(|(axis, sign)| {
                    let mut near = within(place, half).axes();
                    near[axis] = sign * half[axis];
                    (Point::from(near) - place).length()
                });
                gaps.fold(f64::INFINITY, f64::min)
            }
        }
    }

    /// Returns its place closest to another one, or that one itself if none of its sides looks there (0x180033880, 0x142b34cd0).
    fn nearest(self, place: Point) -> Point {
        let lean = self.lean(place);
        match self {
            Self::Ball(radius) | Self::Dome(radius, _) if lean.length() >= radius => {
                lean.unit() * radius
            }
            Self::Tube(radius, half) if lean.length() >= radius => {
                lean.unit() * radius + Point::new(0.0, 0.0, place.z.clamp(-half, half))
            }
            Self::Crate(half) => within(place, half),
            _ => place,
        }
    }
}

/// Returns the place in a box closest to another one.
fn within(place: Point, half: [f64; 3]) -> Point {
    let mut near = place.axes();
    for (part, half) in near.iter_mut().zip(half) {
        *part = part.clamp(-half, half);
    }
    Point::from(near)
}

/// Returns the parts of a bot, how far each is above its middle, and whether it is the head.
fn parts(form: &Form) -> [Option<(Part, f64, bool)>; 4] {
    let hitbox = &form.hitbox;
    let (radius, half) = (hitbox.radius, hitbox.height / 2.0);
    match hitbox.shape {
        Shape::Sphere => [Some((Part::Ball(radius), 0.0, false)), None, None, None],
        Shape::Box => [
            Some((Part::Crate(form.sides()), 0.0, false)),
            None,
            None,
            None,
        ],
        _ => {
            let long = (half - radius).max(0.0);
            [
                Some((Part::Tube(radius, long), 0.0, false)),
                Some((Part::Dome(radius, 1.0), long, false)),
                Some((Part::Dome(radius, -1.0), -long, false)),
                hitbox
                    .head
                    .map(|head| (Part::Ball(head.radius), half + head.offset, true)),
            ]
        }
    }
}

impl Blast {
    /// Returns the direction in which the game looks for what is in it. Sides that look along it do not count (0x142b4f190, 0x180112500).
    fn direction() -> Point {
        Point::new(1.0, 0.0, 0.0)
    }

    /// Returns what it finds of the parts of a bot that are seen. If it reaches the head and the body, the body counts here. A model has
    /// simple shapes, of which all sides count, and it is one part, so nobody knows about its head. The game looks for it in a direction.
    fn seen<R: Rule>(&self, actor: &Actor<R>, is_model: bool, way: Point) -> Option<Found> {
        let (middle, form) = Form::of(actor);
        let turn = actor.turned();
        let back = turn.inverse();
        let direction = if is_model {
            Point::default()
        } else {
            back.apply(way)
        };
        let mut parts = parts(&form)
            .into_iter()
            .flatten()
            .map(|(part, above, is_head)| {
                let middle = middle + turn.apply(Point::new(0.0, 0.0, above));
                (part, middle, back.apply(self.middle - middle), is_head)
            });
        let (part, middle, place, is_head) =
            parts.find(|(part, _, place, _)| part.gap(*place, direction) <= self.radius)?;
        Some(Found {
            place: middle + turn.apply(part.nearest(place)),
            is_head: is_head && !is_model,
        })
    }

    /// Returns what it finds of the body with which a bot moves, always at the surface (0x180038d10, 0x180038f60).
    pub(super) fn body(&self, body: &Capsule) -> Option<Found> {
        let long = (body.half - body.radius).max(0.0);
        let height = (self.middle - body.middle)
            .dot(body.axis)
            .clamp(-long, long);
        let inside = body.middle + body.axis * height;
        let way = self.middle - inside;
        let out = if way.length() <= SIMULATION.session_blast.same {
            body.axis
        } else {
            way.unit()
        };
        (way.length() < self.radius + body.radius).then(|| Found {
            place: inside + out * body.radius,
            is_head: false,
        })
    }

    /// Tells whether it reaches anything that stops shots: a wall or a bot. Without that, it hurts nobody (`AB_Projectile` 4280).
    pub fn goes_off<R: Rule>(&self, stage: &Stage<R>, screens: &Obstacles) -> bool {
        let mut bots = stage.slots.iter().filter_map(|slot| slot.bot.as_ref());
        let is_model = |kind| stage.custom(kind).is_some_and(|custom| custom.is_model);
        screens.faces_back(self.middle, self.radius, Self::direction())
            || bots.any(|bot| {
                self.seen(&bot.actor, is_model(bot.kind), Self::direction())
                    .is_some()
            })
    }

    /// Returns what something round of its size touches of the bot at a place of the list as its way in a direction begins there. The game asks the same of a ball that flies as of an
    /// explosion (0x142b4efed and 0x142b4f4d1).
    pub fn meets<R: Rule>(&self, stage: &Stage<R>, slot: usize, way: Point) -> Option<Found> {
        let bot = stage.slots.get(slot)?.bot.as_ref()?;
        let custom = stage.custom(bot.kind);
        self.seen(
            &bot.actor,
            custom.is_some_and(|custom| custom.is_model),
            way,
        )
    }

    /// Returns what it finds of the bot at a place of the list. What is seen of a bot comes before the body with which it moves
    /// (0x142b2b390), and only the first find of a bot counts.
    pub fn finds<R: Rule>(&self, stage: &Stage<R>, slot: usize) -> Option<Found> {
        let bot = stage.slots.get(slot)?.bot.as_ref()?;
        let custom = stage.custom(bot.kind)?;
        self.seen(&bot.actor, custom.is_model, Self::direction())
            .or_else(|| self.body(&bot.actor.trunk(custom.body)))
    }
}
