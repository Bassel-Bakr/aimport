//! How the shapes of the body of a character and the bodies on the bones of its model move for the physics, each for itself (docs/porting-followup.md,
//! "Its speed").

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::bodies::Part;
use crate::zones::crowd::Blocker;
use crate::zones::figure::motion::Motion;
use geometry::space::{Point, Rotation};
use physics::obstacles::Capsule;

/// Where the body of a character is and how it is turned.
pub type Pose = (Point, Rotation);

/// A shape of a body. It hangs right above or below the middle of its character.
#[derive(Debug, Clone, Copy, Default)]
pub struct Lump {
    /// How far above the middle of its character it is, in the size that this one has now.
    pub lift: f64,
    /// Where the middle of its body is, seen from its place on a character that looks along the x axis.
    pub core: Point,
    /// How it moves.
    motion: Motion,
}

impl Lump {
    /// Returns where it is on a character with a pose.
    fn place(&self, (middle, turn): Pose) -> Point {
        let [_, _, up] = turn.axes();
        middle + up * self.lift
    }

    /// Returns where the middle of its body is on a character with a pose, which is what the physics moves (0x142e72380).
    fn middle(&self, pose: Pose) -> Point {
        let (_, turn) = pose;
        self.place(pose) + turn.apply(self.core)
    }

    /// Is put with its character to a pose of that.
    pub fn jump(&mut self, pose: Pose) {
        let (_, turn) = pose;
        self.motion.jump(self.middle(pose), turn);
    }

    /// Lets the physics move it with its character in a frame of the game with a length.
    pub fn step(&mut self, pose: Pose, frame: f64) {
        let (_, turn) = pose;
        self.motion.step(self.middle(pose), turn, frame);
    }

    /// Returns its body with what the physics has found out about it. One with flat sides only has its place here.
    pub fn body(&self, part: &Part, pose: Pose) -> Blocker {
        let place = self.place(pose);
        let capsule = part
            .capsule()
            .unwrap_or_else(|| Capsule::upright(place, [0.0; 2]));
        self.motion.felt(Blocker::from(capsule).around(place))
    }
}

/// Where a body on a bone is.
#[derive(Debug, Clone, Copy)]
pub struct Hook {
    /// The place of the bone.
    pub bone: Point,
    /// The middle of the body.
    pub middle: Point,
    /// How the bone is turned.
    pub turn: Rotation,
}

/// How a body on a bone moves.
#[derive(Debug, Clone, Copy, Default)]
pub struct Sway {
    /// Where it is now, if it is anywhere.
    hook: Option<Hook>,
    /// How it moves, once it has been somewhere.
    motion: Option<Motion>,
}

impl Sway {
    /// Is not there any more, or not yet. What it did before counts for nothing after that.
    pub fn vanish(&mut self) {
        *self = Self::default();
    }

    /// Tells whether it is somewhere.
    pub fn is_there(&self) -> bool {
        self.hook.is_some()
    }

    /// Is somewhere now.
    pub fn hang(&mut self, hook: Hook) {
        self.hook = Some(hook);
    }

    /// Is put with its character from the pose of that in which it hung last to another one.
    pub fn jump(&mut self, (last, own): Pose, (middle, turn): Pose) {
        let Some(hook) = self.hook else { return };
        let way = turn.after(own.inverse());
        let place = middle + way.apply(hook.middle - last);
        self.motion
            .get_or_insert_default()
            .jump(place, way.after(hook.turn));
    }

    /// Lets the physics move it to where it is now in a frame of the game with a length.
    pub fn step(&mut self, frame: f64) {
        let Some(Hook { middle, turn, .. }) = self.hook else {
            return;
        };
        self.motion
            .get_or_insert_with(|| Motion::new(middle, turn))
            .step(middle, turn, frame);
    }

    /// Returns its body for others, if it is there. Because a hit on it knows its bone, only what the physics has found out about it counts, and not the
    /// speed of its character (0x142b03580 and 0x142af9ee0).
    pub fn body(&self, capsule: Capsule) -> Option<Blocker> {
        let body = Blocker::from(capsule).around(self.hook?.bone);
        Some(self.motion.map_or(body, |motion| motion.felt(body)))
    }
}
