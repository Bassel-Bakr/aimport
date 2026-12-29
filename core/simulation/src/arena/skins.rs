//! Characters whose model shots hit instead of the shapes of the body (`MeshHitDetection` of KovaaKs, docs/porting-followup.md, C-110).
//!
//! The model has capsules that hang on its bones. Its animation moves these in each frame ([`super::dance`]). If nobody knows the model or its
//! animation, nothing can hit the character, and [`Arena::lacks_poses`] tells so.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Arena;
use super::being::Being;
use super::bodies::Part;
use super::dance::{Dancer, Gait, Habit, Held, Shared};
use super::lumps::{Hook, Pose, Sway};
use super::role::Member;
use crate::SIMULATION;
use crate::growth::{of_capsule, takes};
use crate::zones::crowd::Blocker;
use geometry::space::{Point, Rotation};
use std::f64::consts::PI;

/// A bone of a model as the files of the game have it, without an animation.
#[derive(Debug, Clone, PartialEq)]
pub struct Joint {
    /// Its name.
    pub name: String,
    /// The number of the bone that it hangs on, if it is not the first one.
    pub parent: Option<usize>,
    /// Where it is, seen from that bone.
    pub place: Point,
    /// How it is turned, seen from that bone.
    pub turn: Rotation,
    /// How big it is in each of its own directions, seen from that bone.
    pub scale: Point,
}

/// A capsule that hangs on a bone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pad {
    /// The number of the bone.
    pub bone: usize,
    /// Its middle, seen from the bone.
    pub middle: Point,
    /// How it is turned, seen from the bone. Without a turn, it is upright.
    pub turn: Rotation,
    /// Its radius.
    pub radius: f64,
    /// Its length without the balls at its ends.
    pub length: f64,
    /// Whether it is the head for a ray, and whether it is that for a projectile.
    pub is_head: [bool; 2],
}

/// What a model with bones looks like, by which the game knows whether a character gets another one.
#[derive(Debug, Clone, PartialEq)]
pub struct Mesh {
    /// The name of its model. Each one has a mesh of its own.
    pub name: &'static str,
    /// What moves its bones, if it has an animation.
    pub dance: Option<Shared>,
}

/// The model of a character, as big as its profile makes it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Model {
    /// Its bones, in the order that each pose has to have.
    pub joints: Vec<Joint>,
    /// Where they always are, if the model has no animation.
    pub still: Vec<Bone>,
    /// The mesh that hangs on them. One that is made of shapes or that the game does not know has none, and leaves its character the one that it had. What it says about bones then
    /// holds for a character that never had another one.
    pub mesh: Option<Mesh>,
    /// What shots can hit.
    pub pads: Vec<Pad>,
    /// Whether AimPort does not know what shots can hit, or how that moves.
    pub is_unknown: bool,
    /// Whether the game has none with its name. Its character then keeps the last mesh and its animation as they are, but shows them (0x14104b5b0). What it
    /// says about bones holds for a character that never had another mesh.
    pub is_foreign: bool,
    /// How big it is, compared to what the files have, in each direction.
    pub scale: Point,
    /// The frame around its mesh, before it gets its scale.
    pub bounds: Frame,
    /// How far it is above the middle of the character.
    pub lift: f64,
    /// How it is turned, seen from the character.
    pub turn: Rotation,
}

/// A box and a ball around something, by which the renderer finds out whether it is in the picture.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Frame {
    /// The middle of both.
    pub middle: Point,
    /// How far the box goes from there along each axis.
    pub half: Point,
    /// The radius of the ball.
    pub radius: f64,
}

/// Where a model is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// Its place.
    pub place: Point,
    /// How it is turned.
    pub turn: Rotation,
    /// How big it is in each of its own directions.
    pub scale: Point,
}

/// Where a bone is in a frame, seen from the model without its scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bone {
    /// Its place.
    pub place: Point,
    /// How it is turned.
    pub turn: Rotation,
    /// How big it is in each of its own directions.
    pub scale: Point,
}

impl Bone {
    /// One that is where that is what carries it.
    pub const STILL: Self = Self {
        place: Point {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        turn: Rotation {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 1.0,
        },
        scale: Point {
            x: 1.0,
            y: 1.0,
            z: 1.0,
        },
    };
}

/// A capsule where it is now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    /// The capsule.
    pub part: Part,
    /// Whether it is the head for a ray, and whether it is that for a projectile.
    pub is_head: [bool; 2],
}

