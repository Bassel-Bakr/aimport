//! The models of characters that shots hit instead of the shapes of the body (`MeshHitDetection`, docs/porting-followup.md, C-110).

use super::models::{self, Figure};
use super::poses::graph::{Graph, Steps};
use constants::Numbers;
use contracts::scenario::profiles::Shape;
use geometry::space::{Point, Rotation};
use serde::Deserialize;
use simulation::arena::bodies::Head;
use simulation::arena::dance::Shared;
use simulation::arena::role::Corpse;
use simulation::arena::skins::{Bone, Joint, Mesh, Model, Pad};
use simulation::poses::whole;
use std::sync::Arc;
use support::settings::Settings;

/// What the program of the game says about its models.
static MODELS: Numbers<Models> = Numbers::new("kovaaks/models");

/// Reads what the program of the game says about its models.
pub(crate) fn load() {
    MODELS.load();
}

/// What holds for all models.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Models {
    /// The bone that is the head for rays, whatever the model says (0x141088cb0).
    head: String,
    /// The names of those that have bones, but nothing to hit on them.
    bare: Vec<String>,
    /// The names of those that are made of the shapes of the body and have no bones (`MetaStaticCharacterModel`).
    shapes: Vec<String>,
    /// The names of those with bones whose mesh has a physics asset, so that their bodies fall after a death (0x14106b440).
    loose: Vec<String>,
    /// The names of those with bones that forbid such a body (`bAllowGibbing`).
    tidy: Vec<String>,
    /// The name of the one for which the game leaves out what a character notices for its poses (0x141062590).
    none: String,
    /// The name of the one whose mesh a character has before it gets another one (`CharacterMesh0` of the Blueprint `FPSCharacter`).
    first: String,
    /// Which way that is turned in its character, in degrees.
    front: f64,
}

/// Returns where the bones of a model are without an animation: as its files have them (0x142b958a0).
fn rest(joints: &[Joint]) -> Vec<Bone> {
    let own = joints.iter().map(|joint| Bone {
        place: joint.place,
        turn: joint.turn,
        scale: joint.scale,
    });
    let mut bones = Vec::with_capacity(joints.len());
    whole(joints, &own.collect::<Vec<_>>(), &mut bones);
    bones
}

impl Figure {
    /// Returns what moves it, if something does, or why nobody knows that.
    fn dance(&self) -> Option<Result<Shared, String>> {
        let motions = self.motions.as_ref()?;
        let graph = motions
            .as_ref()
            .map_err(String::clone)
            .and_then(|motions| Graph::new(self, motions));
        Some(graph.map(|graph| Shared(Arc::new(Steps(Arc::new(graph))))))
    }

    /// Returns its capsules, of which some may be its head. That is another bone for projectiles, if one is.
    fn pads(&self, head: Option<&String>) -> Vec<Pad> {
        let heads = [Some(&MODELS.head), head];
        let pads = self.capsules.iter().map(|capsule| {
            let [roll, pitch, yaw] = capsule.turn;
            let name = &self.bones[capsule.bone].name;
            Pad {
                bone: capsule.bone,
                middle: capsule.middle,
                turn: Rotation::from_degrees(roll, pitch, yaw),
                radius: capsule.radius,
                length: capsule.length,
                is_head: heads.map(|head| head.is_some_and(|head| head.eq_ignore_ascii_case(name))),
            }
        });
        pads.collect()
    }

    /// Returns how wide and how high it is for a character with a radius and a height with its head, compared to what the files have.
    fn scale(&self, [radius, height]: [f64; 2]) -> [f64; 2] {
        let (wide, high) = (radius / (self.width / 2.0), height / self.height);
        if self.is_even {
            [wide.min(high); 2]
        } else {
            [wide, high]
        }
    }

    /// Returns how far it is above the middle of such a character.
    fn lift(&self, size: [f64; 2]) -> f64 {
        let [_, height] = size;
        let [_, high] = self.scale(size);
        if self.stands {
            -height / 2.0
        } else {
            self.lift * high
        }
    }

    /// Returns it with the size of a character that has a radius and a height with its head (`DefaultSkeletalCharacterModelBP` and
    /// `AnimeSkeletalCharacterModelBP`).
    fn sized(&self, name: &'static str, [radius, height]: [f64; 2]) -> Result<Model, String> {
        let [wide, high] = self.scale([radius, height]);
        let [roll, pitch, yaw] = self.turn;
        let dance = self.dance().transpose()?;
        Ok(Model {
            still: if dance.is_some() {
                Vec::new()
            } else {
                rest(&self.bones)
            },
            mesh: Some(Mesh { name, dance }),
            joints: self.bones.clone(),
            pads: self.pads(self.head.as_ref()),
            is_unknown: false,
            is_foreign: false,
            scale: Point::new(wide, wide, high),
            bounds: self.bounds,
            lift: self.lift([radius, height]),
            turn: Rotation::from_degrees(roll, pitch, yaw),
        })
    }
}

/// Finds a name among others.
fn among(names: &'static [String], name: &str) -> Option<&'static str> {
    let own = names.iter().find(|own| own.eq_ignore_ascii_case(name));
    own.map(String::as_str)
}

/// Returns the name of the model of a profile. The game makes a name out of the text, and that of an empty one is `None` (0x1415d0e00).
fn named<'a>(body: &'a Settings) -> &'a str {
    let name = body.text("CharacterModel");
    if name.is_empty() { &MODELS.none } else { name }
}

