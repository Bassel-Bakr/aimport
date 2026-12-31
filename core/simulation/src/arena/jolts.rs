//! What turns the view of a player besides his mouse and his recoil: hits (0x141070350, 0x14106b720 and 0x14108c400 in KovaaKs) and his
//! landings (0x14106fd70, 0x14108e530 and the timeline `CameraViewBob` of the Blueprint `FPSCharacter` there).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::arms::Jab;
use super::health::single;
use crate::SIMULATION;
use geometry::maths::Maths;

/// How the view of a player goes down and up again when he lands.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Sway {
    /// How long that takes, or 0 if nothing happens.
    pub time: f64,
    /// How far his view turns up meanwhile, in degrees.
    pub angle: f64,
    /// How far his eyes go up.
    pub lift: f64,
    /// Whether his shots follow his view.
    pub moves_shots: bool,
}

/// In which direction a hit turns a view.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Phase {
    /// In none any more.
    #[default]
    Over,
    /// Up.
    Up,
    /// Back again.
    Back,
}

/// What turns the view of a player.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Jolts {
    /// The last hit that did.
    jab: Jab,
    /// What that does now.
    phase: Phase,
    /// How long it does that.
    left: f64,
    /// How far it has turned the view up, and how far back. Both begin anew with the next hit.
    turned: [f64; 2],
    /// Which part of the way of a landing is over, if there is one.
    at: Option<f64>,
    /// Which part of its turn the view has now.
    share: f64,
}

/// Returns a part of a whole, or nothing if there is no whole (0x142d31d90).
fn share(part: f64, whole: f64) -> f64 {
    if whole == 0.0 { 0.0 } else { part / whole }
}

/// Returns the value of a curve through some points at a time. Each has a time, a value, and the slopes before and after it (0x142bdadc0
/// and 0x142bdb4d0).
fn curve(points: &[[f64; 4]], at: f64) -> f64 {
    let mut pairs = points.windows(2);
    let Some([from, to]) = pairs.find(|pair| at < pair[1][0]) else {
        return points.last().map_or(0.0, |[_, value, ..]| *value);
    };
    let ([start, first, _, out], [end, last, into, _]) = (from, to);
    let (time, part) = (end - start, (at - start) / (end - start));
    let (near, far) = (first + time * out / 3.0, last - time * into / 3.0);
    let left = 1.0 - part;
    first * left.whole_power(3)
        + 3.0 * near * left.whole_power(2) * part
        + 3.0 * far * left * part.whole_power(2)
        + last * part.whole_power(3)
}

impl Jolts {
    /// Begins to turn the view up because of a hit (0x141070350).
    pub fn punch(&mut self, jab: Jab) {
        let [up, _] = jab.times;
        (self.jab, self.phase, self.left) = (jab, Phase::Up, up);
        self.turned = [0.0; 2];
    }

    /// Lets a landing begin to sway the view, unless one already does, and tells whether it does that (0x14106fd70 and the offsets 4852 to 5052 of the
    /// Blueprint `FPSCharacter`).
    pub fn begin_to_sway(&mut self, sway: &Sway) -> bool {
        let begins = self.at.is_none() && sway.time > 0.0;
        if begins {
            self.at = Some(0.0);
        }
        begins
    }

    /// Tells whether a landing sways the view.
    pub fn sways(&self) -> bool {
        self.at.is_some()
    }

    /// Lets a landing sway the view for a frame, and returns how far up (0x143051a80 and the offsets 3276 to 3880 of the Blueprint `FPSCharacter`).
    pub fn sway(&mut self, time: f64, sway: &Sway) -> f64 {
        let last = self.share;
        if let Some(at) = self.at {
            let at = single(single(single(1.0 / single(sway.time)) * time) + at);
            let is_over = at > 1.0;
            self.share = if is_over {
                0.0
            } else {
                curve(&SIMULATION.arena_jolts.sway, at)
            };
            self.at = (!is_over).then_some(at);
        }
        (self.share - last) * sway.angle
    }

    /// Lets a hit turn the view for a frame, and returns how far up (0x14106b720).
    pub fn flinch(&mut self, time: f64) -> f64 {
        let Jab {
            angle,
            times: [up, back],
            ..
        } = self.jab;
        self.left = single(single(self.left) - time);
        let [risen, sunk] = &mut self.turned;
        let before = *risen + *sunk;
        match self.phase {
            Phase::Over => return 0.0,
            Phase::Up if self.left <= 0.0 => {
                (self.phase, self.left) = (Phase::Back, back);
                *risen = angle;
            }
            Phase::Back if self.left <= 0.0 => {
                self.phase = Phase::Over;
                return -angle - *sunk;
            }
            Phase::Up => *risen += share(time, up) * angle,
            Phase::Back if *sunk + angle > 0.0 => *sunk -= share(time, back) * angle,
            Phase::Back => {}
        }
        *risen + *sunk - before
    }

    /// Returns how far up the shots of the player go from where he looks (0x14108c400 and 0x14108e530).
    pub fn lean(&self, sway: &Sway) -> f64 {
        let punch = if self.jab.is_shown_only && self.phase != Phase::Over {
            self.turned.iter().sum()
        } else {
            0.0
        };
        let sway = if sway.moves_shots {
            0.0
        } else {
            self.share * sway.angle
        };
        -punch - sway
    }

    /// Returns how far his eyes are above their place.
    pub fn lift(&self, sway: &Sway) -> f64 {
        self.share * sway.lift
    }
}
