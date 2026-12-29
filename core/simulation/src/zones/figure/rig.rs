//! What holds a camera behind a character (docs/porting-followup.md, C-107).

use geometry::space::{Point, Rotation};

/// What holds a camera behind a character. It hangs on the eyes, turns with the body, and only looks once in each frame where the controller
/// does (0x142c992d0 and 0x142c80ee0 in KovaaKs).
#[derive(Debug, Clone, Copy, Default)]
pub struct Rig {
    /// Where the camera is, seen from the eyes and as the body is turned.
    place: Point,
    /// How this is turned against the body.
    hold: Rotation,
    /// How the camera is turned against this.
    twist: Rotation,
    /// Where the controller of a bot looks: to the right, up and to its right side, in degrees.
    pub lead: [f64; 3],
}

/// Returns the turn of something that looks somewhere: to the right, up and to its right side, in degrees.
pub fn turn_of([yaw, pitch, tilt]: [f64; 3]) -> Rotation {
    Rotation::from_degrees(tilt, pitch, yaw)
}

/// Returns where something with a turn looks.
pub fn view_of(turn: Rotation) -> [f64; 3] {
    let [tilt, pitch, yaw] = turn.degrees();
    [yaw, pitch, tilt]
}

impl Rig {
    /// Returns where the camera of a body with a turn is, seen from its eyes.
    pub fn place(&self, body: Rotation) -> Point {
        body.apply(self.place)
    }

    /// Returns where the camera of a body with a turn looks.
    pub fn view(&self, body: Rotation) -> [f64; 3] {
        view_of(body.after(self.hold.after(self.twist)))
    }

    /// Returns how far the camera is turned up against this.
    pub fn pitch(&self) -> f64 {
        let [_, pitch, _] = view_of(self.twist);
        pitch
    }

    /// Lets the camera look somewhere. It stays turned like that against this (0x142b9b950).
    pub fn look(&mut self, body: Rotation, view: [f64; 3]) {
        let hold = body.after(self.hold);
        self.twist = hold.inverse().after(turn_of(view));
    }

    /// Lets the camera look so far up without another turn to the side than that of the body (0x14103a900).
    pub fn raise(&mut self, body: Rotation, pitch: f64) {
        let [yaw, _, _] = self.view(body);
        self.look(body, [yaw, pitch, 0.0]);
    }

    /// Takes where the controller looks and where the camera is now, seen from the eyes.
    pub fn follow(&mut self, body: Rotation, view: [f64; 3], place: Point) {
        let body = body.inverse();
        self.hold = body.after(turn_of(view));
        self.place = body.apply(place);
    }
}
