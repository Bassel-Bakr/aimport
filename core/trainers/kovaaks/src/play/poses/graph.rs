//! The animation of a model: its sequences and blend spaces in the places that the rules have for them (docs/porting-followup.md, C-111). All
//! characters with the same model and the same weapons share it.

use super::dancer::Walker;
use super::rules::POSES;
use crate::play::models::{Figure, Grid, Grip, Motions};
use geometry::space::{Point, Rotation};
use simulation::arena::dance::{Dance, Dancer, Held};
use simulation::arena::skins::{Bone, Joint};
use simulation::poses::limbs::Reach;
use simulation::poses::sequences::{Sequence, Slot};
use simulation::poses::spaces::{self, Space};
use simulation::poses::{hang, seen_from};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A sequence for the bones of a model.
#[derive(Debug)]
pub(super) struct Clip {
    /// The sequence.
    pub sequence: Arc<Sequence>,
    /// Where each bone is in it.
    slots: Vec<Slot>,
}

/// What moves a model.
#[derive(Debug)]
pub(crate) struct Graph {
    /// Its bones.
    pub(super) joints: Vec<Joint>,
    /// All sequences.
    pub(super) clips: Vec<Clip>,
    /// All blend spaces, whose sequences are among these.
    pub(super) spaces: Vec<Space>,
    /// The numbers of the sequences for standing: upright and crouched.
    pub(super) stands: [usize; 2],
    /// The numbers of those for turning on the spot: to the right and to the left.
    pub(super) turns: [usize; 2],
    /// The number of that for the air.
    pub(super) jump: usize,
    /// The number of the one that moves this a bit.
    pub(super) floats: usize,
    /// The numbers of the blend spaces for running ahead and back, each time upright and crouched.
    pub(super) walks: [[usize; 2]; 2],
    /// The number of the blend space for each kind of weapon.
    pub(super) guns: Vec<usize>,
    /// The left arm, whose hand reaches a place on the right one. That place is only known later.
    pub(super) reach: Reach,
    /// The bones that it moves while it stands upright: their numbers, their new places, and how they are turned in addition.
    pub(super) shifts: Vec<(usize, Point, Rotation)>,
    /// The number of the bone that carries the weapon, and where this is on it.
    hold: (usize, Bone),
    /// All weapons by the names of their models, each with the kind of its blend space.
    weapons: BTreeMap<String, Held>,
    /// That of an empty hand.
    empty: Held,
    /// That of a character that has never heard of one.
    bare: Held,
    /// The name of its class.
    class: String,
}

/// Collects the sequences and blend spaces that the rules name.
struct Shelf<'a> {
    /// The data of the class.
    motions: &'a Motions,
    /// What the names of its files begin with.
    prefix: &'a str,
    /// The model.
    figure: &'a Figure,
    /// The sequences so far, by their names.
    numbers: BTreeMap<String, usize>,
    /// The same ones in their order.
    clips: Vec<Clip>,
    /// The blend spaces so far.
    spaces: Vec<Space>,
}

impl Clip {
    /// Puts together a sequence and the bones of a model.
    fn new(sequence: &Arc<Sequence>, figure: &Figure) -> Self {
        let slot = |joint: &Joint| Slot {
            track: sequence
                .tracks
                .iter()
                .position(|track| track.bone.eq_ignore_ascii_case(&joint.name)),
            is_fixed: figure.fixed.contains(&joint.name),
            own: Bone {
                place: joint.place,
                turn: joint.turn,
                scale: joint.scale,
            },
        };
        Self {
            sequence: sequence.clone(),
            slots: figure.bones.iter().map(slot).collect(),
        }
    }

    /// Returns the pose at some second.
    pub fn pose(&self, second: f64, pose: &mut Vec<Bone>) {
        self.sequence.pose(&self.slots, second, pose);
    }
}

impl Shelf<'_> {
    /// Returns the number of a sequence with a whole name.
    fn clip(&mut self, name: &str) -> Result<usize, String> {
        if let Some(number) = self.numbers.get(name) {
            return Ok(*number);
        }
        let sequence = self.motions.sequences.get(name);
        let sequence = sequence.ok_or_else(|| format!("there is no sequence {name}"))?;
        self.clips.push(Clip::new(sequence, self.figure));
        let number = self.clips.len() - 1;
        self.numbers.insert(name.to_owned(), number);
        Ok(number)
    }

    /// Returns the number of a sequence from the rules.
    fn own_clip(&mut self, name: &str) -> Result<usize, String> {
        self.clip(&format!("{}{name}", self.prefix))
    }

    /// Returns the number of a blend space from the rules.
    fn space(&mut self, name: &str) -> Result<usize, String> {
        let name = format!("{}{name}", self.prefix);
        let grid = self.motions.grids.get(&name);
        let grid = grid.ok_or_else(|| format!("there is no blend space {name}"))?;
        let space = self
            .fill(grid)
            .map_err(|reason| format!("{name}: {reason}"))?;
        self.spaces.push(space);
        Ok(self.spaces.len() - 1)
    }

    /// Finds the sequences of a blend space.
    fn fill(&mut self, grid: &Grid) -> Result<Space, String> {
        let sequences = grid.sequences.iter().map(|(name, pace)| {
            let animation = self.clip(name)?;
            let sequence = &self.clips[animation].sequence;
            Ok(spaces::Sequence {
                animation,
                length: sequence.length,
                own_pace: sequence.pace,
                pace: *pace,
            })
        });
        Ok(Space {
            axes: grid.axes,
            corners: grid.corners.clone(),
            sequences: sequences.collect::<Result<_, String>>()?,
            repeats: true,
        })
    }
}