/// What shots can hit on a bone of a model, as a character has it.
#[derive(Debug)]
struct Worn {
    /// What the model says about it.
    pad: Pad,
    /// The scale that its body has got last, if it has one yet (0x142e8a520).
    grown: Option<Point>,
    /// The middle of its body, seen from the bone. All capsules on a bone are one body, whose middle stays as it was made, whatever scale they get later.
    core: Point,
    /// How its body moves.
    sway: Sway,
}

impl From<&Pad> for Worn {
    /// Returns one without a body yet.
    fn from(pad: &Pad) -> Self {
        Self {
            pad: *pad,
            grown: None,
            core: Point::default(),
            sway: Sway::default(),
        }
    }
}

/// What a character has on its bones.
#[derive(Debug, Default)]
pub struct Skin {
    /// Where its bones are, if an animation moves them.
    bones: Vec<Bone>,
    /// What shots can hit of its model.
    pads: Vec<Worn>,
    /// The pose of its character in which that hung last.
    pose: Pose,
    /// What moves them.
    dancer: Option<Box<dyn Dancer>>,
    /// The name of the model whose mesh it has.
    mesh: Option<&'static str>,
    /// How big that is, compared to what the files have, in each direction.
    size: Point,
    /// How big it was on its character as its capsules got the bodies that they have.
    made: Point,
    /// Whether its animation stands still, because its character shows a model without one (`bPauseAnims`).
    is_paused: bool,
    /// Whether the game does not know the model that its character got last.
    is_foreign: bool,
    /// How that holds the weapons of its character.
    dance: Option<Shared>,
    /// The last animation that it has got, whose class stays while a model has none (`SetAnimationBlueprintClass`).
    class: Option<Shared>,
    /// Where its weapon is on the place that carries it, since its animation has heard of one last, if it has (`UpdateThirdPersonWeaponModel`).
    gun: Option<Bone>,
    /// What it remembers for its poses, whatever its model is.
    pub habit: Habit,
    /// The frame around its last pose, and where the model was as it got that. A new pose takes it away (+0x601, +0x618 and +0x640 of the mesh).
    outline: Option<(Frame, Spot)>,
    /// When the game has drawn it last, if it did.
    pub drawn: Option<f64>,
    /// What shots can hit now.
    pub pieces: Vec<Piece>,
    /// The same of a model that a character only shows, while shots hit its shapes.
    shown: Vec<Piece>,
    /// Whether shots could not hit it after one of its movements because nobody knows its model.
    is_bare: bool,
}

impl Frame {
    /// Returns the frame around this one after its middle has got to a place and its axes have become others. The box grows with a turn, but the ball
    /// only does with the scale (0x141546de0).
    fn led(&self, middle: Point, [ahead, right, up]: [Point; 3]) -> Self {
        let along = |axis: Point, half: f64| Point::from(axis.axes().map(|part| part.abs() * half));
        let half = along(ahead, self.half.x) + along(right, self.half.y) + along(up, self.half.z);
        let sizes = ahead.scaled(ahead) + right.scaled(right) + up.scaled(up);
        let widest = sizes.axes().into_iter().fold(0.0, f64::max).sqrt();
        Self {
            middle,
            half,
            radius: (self.radius * widest).min(half.length()),
        }
    }
}

impl Spot {
    /// Returns where a point of the model is.
    fn show(&self, point: Point) -> Point {
        self.place + self.turn.apply(point.scaled(self.scale))
    }

    /// Returns the frame of the mesh as it is here (0x141546f10).
    fn frame(&self, bounds: &Frame) -> Frame {
        let [ahead, right, up] = self.turn.axes();
        let axes = [
            ahead * self.scale.x,
            right * self.scale.y,
            up * self.scale.z,
        ];
        bounds.led(self.show(bounds.middle), axes)
    }

    /// Returns what has become of a frame that was around the model at another spot (0x142b86f00).
    fn carry(&self, frame: &Frame, last: &Self) -> Frame {
        let back = last.turn.inverse();
        let [now, before] = [self.scale, last.scale];
        let growth = Point::new(now.x / before.x, now.y / before.y, now.z / before.z);
        let lead = |way: Point| self.turn.apply(back.apply(way).scaled(growth));
        let axes = Rotation::default().axes().map(lead);
        frame.led(self.place + lead(frame.middle - last.place), axes)
    }
}

