//! Tells where the body and the eyes of a character are when it appears.
//!
//! The game puts the middle of a capsule above the spawn point, by the height of the body and
//! wherever the ground is. A ball that is written lower than it is wide counts as high as it is
//! wide. The body and its head fill that capsule together, so a head makes the
//! body lower. The camera is in the middle of the capsule, or of the head if there is one.

use contracts::scenario::profiles::{Hitbox, Shape};
use support::settings::Settings;

/// The sizes that decide it.
pub(crate) struct Rise {
    /// Height of the body as a file has it, but of a ball at least its width.
    height: f64,
    /// How far the top of the body is above its middle.
    top: f64,
    /// The head, if it is separate from the body.
    head: Option<Head>,
}

/// A head as a file has it.
struct Head {
    /// Its radius.
    radius: f64,
    /// Distance from the top of the body to the bottom of the head.
    gap: f64,
}

/// Returns the shape that a scenario names, in any case (0x14119da00). Anything else is a cylinder.
pub(crate) fn shape_of(text: &str) -> Shape {
    match text {
        text if text.eq_ignore_ascii_case("Spheroid") => Shape::Sphere,
        text if text.eq_ignore_ascii_case("Cuboid") => Shape::Box,
        _ => Shape::Cylinder,
    }
}

impl Rise {
    /// Reads the sizes from a character profile.
    pub(crate) fn read(profile: &Settings) -> Self {
        let number = |key| profile.number(key).unwrap_or_default();
        let height = number("MainBBHeight");
        let radius = number("MainBBRadius");
        let (height, top) = if shape_of(profile.text("MainBBType")) == Shape::Sphere {
            (height.max(2.0 * radius), radius)
        } else {
            (height, height / 2.0)
        };
        Self {
            height,
            top,
            head: profile.flag("MainBBHasHead").then(|| Head {
                radius: number("MainBBHeadRadius"),
                gap: profile.signed("MainBBHeadOffset"),
            }),
        }
    }

    /// Takes the sizes of a hitbox that is written.
    pub(crate) fn of(hitbox: &Hitbox) -> Self {
        Self {
            height: hitbox.height,
            top: hitbox.height / 2.0,
            head: hitbox.head.map(|head| Head {
                radius: head.radius,
                gap: head.offset - head.radius,
            }),
        }
    }

    /// Returns how far the middle of the body is above the spawn point.
    pub(crate) fn body(&self) -> f64 {
        let head = self.head.as_ref();
        self.height - head.map_or(0.0, |head| head.radius + head.gap / 2.0)
    }

    /// Returns how far the place of the camera without an offset is above the middle of the
    /// body.
    pub(crate) fn camera(&self) -> f64 {
        let head = self.head.as_ref();
        head.map_or(0.0, |head| self.top + head.gap + head.radius)
    }
}
