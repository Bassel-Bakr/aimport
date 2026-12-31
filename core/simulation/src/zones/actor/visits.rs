//! What the things of a map do to a bot that touches them.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Actor;
use crate::zones::doors::Doors;
use crate::zones::feet::Feet;
use crate::zones::gait::Markers;
use crate::zones::gaze::{Focus, Gaze};
use crate::zones::passing::{Round, Things};
use crate::zones::rides::turned;
use geometry::maths::Maths;
use geometry::space::Point;
use physics::obstacles::Capsule;
use physics::walking::{directions, facing, moved};
use physics::walls::Rule;

impl<R: Rule> Actor<'_, R> {
    /// Returns the body with which it touches the things of a map, with its size now (AB_M_BOT 4045 and 7373 to 7416). That is the only
    /// part of a bot that they notice. The radius and half of the height are those that it has at first.
    pub(crate) fn trunk(&self, [radius, half]: [f64; 2]) -> Capsule {
        let (seen, [wide, tall]) = self.seen();
        let wide = wide / f64::midpoint(1.0, self.aside);
        let above = half - self.hitbox().height / 2.0;
        let axis = self.up();
        Capsule {
            middle: self.run.middle() + seen - self.middle() + axis * (above * tall),
            radius: radius * wide,
            half: half * tall,
            axis,
            turn: None,
            coat: 0.0,
        }
    }

    /// Returns how far the middle of that body is from that of its run, its radius and half of its height, and the direction from its lower end to its
    /// upper one.
    pub(crate) fn outline(&self, body: [f64; 2]) -> (Point, [f64; 2], Point) {
        let trunk = self.trunk(body);
        (
            trunk.middle - self.run.middle(),
            [trunk.radius, trunk.half],
            trunk.axis,
        )
    }

    /// Returns what its directions become if it turns along with the thing that has carried it in this frame.
    pub(super) fn facing_along(&mut self, front: [[f64; 2]; 2]) -> [[f64; 2]; 2] {
        self.carrier
            .take()
            .map_or(front, |places| turned(front, places))
    }

    /// Returns where its controller turns it: to the player or to the place that its behavior tree has named, or else to a point so far behind the end of its way
    /// (0x14337df40, 0x1433bfa70 and 0x1433d3030 in the program of Aimbeast). Without any of these, it stays as it is, which is at first as it appeared, and also if
    /// it would hardly turn.
    pub(super) fn gazing(&self, markers: &Markers) -> [[f64; 2]; 2] {
        let now = self
            .faced
            .or_else(|| self.as_put())
            .unwrap_or_else(|| facing(self.run.area.rotation));
        let is_seen = self.gaze.focus == Focus::Player && !self.is_alone;
        let point = match self.gaze.focus {
            Focus::Place(place) => Some(place),
            Focus::Player if is_seen => Some([self.player.x, self.player.y]),
            Focus::Player | Focus::Nothing => self.goal.beyond(markers),
        };
        let Some(point) = point else { return now };
        let front = directions(point, self.run.body.place);
        let is_still =
            is_near(now[0], front[0], markers.still) && self.looks_along(is_seen, markers);
        if is_still { now } else { front }
    }

    /// Tells whether its body has the angles up and to its side that its controller wants, which are those of the line from its eyes to the player if it sees them, and
    /// else none.
    fn looks_along(&self, is_seen: bool, markers: &Markers) -> bool {
        let way = self.player - self.run.middle();
        let wanted = if is_seen {
            [way.x.hypotenuse(way.y), way.z - markers.eyes]
        } else {
            [1.0, 0.0]
        };
        let [ahead, right, up] = self.run.lean.axes([1.0, 0.0]);
        is_near([ahead.x, ahead.z], wanted, markers.still)
            && is_near([up.z, -right.z], [1.0, 0.0], markers.still)
    }

    /// Lets its behavior tree tell its controller what to look at: the player, or a place ahead of a bot that keeps its turn, which is where its marker
    /// ahead is at that moment (`SetTargetFocus` 744 to 816 and 1232). Without a player, nothing changes (716).
    pub(super) fn look_out(&mut self) {
        let Some(gait) = &self.manner.gait else {
            return;
        };
        let far = gait.markers.way * self.run.lean.level();
        let ahead =
            |[front, _]: [[f64; 2]; 2]| Focus::Place(moved(self.run.body.place, front, far));
        let focus = self.run.view.map_or(Focus::Player, ahead);
        self.gaze.step((!self.is_alone).then_some(focus));
    }

    /// Turns it back at the end of its own step if it keeps the turn of its spawn point (`ReceiveTick` 2458 to 2460). Until then, it is turned to the place that its
    /// controller looks at, which it may already have left behind a bit, or as a teleporter has turned it.
    pub(super) fn turn_back(&mut self) {
        let leaned = self.run.leaned.take();
        let Some(view) = self
            .run
            .view
            .filter(|_| leaned.is_some() || self.manner.gait.is_some())
        else {
            return;
        };
        self.faced = Some(view);
        if let Some(lean) = leaned {
            self.run.lean_back(lean, view[0]);
        }
    }

    /// Goes on to look at what the controller of the same bot looked at in its last life. Neither its death nor its new life changes that (0x143374160,
    /// 0x143373b20).
    pub(crate) fn look_on(&mut self, last: &Self) {
        self.gaze = Gaze::after(last.gaze.focus);
    }

    /// Returns where the middle of the body is with which it moves.
    pub(crate) fn standing(&self) -> Point {
        self.run.middle()
    }

    /// Puts that body somewhere.
    pub(crate) fn set_down(&mut self, place: Point) {
        self.run.put(place);
    }

    /// Begins a round for all that its body came to in its last movement.
    pub(crate) fn pass_by(&mut self, round: &mut Round, things: &Things) {
        self.run.pass_by(round, things);
    }

    /// Goes on with a round until its body comes to a box that takes it away or ends the run, and returns the number of that. If a teleporter has turned the
    /// body, it stays like that until its next movement (`Teleporter` 1150).
    pub(crate) fn notice(&mut self, round: &mut Round, things: &mut Things) -> Option<usize> {
        let end = self.run.notice(round, things);
        if self.run.leaned.is_some() && self.run.feet.is_some() {
            let [x, y] = self.run.front();
            self.faced = Some([[x, y], [-y, x]]);
        }
        end
    }

    /// Leaves all launch pads and teleporters, because nothing touches its body any more (0x142a494b0, 0x142b7a2c0).
    pub(crate) fn leave_all(&mut self, doors: &mut Doors) {
        self.run.leave_all(doors);
    }

    /// Goes on with its life although nothing touches it any more and nothing stops it, because its game has switched off its collision (AB_M_BOT `Respawn Bot At
    /// Location & Initiate` 2658).
    pub(crate) fn come_loose(&mut self, doors: &mut Doors) {
        self.leave_all(doors);
        self.is_solid = false;
        self.run.feet.iter_mut().for_each(Feet::loosen);
    }

    /// Tells whether nothing touches it.
    pub(crate) fn is_loose(&self) -> bool {
        self.run.feet.as_ref().is_some_and(Feet::is_loose)
    }

    /// Lets the launch pad with a number throw it again, if its body touches that.
    pub(crate) fn throw_again(&mut self, number: usize) {
        self.run.throw_again(number);
    }
}

/// Tells whether the angle between two directions has at most this tangent, which is for a small one.
fn is_near([x, y]: [f64; 2], [other_x, other_y]: [f64; 2], tangent: f64) -> bool {
    let along = x * other_x + y * other_y;
    along > 0.0 && (x * other_y - y * other_x).abs() <= tangent * along
}