impl Pad {
    /// Returns the corners of the box around it on a bone at a place, with the turn and the scale of that. The smallest number of the scale counts for
    /// all of it (0x142b141a0).
    fn corners(&self, place: Point, turn: Rotation, scale: Point) -> [Point; 2] {
        let nearer = |one: f64, other: f64| if other.abs() < one.abs() { other } else { one };
        let size = scale.axes().into_iter().fold(f64::INFINITY, nearer);
        let middle = place + turn.apply(self.middle * size);
        let way = turn
            .after(self.turn)
            .apply(Point::new(0.0, 0.0, size * self.length / 2.0));
        let wide = Point::from(way.axes().map(|part| part.abs() + size * self.radius));
        [middle - wide, middle + wide]
    }

    /// Returns its radius, and half of its length without its ends, on a bone with a scale (0x142e93a10).
    fn size(&self, scale: Point) -> [f64; 2] {
        let numbers = &SIMULATION.arena_skins;
        let mut scale = scale.axes().map(f64::abs);
        if scale.iter().all(|part| *part <= numbers.tiny) {
            scale = [numbers.least; 3];
        }
        let [ahead, aside, up] = scale;
        let half = ((2.0 * self.radius + self.length) * up / 2.0).max(numbers.least);
        let wide = ahead.max(aside) * self.radius;
        let radius = if wide < numbers.least {
            numbers.least
        } else {
            wide.min(half)
        };
        [radius, (2.0 * (half - radius)).max(numbers.least) / 2.0]
    }

    /// Returns its volume on a bone with a scale (0x1434d9e30).
    fn volume(&self, scale: Point) -> f64 {
        let [radius, half] = self.size(scale);
        PI * radius * radius * (2.0 * half + radius * 4.0 / 3.0)
    }

    /// Returns it on a bone at a place, with the turn and the scale of that.
    fn on(&self, place: Point, turn: Rotation, scale: Point) -> Piece {
        let [radius, half] = self.size(scale);
        let middle = place + turn.apply(self.middle.scaled(scale));
        let way = turn.after(self.turn).apply(Point::new(0.0, 0.0, half));
        Piece {
            part: Part::Round {
                ends: [middle - way, middle + way],
                radius,
            },
            is_head: self.is_head,
        }
    }
}

/// Returns the middle of the body that all capsules on a bone with a scale make, seen from the bone. Each of them counts by its volume, because they have one
/// density (0x142e72380, 0x142ea3e40, 0x1434d6d70 and 0x142e8be00).
fn core(pads: &[Worn], bone: usize, scale: Point) -> Point {
    let own = pads
        .iter()
        .map(|worn| &worn.pad)
        .filter(|pad| pad.bone == bone);
    let (sum, whole) = own.fold((Point::default(), 0.0), |(sum, whole), pad| {
        let volume = pad.volume(scale);
        (sum + pad.middle.scaled(scale) * volume, whole + volume)
    });
    sum * (1.0 / whole)
}

/// Puts two points together, axis by axis.
fn each(one: Point, other: Point, choose: fn(f64, f64) -> f64) -> Point {
    Point::new(
        choose(one.x, other.x),
        choose(one.y, other.y),
        choose(one.z, other.z),
    )
}

/// Tells whether a scale is the same in all directions.
fn is_even(scale: Point) -> bool {
    let [x, y, z] = scale.axes();
    let gaps = [x - y, x - z, y - z];
    gaps.iter()
        .all(|gap| gap.abs() <= SIMULATION.arena_skins.even)
}

impl Skin {
    /// Returns that of a new character, whose first mesh is as big as in the files (`CharacterMesh0` of the Blueprint `FPSCharacter`).
    pub fn new() -> Self {
        Self {
            size: Point::new(1.0, 1.0, 1.0),
            ..Self::default()
        }
    }