/// Returns what a character with a profile leaves behind as it dies, or nothing if the game does not know its model, which then changes nothing
/// (`Set_AllowGibbing`, 0x14104b5b0 and 0x14106b440).
pub(super) fn corpse(body: &Settings) -> Option<Corpse> {
    let name = named(body);
    let kinds = [
        (&MODELS.shapes, Corpse::Nothing),
        (&MODELS.tidy, Corpse::Nothing),
        (&MODELS.bare, Corpse::Stiff),
        (&MODELS.loose, Corpse::Loose),
    ];
    let kind = kinds
        .into_iter()
        .find(|(names, _)| among(names, name).is_some());
    kind.map(|(_, corpse)| corpse)
}

/// Returns a model with nothing to hit, if one with this name is so.
fn bare(name: &str) -> Option<Model> {
    let mesh = among(&MODELS.bare, name).map(|name| Mesh { name, dance: None });
    mesh.map(|mesh| Model {
        mesh: Some(mesh),
        ..Model::default()
    })
}

/// Tells whether a name is in none of the lists of models, so that the game finds no model with it (0x14104b5b0).
fn is_foreign(name: &str) -> bool {
    let lists = [&MODELS.shapes, &MODELS.bare, &MODELS.loose, &MODELS.tidy];
    lists.into_iter().all(|names| among(names, name).is_none())
}

/// Returns what a character with a model that is made of shapes has on its bones, if one with this name is so. That is only hidden, and shots can hit
/// it. If the character had no mesh of another model before, it still has its first one, which is in its middle, as big as in the files and in their pose
/// (`HideSkeletalMesh` of `DefaultStaticCharacterModelBP`, 0x141071190).
fn first(name: &str) -> Option<Model> {
    among(&MODELS.shapes, name).map(|_| bones())
}

/// Returns the first mesh of a character, as its Blueprint has it.
fn bones() -> Model {
    let figure = models::find(&MODELS.first).ok();
    let model = figure.map(|(_, figure)| Model {
        still: rest(&figure.bones),
        mesh: None,
        joints: figure.bones.clone(),
        pads: figure.pads(None),
        is_unknown: false,
        is_foreign: false,
        scale: Point::new(1.0, 1.0, 1.0),
        bounds: figure.bounds,
        lift: 0.0,
        turn: Rotation::from_degrees(0.0, 0.0, MODELS.front),
    });
    model.unwrap_or_else(|| Model {
        is_unknown: true,
        ..Model::default()
    })
}

/// Returns the height that the model of a character with a shape and a height gets, with its head. A ball counts as high as its radius
/// (0x141071190 and 0x14106f0f0).
fn tall(shape: Shape, [radius, height]: [f64; 2], head: Option<Head>) -> f64 {
    let trunk = if shape == Shape::Sphere {
        radius
    } else {
        height
    };
    trunk + head.map_or(0.0, |head| (2.0 * head.radius + head.gap).max(0.0))
}

/// Returns the first mesh of a character, which shots hit on top of its shapes as long as it never got a profile. None of its bones is the head then
/// (+0x800 in 0x141088cb0, 0x141075410 and 0x14106e330).
pub(super) fn raw() -> Option<Model> {
    let mut model = first(&MODELS.none)?;
    model
        .pads
        .iter_mut()
        .for_each(|pad| pad.is_head = [false; 2]);
    Some(model)
}

/// Returns why nobody knows that mesh, if there is a reason.
pub(super) fn raw_trouble() -> Option<String> {
    models::find(&MODELS.first).err().flatten()
}

/// Returns how far the model that somebody sees is above the middle of the body of a character, if it shows one (0x141062590). One that nobody
/// knows counts as if it were in the middle. One that is made of the shapes of the body does too, unless its character had another one before.
pub(super) fn lift(
    body: &Settings,
    (shape, size): (Shape, [f64; 2]),
    head: Option<Head>,
) -> Option<f64> {
    let name = body.text("CharacterModel");
    if name.eq_ignore_ascii_case(&MODELS.none) {
        return None;
    }
    let figure = models::find(name).ok();
    Some(figure.map_or(0.0, |(_, figure)| {
        figure.lift([size[0], tall(shape, size, head)])
    }))
}

/// Tells whether shots hit the model of a character with this profile.
pub(super) fn is_hit(body: &Settings) -> bool {
    body.flag("MeshHitDetection")
}

/// Returns the model of a character with a profile, a shape, a radius and a height. With a name that the game does not know, that is its first mesh
/// for one that never had another one.
pub(super) fn model(
    body: &Settings,
    (shape, size): (Shape, [f64; 2]),
    head: Option<Head>,
) -> Model {
    let height = tall(shape, size, head);
    let name = named(body);
    let known = || {
        let (name, figure) = models::find(name).ok()?;
        figure.sized(name, [size[0], height]).ok()
    };
    first(name)
        .or_else(known)
        .or_else(|| bare(name))
        .unwrap_or_else(|| {
            let is_foreign = is_foreign(name);
            let model = if is_foreign {
                bones()
            } else {
                Model {
                    is_unknown: true,
                    ..Model::default()
                }
            };
            Model {
                is_foreign,
                ..model
            }
        })
}

/// Returns why nobody knows the model that shots should hit or how it moves, if the profile of a character wants that and there is a reason.
pub(super) fn trouble(body: &Settings) -> Option<String> {
    let name = named(body);
    if !is_hit(body) || among(&MODELS.bare, name).is_some() {
        return None;
    }
    if among(&MODELS.shapes, name).is_some() {
        return raw_trouble();
    }
    match models::find(name) {
        Ok((_, figure)) => figure
            .dance()?
            .err()
            .map(|reason| format!("{name}: {reason}")),
        Err(_) if is_foreign(name) => raw_trouble(),
        Err(reason) => reason,
    }
}

#[cfg(test)]
mod tests;
