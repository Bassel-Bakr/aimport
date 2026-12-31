//! How the shots of the player turn the view, and how it goes back (`AB_C_Trainer`, docs/app.md).
//!
//! All angles are in degrees, first to the right and then up.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::SIMULATION;
use crate::stage::firearms::{Kick, Path, Recoil};
use crate::zones::reels::Reel;
use logic::beats::Delay;
use physics::heights::dice::Dice;

/// What the recoil has done to the view.
#[derive(Debug, Clone)]
pub(super) struct Shake {
    /// The number of the point that it has reached (`CurrentRecoilPosition`).
    point: i32,
    /// Whether it goes through the points that come again and again (`RecoilLooping`).
    is_looping: bool,
    /// How far the last shot turns the view.
    kick: [f64; 2],
    /// The time line for that (`AddRecoil_TL`).
    rise: Reel,
    /// The time line for the way back (`ResetRecoil_TL`).
    fall: Reel,
    /// Whether each of the two has run in this frame.
    have_run: [bool; 2],
    /// How far the present time line has turned the view so far (`TempAddedPitch`, `TempAddedYaw`).
    done: [f64; 2],
    /// How far the view has to go back (`AddedPitch&Yaw`).
    debt: [f64; 2],
    /// How far off the view bullets fly, if they follow the recoil (`AddedPitch&YawAbsolute`).
    lead: [f64; 2],
    /// The way back that began last (`TempAddedPitch&Yaw`), and the number of the point there.
    back: ([f64; 2], i32),
    /// How far the mouse has pulled up during that (`TempRecoilResetPitchOffset`).
    pulled: f64,
    /// What the way back waits for.
    next: Delay,
    /// How far the view still has to turn in the next frame.
    turn: [f64; 2],
}

impl Shake {
    /// Begins without any.
    pub(super) fn new(recoil: &Recoil) -> Self {
        let mut shake = Self {
            point: 0,
            is_looping: false,
            kick: [0.0; 2],
            rise: Reel::new(1.0),
            fall: Reel::new(1.0),
            have_run: [false; 2],
            done: [0.0; 2],
            debt: [0.0; 2],
            lead: [0.0; 2],
            back: ([0.0; 2], 0),
            pulled: 0.0,
            next: Delay::default(),
            turn: [0.0; 2],
        };
        shake.take(recoil);
        shake
    }

    /// Forgets all that has been, but not what it has done to the view (77603).
    pub(super) fn forget(&mut self) {
        self.rise.stop();
        self.fall.stop();
        self.point = 0;
        self.debt = [0.0; 2];
        self.lead = [0.0; 2];
        self.back.0 = [0.0; 2];
    }

    /// Comes from another weapon from now on (`Override Weapon` 2493 to 3204).
    pub(super) fn take(&mut self, recoil: &Recoil) {
        self.forget();
        self.rise.run_at(recoil.rate);
        self.fall.run_at(recoil.back.map_or(0.0, |back| back.rate));
    }

    /// Turns the view because of a shot (11244, 76691). The number of the point goes up before that, if it goes by points.
    pub(super) fn kick(&mut self, recoil: &Recoil, stance: [usize; 2], dice: &mut Dice) {
        let scale = recoil.scales[stance[0]][stance[1]];
        let kick = match &recoil.kick {
            Kick::Random(ranges) => {
                let up = dice.span(ranges[1]);
                [dice.span(ranges[0]), up]
            }
            Kick::Path(path) => self.leap(path),
        };
        self.kick = kick.map(|part| part * scale);
        self.fall.stop();
        self.pulled = 0.0;
        self.done = [0.0; 2];
        self.rise.play_from_start();
        self.lift(recoil.ease.first());
    }

    /// Turns the view until a part of the way of the last shot is over (39926). The time line for that sends an update as it begins, and then one in each frame (0x143073010).
    fn lift(&mut self, part: f64) {
        let way = self.go(self.kick, part);
        for (axis, way) in way.into_iter().enumerate() {
            self.turn[axis] += way;
            self.debt[axis] += way;
            self.lead[axis] += way;
        }
    }

    /// Turns the view back until a part of the way for that is over (27181), of which the time line shows a share. That sends an update as it begins too.
    fn sink(&mut self, part: f64, share: f64) {
        for (axis, way) in self.go(self.back.0, part).into_iter().enumerate() {
            self.turn[axis] -= way;
            self.debt[axis] -= way;
            self.lead[axis] *= 1.0 - part;
        }
        let point = self.back.1 as f32;
        self.point = (share as f32 * -point + point).trunc() as i32;
    }

