//! What moves the bones of a character whose model has an animation (docs/porting-followup.md, C-111). The arena knows when the game does that and
//! what it knows about the character then. What comes of it is up to whoever has the sequences.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::being::Being;
use super::skins::{Bone, Frame};
use super::{Arena, Stage};
use crate::SIMULATION;
use crate::clocks::Clock;
use crate::zones::figure::Mind;
use geometry::maths::Maths;
use geometry::space::{Point, Rotation};
use std::fmt::Debug;
use std::ops::Deref;
use std::sync::Arc;

/// The animation of a model, for all characters that have it.
pub trait Dance: Debug + Send + Sync {
    /// Returns what moves the bones of one of them. It begins with [`Dancer::begin`].
    fn dancer(&self) -> Box<dyn Dancer>;

    /// Returns how it holds a weapon by the name of the model of that, or none.
    fn held(&self, weapon: Option<&str>) -> Held;

    /// Returns how the character has its weapon in its Blueprint, before the game has told it about any.
    fn bare(&self) -> Held;

    /// Returns the name of the class of its animations, which several models can share.
    fn class(&self) -> &str;
}

/// How a model holds a weapon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Held {
    /// The number of its kind.
    pub kind: usize,
    /// Where it is, seen from the place that carries it.
    pub weapon: Bone,
    /// Where the other hand is on it.
    pub place: Point,
}

/// What moves the bones of a character.
pub trait Dancer: Debug {
    /// Begins anew, as with a new model, for a character with this weapon in its hands.
    fn begin(&mut self, weapon: Held);

    /// Lets a frame pass after the character has moved, and puts its bones where they are then, seen from the model. Without bones, only the
    /// time of the animation passes.
    fn dance(&mut self, habit: &Habit, gait: &Gait, bones: Option<&mut Vec<Bone>>);

    /// Lets the delays of the animation pass at the end of a frame of this length, with the bones and the scale that the model has then.
    fn wait(&mut self, time: f64, bones: &[Bone], scale: Point);

    /// Hears that the character has another weapon in its hands.
    fn take(&mut self, weapon: Held);
}

/// Notices at the start of the own step of a character how it is, for its later poses. A line from one place to another one meets something
/// somewhere or not.
pub type Notice = fn(&mut Habit, &Look, &dyn Fn(Point, Point) -> Option<Point>);

/// An animation that a model shares with others.
#[derive(Debug, Clone)]
pub struct Shared(pub Arc<dyn Dance>);

impl PartialEq for Shared {
    /// Tells whether both are the same one.
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Deref for Shared {
    type Target = dyn Dance;

    /// Returns the animation.
    fn deref(&self) -> &Self::Target {
        &*self.0
    }
}

/// What a character remembers for its poses, whatever its model is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Habit {
    /// Where its feet look, in degrees (`WorldRotationIdle`, +0xc2c).
    pub feet: f64,
    /// How far its waist is turned, in degrees (`ZAngleIdle`, +0x9ac).
    pub waist: f64,
    /// Whether its feet turn with its body as soon as it stands (`bFlagSetRotation`, +0xc38).
    pub is_free: bool,
    /// How high its middle was the last time (+0xc08).
    pub height: f64,
    /// How far up it looks, in degrees (`YAngleIdle`, +0x9a8).
    pub pitch: f64,
    /// How much of the pose in the air there is (`JumpPoseAlpha`, +0xc20).
    pub hanging: f64,
}

/// How a character is at the start of its own step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// The place of its model.
    pub place: Point,
    /// Its middle.
    pub middle: Point,
    /// Its velocity.
    pub velocity: Point,
    /// The direction up as it stands or leans.
    pub up: Point,
    /// Where its body looks, in degrees.
    pub front: f64,
    /// Where its camera looks: to the right and up, in degrees.
    pub camera: [f64; 2],
    /// How many seconds its frame takes.
    pub time: f64,
}

/// How a character is after its movement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gait {
    /// Its velocity.
    pub velocity: Point,
    /// How its body is turned.
    pub body: Rotation,
    /// Its highest speed (0x141042e80).
    pub most: f64,
    /// Whether it falls.
    pub is_falling: bool,
    /// Which part of the way down to its crouch is behind it (`CrouchAlpha`, +0xdac).
    pub depth: f64,
    /// How much its player turns now, as the game counts that (`TurnAxis`, +0x9a4).
    pub turn: f64,
    /// How many seconds its frame takes.
    pub time: f64,
}

impl Default for Habit {
    /// Returns what a new character has.
    fn default() -> Self {
        Self {
            feet: 0.0,
            waist: 0.0,
            is_free: true,
            height: 0.0,
            pitch: 0.0,
            hanging: 0.0,
        }
    }
}