    /// Gets the mesh of a model, for a character with this weapon in its hands, and tells whether it is another one. With the same one, its animation
    /// goes on and only hears of the weapon by the name of its model (0x142b9a920 and 0x142b98e10). Without one, the last mesh stays hidden and its animation
    /// stands still, but still hears of the weapon (`HideSkeletalMesh` of `DefaultStaticCharacterModelBP`). A model without an animation shows its own pose,
    /// because the game only plays an animation for the skeleton that it was made for (0x142b94170). With a model that the game does not know, all stays as it
    /// was (0x14104b5b0).
    pub fn dress(
        &mut self,
        model: Option<&Model>,
        [look, heard]: [Option<&str>; 2],
        hears: bool,
    ) -> bool {
        let mesh = model.and_then(|model| model.mesh.as_ref());
        self.is_foreign = model.is_some_and(|model| model.is_foreign);
        if !self.is_foreign {
            self.is_paused = mesh.is_none_or(|mesh| mesh.dance.is_none());
        }
        if let Some(model) = model.filter(|model| model.mesh.is_some() || self.mesh.is_none()) {
            self.size = model.scale;
        }
        let is_new = mesh.is_some_and(|mesh| self.mesh.replace(mesh.name) != Some(mesh.name));
        if let Some(mesh) = mesh {
            self.dance.clone_from(&mesh.dance);
            self.class = mesh.dance.clone().or(self.class.take());
        }
        if is_new || self.mesh.is_none() {
            self.fit(model);
        }
        if is_new {
            self.bones.clear();
            self.outline = None;
            self.dancer = self.dance.as_ref().map(|dance| dance.dancer());
        }
        if hears {
            self.take(look);
        }
        let first = self.first([look, heard]).filter(|_| is_new);
        if let Some((dancer, first)) = self.dancer.as_mut().zip(first) {
            dancer.begin(first);
        }
        is_new
    }

    /// Returns how a new animation holds the weapon, by the names of the models of that in the hands and of the one of which the last animation has heard.
    /// It asks for the kind of the former by itself (`InvalidateWeaponType`), but the character still shows the latter, or the one of its Blueprint.
    fn first(&self, [look, heard]: [Option<&str>; 2]) -> Option<Held> {
        let dance = &self.dance.as_ref()?.0;
        let own = self.gun.map_or_else(
            || dance.bare(),
            |weapon| Held {
                weapon,
                ..dance.held(heard)
            },
        );
        Some(Held {
            kind: dance.held(look).kind,
            ..own
        })
    }

    /// Tells whether a model leaves it the class of animations that it has, because that is its own one too, or because it names none.
    pub fn keeps_class(&self, model: &Model) -> bool {
        let next = model.mesh.as_ref().and_then(|mesh| mesh.dance.as_ref());
        next.is_none_or(|next| {
            self.class
                .as_ref()
                .is_some_and(|last| last.class() == next.class())
        })
    }

    /// Gets the capsules of a model. They keep their sizes if they are the same as before.
    fn fit(&mut self, model: Option<&Model>) {
        let pads = model.iter().flat_map(|model| &model.pads);
        if !self.pads.iter().map(|worn| &worn.pad).eq(pads.clone()) {
            self.pads.clear();
            self.pads.extend(pads.map(Worn::from));
        }
    }

    /// Returns how its animation holds a weapon by the name of the model of that. While its character has a model that is made of shapes or that the game
    /// does not know, no table is asked for the place of the weapon, so that it is where the hand is (0x14104bd70 and 0x1413b8930).
    fn held(&self, look: Option<&str>) -> Option<Held> {
        let held = self.dance.as_ref()?.held(look);
        let weapon = if self.is_paused || self.is_foreign {
            Bone::STILL
        } else {
            held.weapon
        };
        Some(Held { weapon, ..held })
    }

    /// Lets its animation know which weapon the character has in its hands, by the name of the model of that. It measures the place of the left hand anew
    /// then, a moment later or when it does that anyway (`ReInitWeapon`).
    pub fn take(&mut self, look: Option<&str>) {
        let held = self.held(look);
        self.gun = Some(held.map_or(Bone::STILL, |held| held.weapon));
        self.dancer
            .as_mut()
            .zip(held)
            .into_iter()
            .for_each(|(dancer, held)| dancer.take(held));
    }

    /// Tells whether its bones move in a frame that ends now, because the game has drawn it a short time ago (0x142bc6630 and 0x142bc5bf0).
    pub fn is_fresh(&self, now: f64) -> bool {
        self.drawn
            .is_some_and(|drawn| drawn > now - SIMULATION.arena_skins.fresh)
    }