/// Finds two things by their names.
fn both<T>(
    names: &[String; 2],
    mut find: impl FnMut(&str) -> Result<T, String>,
) -> Result<[T; 2], String> {
    let [first, second] = names;
    Ok([find(first)?, find(second)?])
}

/// Returns the weapon that a model of a name shows in the hands. The one without a mesh is held like the usual one, but has no place for the
/// left hand, so that the hand goes to where it begins (`UpdateThirdPersonWeaponModel` and `GetEffectiveWeaponModel` of `BP_WeaponHandler`).
fn armed(motions: &Motions, name: Option<&str>) -> Result<Held, String> {
    let (known, kind) = POSES.weapon(name);
    let is_empty = known == POSES.empty;
    let held = if is_empty { &POSES.other } else { known };
    let held = held.replace(' ', "");
    let Grip { weapon, place } = *motions
        .weapons
        .get(&held)
        .ok_or_else(|| format!("there is no weapon {held}"))?;
    let has_mesh = !is_empty || name.is_none();
    Ok(Held {
        kind,
        weapon,
        place: if has_mesh { place } else { Point::default() },
    })
}

impl Graph {
    /// Puts together the animation of a model.
    pub fn new(figure: &Figure, motions: &Motions) -> Result<Self, String> {
        let prefix = POSES.classes.get(&motions.class);
        let mut shelf = Shelf {
            motions,
            prefix: prefix.ok_or_else(|| format!("nobody knows the rules of {}", motions.class))?,
            figure,
            numbers: BTreeMap::new(),
            clips: Vec::new(),
            spaces: Vec::new(),
        };
        let bone = |name: &str| {
            let number = figure
                .bones
                .iter()
                .position(|joint| joint.name.eq_ignore_ascii_case(name));
            number.ok_or_else(|| format!("it has no bone {name}"))
        };
        let above = |bone: usize| {
            figure.bones[bone]
                .parent
                .ok_or_else(|| "its arm is too short".to_owned())
        };
        let hand = bone(&motions.hand)?;
        let lower = above(hand)?;
        let shifts = motions.shifts.iter().map(|shift| {
            let [roll, pitch, yaw] = shift.turn;
            Ok((
                bone(&shift.bone)?,
                shift.place,
                Rotation::from_degrees(roll, pitch, yaw),
            ))
        });
        let weapons = POSES
            .weapons
            .keys()
            .map(|name| Ok((name.clone(), armed(motions, Some(name))?)));
        let [ahead, back] = &POSES.walks;
        let guns = POSES
            .guns
            .iter()
            .map(|name| shelf.space(name))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            joints: figure.bones.clone(),
            stands: both(&POSES.stands, |name| shelf.own_clip(name))?,
            turns: both(&POSES.turns, |name| shelf.own_clip(name))?,
            jump: shelf.own_clip(&POSES.jump)?,
            floats: shelf.own_clip(&POSES.floats)?,
            walks: [
                both(ahead, |name| shelf.space(name))?,
                both(back, |name| shelf.space(name))?,
            ],
            guns,
            reach: Reach {
                arm: [above(lower)?, lower, hand],
                target: bone(&motions.target)?,
                place: Point::default(),
                side: Point::default(),
            },
            shifts: shifts.collect::<Result<_, String>>()?,
            hold: (bone(&motions.hold.0)?, motions.hold.1),
            weapons: weapons.collect::<Result<_, String>>()?,
            empty: armed(motions, None)?,
            bare: Held {
                kind: POSES.weapon(None).1,
                weapon: Bone::STILL,
                place: motions.bare,
            },
            class: motions.class.clone(),
            clips: shelf.clips,
            spaces: shelf.spaces,
        })
    }

    /// Returns a weapon by the name of its model, or that of an empty hand.
    pub(super) fn weapon(&self, name: Option<&str>) -> Held {
        let own = name.and_then(|name| self.weapons.get(POSES.weapon(Some(name)).0));
        own.copied().unwrap_or(self.empty)
    }

    /// Returns where the left hand is on a weapon, seen from the right one, if the model has these bones and this scale (`TransformToBoneSpace`,
    /// 0x142bc6e80). The weapon hangs on its bone by way of the size of the whole model, so that the place depends on that size.
    pub(super) fn grip(&self, weapon: Held, bones: &[Bone], scale: Point) -> Point {
        let (carrier, hold) = &self.hold;
        let own = &bones[*carrier];
        let carrier = Bone {
            place: own.place.scaled(scale),
            scale: own.scale.scaled(scale),
            ..*own
        };
        let held = hang(&hang(&carrier, hold), &weapon.weapon);
        let place = held.place + held.turn.apply(weapon.place.scaled(held.scale));
        let shrink = Point::from(
            scale
                .axes()
                .map(|part| if part == 0.0 { 0.0 } else { part.recip() }),
        );
        let spot = Bone {
            place: place.scaled(shrink),
            ..*own
        };
        seen_from(&spot, &bones[self.reach.target]).place
    }
}

/// An animation that characters share.
#[derive(Debug)]
pub(crate) struct Steps(pub Arc<Graph>);

impl Dance for Steps {
    fn dancer(&self) -> Box<dyn Dancer> {
        Box::new(Walker::new(self.0.clone()))
    }

    fn held(&self, weapon: Option<&str>) -> Held {
        self.0.weapon(weapon)
    }

    fn bare(&self) -> Held {
        self.0.bare
    }

    fn class(&self) -> &str {
        &self.0.class
    }
}