impl<'a> Being<'a> {
    /// Returns how it is after its movement in a frame of this length. The part of its way down is that of its last step, because the pose comes
    /// before the next one. Only a mouse turns a character in the way that its pose shows, so no bot does.
    fn gait(&self, time: f64) -> Gait {
        let figure = &self.figure;
        Gait {
            velocity: figure.speed(),
            body: figure.turn(),
            most: figure.own_speed(),
            is_falling: figure.falls(),
            depth: figure.depth(),
            turn: match &figure.mind {
                Mind::Player(hands) => hands.swerve(),
                Mind::Pilot(_) => 0.0,
            },
            time,
        }
    }

    /// Lets its animation know which weapon it has in its hands now, also if that is the same one as before (0x141080710). The game does that at each new
    /// place (0x14107f2b0), when sights are up or let go of (0x141094140 and 0x141094550), and when a player changes his weapon. A bot that changes its own
    /// goes on in the pose of the last one until then (0x141080570).
    pub(super) fn grasp(&mut self) {
        if self.hears() {
            self.hear();
        }
    }

    /// Lets its animation hear of the weapon in its hands.
    fn hear(&mut self) {
        self.heard = self.held_look();
        self.skin.take(self.heard);
    }

    /// Tells whether the game tells its animation about its weapon at a new place. It only does that for a bot if one of its weapons is there (0x14107f2b0).
    fn hears(&self) -> bool {
        self.wits.is_none() || self.arms.count_weapons() > 0
    }

    /// Tells the same for a new profile, where the weapons of its abilities count too (0x14107f9b0 and 0x141040b40).
    pub(super) fn hears_load(&self) -> bool {
        self.hears() || self.arms.has_guns()
    }

    /// Returns the name of the model of the weapon in its hands, or that of the last one at its place, if the game has made what holds the weapons.
    fn held_look(&self) -> Option<&'a str> {
        *self.looks.get(self.arms.held())?
    }

    /// Learns the names of the models of its weapons with the profiles of these. A place without a weapon keeps its last one (0x14107fef0 and 0x14107f9b0),
    /// which is empty at first (0x140d26ab0).
    pub(super) fn learn_looks(&mut self) {
        let member = self.member;
        for (own, next) in self.looks.iter_mut().zip(&member.looks) {
            *own = Some(next.as_deref().or(*own).unwrap_or_default());
        }
    }

    /// Gets what holds its weapons, which loads these (offset 4176 of the Blueprint `FPSCharacter` and 0x141080050). The animation of a bot does not hear of
    /// that, because the character only remembers it after that (offset 4390), but it does as an ability gets a weapon (0x141040b40).
    pub(super) fn arm_up(&mut self) {
        self.learn_looks();
        if self.wits.is_none() || self.arms.has_guns() {
            self.hear();
        }
    }

    /// Gets the model of the bot that it is now. One with another mesh has its first pose at once, as in a frame without a length (0x142b90af0). With the
    /// same one, everything goes on (0x142b9a920). The frame around its first pose depends on whether nobody can see it at that moment. If its animations are
    /// of the class that it had before, that pose comes before its mesh gets the place and the size of the new model (0x142b98e10). Its weapons may have been
    /// loaded with its profile, so that its animation hears of the one in its hands.
    pub fn dress(&mut self, is_hidden: bool, hears: bool) {
        let member = self.member;
        let model = member.look().filter(|model| model.mesh.is_some());
        let before = model
            .filter(|model| self.skin.keeps_class(model))
            .map(|model| self.last_spot(model));
        self.skin.embody(self.model_scale());
        self.worn = model.or(self.worn);
        self.corpse = member.corpse.unwrap_or(self.corpse);
        let look = self.held_look();
        if hears {
            self.heard = look;
        }
        let is_new = self.skin.dress(member.look(), [look, self.heard], hears);
        if let Some(model) = model.filter(|_| is_new) {
            let gait = self.gait(0.0);
            self.skin.dance(&gait, true);
            let spot = before.unwrap_or_else(|| self.spot(model));
            self.skin.measure(model, &spot, is_hidden);
        }
    }

    /// Lets its animation go on after it has moved, in a frame of this length that ends now, and tells whether its bones have moved. They only do if
    /// the game has drawn the model a short time ago (0x142bc6630).
    pub(super) fn dance(&mut self, time: f64, now: f64) -> bool {
        let gait = self.gait(time);
        let is_fresh = self.skin.is_fresh(now);
        self.skin.dance(&gait, is_fresh)
    }

    /// Notices at the start of its own step what its next pose needs (0x141062590), and sets the timer of that anew. The game does that for all characters
    /// that show a model, also while this one has no animation, but not while nobody can see or touch them (offsets 5156 to 5281 of the Blueprint
    /// `FPSCharacter`). Here, only characters take what a pose needs that can get one.
    fn notice(&mut self, [time, now]: [f64; 2], stage: &Stage) {
        let Some(lift) = self.member.lift.filter(|_| !self.figure.is_hidden()) else {
            return;
        };
        Clock::Looks
            .list(0, &self.ledger)
            .set(0, now + SIMULATION.arena_skins.looks);
        if !self.dances {
            return;
        }
        let place = self.lifted(self.worn().map_or(lift, |model| model.lift));
        let figure = &self.figure;
        let [yaw, pitch, _] = figure.camera();
        let look = Look {
            place,
            middle: figure.middle(),
            velocity: figure.speed(),
            up: figure.turn().apply(Point::new(0.0, 0.0, 1.0)),
            front: figure.mind.front(),
            camera: [yaw, pitch],
            time,
        };
        (stage.rules.noticing)(&mut self.skin.habit, &look, &|from, to| {
            stage.walls.meets(from, to)
        });
    }

    /// Returns the frame by which the renderer finds out whether the model is in the picture. A hidden mesh never is.
    fn frame(&self) -> Option<Frame> {
        let model = self
            .worn()
            .filter(|model| !model.is_unknown && !self.hides_mesh())?;
        self.skin.frame(&self.spot(model))
    }
}