    /// Counts a bullet, which goes to the next point.
    pub(super) fn count(&mut self) {
        self.point += 1;
    }

    /// Returns the way to the present point from the one before it (`GetRecoilYawAndPitchStrenght` 722 to 2649).
    fn leap(&mut self, path: &Path) -> [f64; 2] {
        let points = &path.points;
        if points.len() <= 1 {
            return [0.0; 2];
        }
        let place = |point: i32| {
            let point = usize::try_from(point)
                .ok()
                .and_then(|point| points.get(point));
            point.copied().unwrap_or_default()
        };
        let goes_on = if self.is_looping {
            self.point < path.ring[1]
        } else {
            usize::try_from(self.point).is_ok_and(|point| point < points.len())
        };
        if goes_on && self.point == 0 {
            return place(0);
        }
        if !goes_on {
            self.is_looping = true;
            self.point = path.ring[0] - 1;
        }
        let [old, new] = [self.point - 1, self.point].map(place);
        [new[0] - old[0], new[1] - old[1]]
    }

    /// Hears that the key has been let go (37596).
    pub(super) fn let_go(&mut self, goes_back: bool) {
        self.is_looping = false;
        if !goes_back {
            self.point = 0;
            self.debt = [0.0; 2];
            self.lead = [0.0; 2];
        }
    }

    /// Hears how far the mouse has turned the view (`On Yaw Added` 77859, `On Pitch Added` 78080). A very small rest to the side is gone at once
    /// (0x1412946a1).
    pub(super) fn heed(&mut self, [right, up]: [f64; 2], frame: f64) {
        let numbers = &SIMULATION.session_hands;
        if right != 0.0 {
            let is_small = self.debt[0].abs() < numbers.settled;
            let part = if is_small {
                1.0
            } else {
                (numbers.yields * frame).min(1.0)
            };
            self.debt[0] -= self.debt[0] * part;
        }
        if up < 0.0 {
            self.debt[1] = (self.debt[1] + up).max(0.0);
        }
        if up > 0.0 && self.fall.runs() {
            self.pulled += up;
            if self.pulled >= self.back.0[1].abs() * numbers.against {
                self.forget();
                self.pulled = 0.0;
            }
        }
    }

    /// Begins a frame.
    pub(super) fn begin(&mut self) {
        self.have_run = [false; 2];
    }

    /// Lets the way back wait for a frame, and begin if it is time for that (16242, 76861).
    pub(super) fn wait(&mut self, recoil: &Recoil, frame: f64) {
        if self.next.pass(frame)
            && let Some(back) = recoil.back
            && !self.rise.runs()
        {
            self.back = (self.debt, self.point);
            self.done = [0.0; 2];
            self.fall.play_from_start();
            self.sink(back.ease.first(), 0.0);
        }
    }

    /// Lets the time lines run that have not run in this frame (39926, 41184, 27181).
    pub(super) fn step(&mut self, recoil: &Recoil, frame: f64) {
        if !self.have_run[0]
            && let Some(shown) = self.rise.step(frame)
        {
            self.have_run[0] = true;
            self.lift(recoil.ease.part(shown.share));
            if shown.ended.is_some() {
                self.next
                    .begin_anew(recoil.back.map_or(0.0, |back| back.pause));
            }
        }
        let Some(back) = recoil.back.filter(|_| !self.have_run[1]) else {
            return;
        };
        if let Some(shown) = self.fall.step(frame) {
            self.have_run[1] = true;
            self.sink(back.ease.part(shown.share), shown.share);
        }
    }

    /// Goes on until a part of a whole way, and returns how far that is.
    fn go(&mut self, whole: [f64; 2], part: f64) -> [f64; 2] {
        let done = whole.map(|way| way * part);
        let way = [done[0] - self.done[0], done[1] - self.done[1]];
        self.done = done;
        way
    }

    /// Returns how far the view turns now.
    pub(super) fn turn(&mut self) -> [f64; 2] {
        std::mem::take(&mut self.turn)
    }

    /// Returns how far off the view bullets fly, if they follow the recoil.
    pub(super) fn lead(&self) -> [f64; 2] {
        self.lead
    }
}

#[cfg(test)]
mod tests;