    /// Lets its animation go on after the character has moved, and tells whether its bones move with that. They stay where they are if they are
    /// not to move. While it stands still, nothing goes on (0x142b9c470), but its bones get the same pose again, with a new frame around it.
    pub fn dance(&mut self, gait: &Gait, moves: bool) -> bool {
        self.outline = self.outline.filter(|_| !moves);
        let Self {
            bones,
            dancer,
            habit,
            is_paused,
            ..
        } = self;
        let Some(dancer) = dancer.as_mut().filter(|_| !*is_paused) else {
            return false;
        };
        dancer.dance(habit, gait, moves.then_some(bones));
        moves
    }

    /// Returns the frame around it at a spot, if it has been anywhere yet (0x142b86f00).
    pub fn frame(&self, spot: &Spot) -> Option<Frame> {
        self.outline
            .as_ref()
            .map(|(frame, last)| spot.carry(frame, last))
    }

    /// Measures the frame around it at a spot, if it has a new pose. That is around its capsules, or that of its mesh if its scale is not the same
    /// in all directions, if it has none or if nobody can see it at that moment. The one of the mesh moves with the first bone (0x142ba9240, 0x142b9c330,
    /// and 0x142b958a0 for +0x6e8 of the mesh).
    pub(super) fn measure(&mut self, model: &Model, spot: &Spot, is_hidden: bool) {
        if self.outline.is_some() {
            return;
        }
        let frame = self
            .span(model, spot)
            .filter(|_| !is_hidden && is_even(spot.scale));
        let frame = frame.unwrap_or_else(|| {
            let ends = self.bones.first().zip(model.joints.first());
            let shift = ends.map_or(Point::default(), |(bone, joint)| bone.place - joint.place);
            spot.frame(&Frame {
                middle: model.bounds.middle + shift,
                ..model.bounds
            })
        });
        self.outline = Some((frame, *spot));
    }

    /// Returns the frame around its capsules at a spot, if it has some (0x142ea3960).
    fn span(&self, model: &Model, spot: &Spot) -> Option<Frame> {
        let bones = if model.still.is_empty() {
            &self.bones
        } else {
            &model.still
        };
        let corners = self.pads.iter().filter_map(|Worn { pad, .. }| {
            let bone = bones.get(pad.bone)?;
            Some(pad.corners(
                spot.show(bone.place),
                spot.turn.after(bone.turn),
                spot.scale.scaled(bone.scale),
            ))
        });
        let [low, high] = corners.reduce(|[low, high], [least, most]| {
            [each(low, least, f64::min), each(high, most, f64::max)]
        })?;
        let least = SIMULATION.arena_skins.narrowest / 2.0;
        let half = each(
            (high - low) * 0.5,
            Point::new(least, least, least),
            f64::max,
        );
        Some(Frame {
            middle: (low + high) * 0.5,
            half,
            radius: half.length(),
        })
    }

    /// Lets the delays of its animation pass.
    pub fn wait(&mut self, time: f64, scale: Point) {
        let Self { bones, dancer, .. } = self;
        dancer
            .iter_mut()
            .for_each(|dancer| dancer.wait(time, bones, scale));
    }

    /// Lets the capsules of its model lose their bodies and get new ones, which have the scale that the model has at this moment and have not moved yet. That
    /// happens before it gets the size of another profile, or another mesh (0x141071190, 0x142f0c0a0 and 0x142b23f20).
    pub fn embody(&mut self, scale: Point) {
        self.made = scale;
        self.pads
            .iter_mut()
            .for_each(|worn| *worn = Worn::from(&worn.pad));
    }

    /// Lets the capsules of a model with a scale follow that of their bones, unless it changes too little (0x142eb99f0, 0x142e9ea40 and 0x142e8a520). They
    /// do that also while nobody can touch them.
    fn grow(&mut self, model: &Model, scale: Point, follows_all: bool) {
        let made = self.made;
        let bones = if model.still.is_empty() {
            &self.bones
        } else {
            &model.still
        };
        for index in 0..self.pads.len() {
            let Worn {
                pad: Pad { bone: number, .. },
                grown,
                ..
            } = self.pads[index];
            let Some(bone) = bones.get(number) else {
                continue;
            };
            let [first, own] = [made, scale].map(|scale| {
                if is_even(scale) {
                    scale.scaled(bone.scale)
                } else {
                    scale
                }
            });
            if grown.is_none() {
                self.pads[index].core = core(&self.pads, number, first);
            }
            let last = grown.unwrap_or(first);
            let is_other = takes(of_capsule(last.axes()), own.axes(), follows_all);
            self.pads[index].grown = Some(if is_other { own } else { last });
        }
    }