/// What a camera sees.
#[derive(Debug, Clone, Copy)]
struct Sight {
    /// Where it is.
    place: Point,
    /// Which way it looks.
    ahead: Point,
    /// The directions out of the four sides of what it sees.
    sides: [Point; 4],
}

impl Sight {
    /// Tells whether it sees a part of both the box and the ball around something. What it sees begins a little ahead of it and never ends
    /// (0x141ee1450, 0x142be1ac0, 0x142be1800 and 0x142be00b0).
    fn shows(&self, frame: &Frame) -> bool {
        let away = frame.middle - self.place;
        let reaches = |out: Point, gap: f64| {
            let reach = Point::from(out.axes().map(f64::abs)).dot(frame.half);
            away.dot(out) + gap <= reach.min(frame.radius)
        };
        self.sides.iter().all(|out| reaches(*out, 0.0))
            && reaches(self.ahead * -1.0, SIMULATION.arena_skins.near)
    }
}

impl Arena<'_> {
    /// Returns what the player sees, if there is one.
    fn picture(&self) -> Option<Sight> {
        let player = self.player?;
        let being = &self.all[player];
        let [field, wide] = self.screen;
        let across = (field.to_radians() / 2.0).tangent() * being.arms.zoom(field);
        let high = across / SIMULATION.arena.wide;
        let [yaw, pitch, roll] = being.figure.camera();
        let [ahead, right, up] = Rotation::from_degrees(roll, pitch, yaw).axes();
        let side = ahead * (high * wide);
        let edge = ahead * high;
        Some(Sight {
            place: self.camera(player),
            ahead,
            sides: [
                right - side,
                right * -1.0 - side,
                up - edge,
                up * -1.0 - edge,
            ]
            .map(Point::unit),
        })
    }

    /// Draws the picture of a frame, after which each model knows whether it was in it. Without a player, nobody knows where the camera is, so
    /// that all of them count. What is hidden behind something counts too, because only a graphics card finds that out. Nobody sees his own model,
    /// unless his camera is behind it (`SetCharMesh` of the Blueprint `FPSCharacter`, 0x141071380 and 0x142f069c0).
    pub(super) fn draw(&mut self) {
        let sight = self.picture();
        for index in 0..self.all.len() {
            let being = &self.all[index];
            let is_shown = self.player != Some(index) || being.figure.is_level;
            let is_seen = being.dances
                && is_shown
                && being
                    .frame()
                    .is_some_and(|frame| sight.is_none_or(|sight| sight.shows(&frame)));
            if is_seen {
                self.all[index].skin.drawn = Some(self.time);
            }
        }
    }

    /// Lets a character notice at the start of its own step what its next pose needs.
    pub(super) fn notice_pose(&mut self, index: usize) {
        let beat = self.beat_of(index);
        self.all[index].notice([beat, self.now], &self.stage);
    }

    /// Lets the delays of all animations pass. The game does that after all characters have lived, and before the timers that all share.
    pub(super) fn wait_for_poses(&mut self) {
        let beat = self.stage.beat;
        for being in self.all.iter_mut().filter(|being| !being.is_gone) {
            let scale = being.model_scale();
            being.skin.wait(beat, scale);
        }
    }
}
