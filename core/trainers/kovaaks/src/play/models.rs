//! What the files of the game say about the models of its characters (docs/porting-followup.md, C-110). They are content of the game, so they are
//! not in AimPort. A program that can read the installed game offers them with [`offer`]. Without that, nobody knows them.

use crate::common::installed::is_closed;
use geometry::space::Point;
use simulation::arena::skins::{Bone, Frame, Joint};
use simulation::poses::sequences::Sequence;
use simulation::poses::spaces::{Axis, Corner};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, OnceLock};

/// All models by their names, or why they cannot be read. Of a single one, something can be missing too.
pub type Found = Result<BTreeMap<String, Result<Figure, String>>, String>;

/// Finds the models if somebody can.
static FINDER: OnceLock<Finder> = OnceLock::new();

/// What has been found.
static FOUND: OnceLock<Found> = OnceLock::new();

/// Finds the models in the files of the game.
struct Finder(Box<dyn Fn() -> Found + Send + Sync>);

/// A model without the size that a profile gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct Figure {
    /// How wide the game takes it for (`MeshBodyDiameter`).
    pub width: f64,
    /// How high the game takes it for (`MeshFullHeight`).
    pub height: f64,
    /// Whether its feet are at the bottom of its character (`ModelOffsetType`).
    pub stands: bool,
    /// How far it is above the middle of its character otherwise (`FixupMeshPositionalOffset`).
    pub lift: f64,
    /// The frame around its mesh.
    pub bounds: Frame,
    /// How far it is tilted, raised and turned in its character, in degrees (`FixupMeshRotation`).
    pub turn: [f64; 3],
    /// Whether its scale is the same in all directions (`AnimeSkeletalCharacterModelBP`).
    pub is_even: bool,
    /// What moves it, if it has an animation (`AnimationBlueprintClass`), or why that cannot be read.
    pub motions: Option<Result<Arc<Motions>, String>>,
    /// The bone that is the head for projectiles, if it has one (`HeadShotBoneName`).
    pub head: Option<String>,
    /// What shots can hit.
    pub capsules: Vec<Capsule>,
    /// The bones that carry these and those that the animation names, without an animation. Each one comes after the one that it hangs on.
    pub bones: Vec<Joint>,
    /// The names of its bones that keep their places during sequences (`TranslationRetargetingMode` 1 in the skeleton).
    pub fixed: Vec<String>,
}

/// What moves all models with one class of animations (docs/porting-followup.md, C-111). The rules are in AimPort, only the data is not.
#[derive(Debug, Clone, PartialEq)]
pub struct Motions {
    /// The name of the class.
    pub class: String,
    /// All sequences by the names of their files.
    pub sequences: BTreeMap<String, Arc<Sequence>>,
    /// All blend spaces by the names of their files.
    pub grids: BTreeMap<String, Grid>,
    /// The bone of the hand that reaches for the weapon (`IKBone`).
    pub hand: String,
    /// The bone of the other hand, on which the place is that it reaches (`EffectorTarget`).
    pub target: String,
    /// The bones that the model moves while it stands (`ModifyBone`), from the first one that is moved on.
    pub shifts: Vec<Shift>,
    /// The bone that carries the weapon, and where this is on it (the socket `HoldRight` of the skeleton).
    pub hold: (String, Bone),
    /// Where weapons are, by their names without spaces (`DT_WP_Meso` or `DT_WP_Anime`).
    pub weapons: BTreeMap<String, Grip>,
    /// Where the other hand is on the weapon that a character has in its Blueprint, right at the place that carries it (`Pistol` of `FPSCharacter`).
    pub bare: Point,
}

/// A weapon in the hand of a model.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grip {
    /// Where it is, seen from the place that carries it.
    pub weapon: Bone,
    /// Where the other hand is on it (the socket `LeftGrip` of its mesh).
    pub place: Point,
}

/// A blend space.
#[derive(Debug, Clone, PartialEq)]
pub struct Grid {
    /// Both values.
    pub axes: [Axis; 2],
    /// All corners, in the order of the file.
    pub corners: Vec<Corner>,
    /// The names of its sequences, and how many times as fast it plays each of them.
    pub sequences: Vec<(String, f64)>,
}

/// What happens to a bone while a model stands.
#[derive(Debug, Clone, PartialEq)]
pub struct Shift {
    /// The name of the bone.
    pub bone: String,
    /// The place that it gets, seen from the model (`BMM_Replace` in `BCS_ComponentSpace`).
    pub place: Point,
    /// How far it is tilted, raised and turned in addition, in degrees and seen from the model (`BMM_Additive` in `BCS_ComponentSpace`).
    /// Without any (`BMM_Ignore`), these are 0.
    pub turn: [f64; 3],
}

/// A capsule on a bone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Capsule {
    /// The number of the bone.
    pub bone: usize,
    /// Its middle.
    pub middle: Point,
    /// How far it is tilted, raised and turned, in degrees.
    pub turn: [f64; 3],
    /// Its radius.
    pub radius: f64,
    /// Its length without the balls at its ends.
    pub length: f64,
}

/// Writes only what it is.
impl fmt::Debug for Finder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Finder")
    }
}

/// Offers something that finds the models. It is asked once, as soon as a scenario needs one of them. Only the first offer counts.
pub fn offer(finder: impl Fn() -> Found + Send + Sync + 'static) {
    FINDER.get_or_init(|| Finder(Box::new(finder)));
}

/// Returns the model with a name and how the files write that, or why there is none. If nobody can look for it, there is no reason either.
pub(super) fn find(name: &str) -> Result<(&'static str, &'static Figure), Option<String>> {
    let finder = FINDER.get().filter(|_| !is_closed()).ok_or(None)?;
    let found = FOUND.get_or_init(|| (finder.0)()).as_ref();
    let mut models = found.map_err(|reason| Some(reason.clone()))?.iter();
    let model = models.find(|(own, _)| own.eq_ignore_ascii_case(name));
    let (own, model) = model.ok_or_else(|| Some(format!("there is no model \"{name}\"")))?;
    let model = model
        .as_ref()
        .map_err(|reason| Some(format!("{own}: {reason}")))?;
    Ok((own, model))
}