    /// Hangs the capsules of a model on its bones, which shots can hit or not, while it is at a spot (0x142eb99f0 and 0x142e9ea40).
    fn hang(&mut self, (model, is_hit): (&Model, bool), (spot, pose): (&Spot, Pose)) {
        self.pose = pose;
        let bones = if model.still.is_empty() {
            &self.bones
        } else {
            &model.still
        };
        let pieces = if is_hit {
            &mut self.pieces
        } else {
            &mut self.shown
        };
        pieces.extend(self.pads.iter_mut().filter_map(
            |Worn {
                 pad,
                 grown,
                 core,
                 sway,
             }| {
                let bone = bones.get(pad.bone)?;
                let own = (*grown)?;
                let (middle, turn) = (spot.show(bone.place), spot.turn.after(bone.turn));
                sway.hang(Hook {
                    bone: middle,
                    middle: middle + turn.apply(*core),
                    turn,
                });
                Some(pad.on(middle, turn, own))
            },
        ));
    }

    /// Takes away what hangs on its bones, for good or until it hangs somewhere else.
    fn clear(&mut self, is_gone: bool) {
        self.pieces.clear();
        self.shown.clear();
        if is_gone {
            self.pads.iter_mut().for_each(|worn| worn.sway.vanish());
        }
    }

    /// Lets its bodies be put with its character to a pose of that.
    pub fn jump(&mut self, pose: Pose) {
        let last = self.pose;
        self.pads
            .iter_mut()
            .for_each(|worn| worn.sway.jump(last, pose));
    }

    /// Lets the physics move its bodies in a frame of the game with a length.
    pub fn settle(&mut self, frame: f64) {
        self.pads.iter_mut().for_each(|worn| worn.sway.step(frame));
    }

    /// Returns the bodies that others cannot move through, with how they move.
    pub fn bodies(&self) -> impl Iterator<Item = Blocker> {
        let hung = self.pads.iter().filter(|worn| worn.sway.is_there());
        self.pieces
            .iter()
            .zip(hung)
            .filter_map(|(piece, worn)| worn.sway.body(piece.part.capsule()?))
    }
}

impl Member<'_> {
    /// Tells whether it has a model with an animation that counts.
    pub fn dances(&self) -> bool {
        let mesh = self.look().and_then(|model| model.mesh.as_ref());
        mesh.is_some_and(|mesh| mesh.dance.is_some())
    }

    /// Tells whether shots hit the mesh that its character had before, because its own model is made of shapes or unknown to the game.
    pub fn borrows(&self) -> bool {
        self.model
            .as_ref()
            .is_some_and(|model| model.mesh.is_none())
    }

    /// Returns the model that it shows, whether shots hit that or its shapes.
    pub(super) fn look(&self) -> Option<&Model> {
        self.model.as_ref().or(self.shown.as_ref())
    }
}

impl<'a> Being<'a> {
    /// Returns the model whose mesh it has now: its own one, or the last one with bones if that is made of shapes or unknown to the game. The mesh stays where that one has put it
    /// in its character, with the size that it had there (`ApplyTransforms` of `DefaultStaticCharacterModelBP`, 0x1410705b0).
    pub(super) fn worn(&self) -> Option<&'a Model> {
        let member = self.member;
        let own = member.look()?;
        let has_own = own.mesh.is_some() || own.is_unknown;
        Some(if has_own {
            own
        } else {
            self.worn.unwrap_or(own)
        })
    }

    /// Returns the model that shots hit, if they hit one: its own one, or the first mesh of a character as long as that never got a profile. Only
    /// 0x141071190 takes the collision of the latter away.
    fn struck(&self) -> Option<&'a Model> {
        let member = self.member;
        let first = member.shown.as_ref().filter(|_| self.spare.is_some());
        member.model.as_ref().or(first)
    }

    /// Returns what notices on its model that it only overlaps something, such as the objects of a map or the balls of abilities. The first mesh of a
    /// character does not (0x142ae8470).
    pub(super) fn feelers(&self) -> &[Piece] {
        if self.member.model.is_some() {
            &self.skin.pieces
        } else {
            &[]
        }
    }

    /// Tells whether nothing can hit its model now because nobody knows what there is to hit, or how it moves.
    fn lacks_pose(&self) -> bool {
        self.struck().is_some_and(|model| model.is_unknown) && !self.figure.is_hidden()
    }

    /// Returns how big its model is, compared to what the files have, in each direction.
    pub(super) fn model_scale(&self) -> Point {
        let [wide, high] = self.figure.scale();
        let scale = self.skin.size;
        scale.scaled(Point::new(wide, wide, high))
    }

    /// Returns the place that is this far above its middle, at its written size and as it stands or leans.
    pub(super) fn lifted(&self, lift: f64) -> Point {
        let [_, high] = self.figure.scale();
        self.figure.middle() + self.figure.tilted(Point::new(0.0, 0.0, lift * high))
    }

    /// Returns where its model is now.
    pub(super) fn spot(&self, model: &Model) -> Spot {
        Spot {
            place: self.lifted(model.lift),
            turn: self.figure.turn().after(model.turn),
            scale: self.model_scale(),
        }
    }

    /// Returns where its mesh is until it gets the place and the size of a new model: where the last one has put it, or in its middle at first
    /// (`CharacterMesh0` of the Blueprint `FPSCharacter`, which is turned like all models).
    pub(super) fn last_spot(&self, model: &Model) -> Spot {
        let last = self.worn;
        Spot {
            place: self.lifted(last.map_or(0.0, |last| last.lift)),
            turn: self.figure.turn().after(last.unwrap_or(model).turn),
            scale: self.model_scale(),
        }
    }

    /// Tells whether nobody can see its mesh now: neither its character, nor the mesh while that shows shapes (0x142b9c330, `HideSkeletalMesh` of
    /// `DefaultStaticCharacterModelBP`).
    pub(super) fn hides_mesh(&self) -> bool {
        let shows = |model: &Model| model.mesh.is_some() || model.is_foreign;
        self.figure.is_hidden() || !self.member.look().is_some_and(shows)
    }

    /// Lets the capsules of its model be where it is now. Nothing can hit them while nobody can touch it.
    pub fn hang(&mut self) {
        self.hear_put();
        self.skin.clear(self.figure.is_hidden());
        let is_hit = self.struck().is_some();
        let Some(model) = self.worn().filter(|model| !model.is_unknown) else {
            return;
        };
        let spot = self.spot(model);
        self.skin.measure(model, &spot, self.hides_mesh());
        self.skin.grow(model, spot.scale, self.figure.follows_all());
        if !self.figure.is_hidden() {
            let pose = (self.figure.middle(), self.figure.turn());
            self.skin.hang((model, is_hit), (&spot, pose));
        }
    }
}

impl Arena<'_> {
    /// Tells whether shots could not hit somebody after a movement because nobody knows its model.
    pub fn lacks_poses(&self) -> bool {
        self.all.iter().any(|being| being.skin.is_bare)
    }

    /// Lets the bones of a character move after everybody has moved. The game computes them on another thread meanwhile. They are there before the
    /// recordings and the projectiles that are new in the frame, but not at a fixed place among the own steps of the characters
    /// (0x142aff4a0, 0x142b8b8c0 and 0x142eabd70).
    pub(super) fn animate(&mut self, index: usize) {
        let beat = self.beat_of(index);
        if self.all[index].dance(beat, self.time) {
            self.refresh(index);
            self.touch(index);
            self.clash(index);
        }
        let lacks_pose = self.all[index].lacks_pose();
        self.all[index].skin.is_bare |= lacks_pose;
    }

    /// Returns all parts of a character that a ray can hit, and whether they are its head: those of its body, or those of its model.
    pub(super) fn parts(&self, index: usize) -> impl Iterator<Item = (&Part, bool)> {
        let limbs = self.seen[index].all_limbs().flatten();
        let limbs = limbs.map(|limb| (&limb.part, limb.is_head));
        let pieces = self.all[index].skin.pieces.iter();
        limbs.chain(pieces.map(|piece| (&piece.part, piece.is_head[0])))
    }
}
