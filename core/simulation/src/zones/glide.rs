//! Targets that fly away from their bodies, one way up or down at a time (docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::reels::Reel;
use crate::SIMULATION;
use geometry::maths::Maths;
use physics::heights::dice::Dice;
use std::f64::consts::FRAC_PI_2;

/// How fast a target goes on its way, if it follows one of the curves of the program of its game.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Curve {
    /// It is none, so the time line of the way never begins, and nothing moves the target (`AB_M_BOT` 8204).
    Unknown,
    /// It stays, and is at the end at once after half of the time.
    Step,
    /// It follows a curve with a form.
    Eased(Form, Side),
}

/// The form of a curve that begins slowly.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Form {
    /// A part of a wave.
    Wave,
    /// A power of the time.
    Power(f64),
    /// A power that has the time as its exponent.
    Growth,
    /// A part of a circle.
    Circle,
}

/// Where a curve is slow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// At its start.
    Start,
    /// At its end.
    End,
    /// At both.
    Both,
}

impl Form {
    /// Returns which part of a way is behind the target after a part of the time, if it begins slowly.
    fn part(self, time: f64) -> f64 {
        let [base, power] = SIMULATION.zones_glide.growth;
        match self {
            Self::Wave => 1.0 - (time * FRAC_PI_2).cosine(),
            Self::Power(power) => time.power(power),
            Self::Growth if time == 0.0 => 0.0,
            Self::Growth => base.power(power * (time - 1.0)),
            Self::Circle => 1.0 - (1.0 - time * time).sqrt(),
        }
    }
}

impl Curve {
    /// Returns which part of a way is behind the target after a part of the time (0x142d32660 in the program of Aimbeast, called by
    /// `VEase`).
    pub(crate) fn part(self, time: f64) -> f64 {
        let (form, side) = match self {
            Self::Unknown => return 0.0,
            Self::Step => {
                let steps = SIMULATION.zones_glide.stairs;
                return ((steps * time).floor() / (steps - 1.0)).min(1.0);
            }
            Self::Eased(form, side) => (form, side),
        };
        let end = |time: f64| 1.0 - form.part(1.0 - time);
        match side {
            Side::Start => form.part(time),
            Side::End => end(time),
            Side::Both if 2.0 * time < 1.0 => form.part(2.0 * time) / 2.0,
            Side::Both => f64::midpoint(end(2.0 * time - 1.0), 1.0),
        }
    }

    /// Returns which part of a way is already behind something as its time line begins, which sends an update at once (0x143073010). That is only more than nothing for a power of 0, which is 1
    /// everywhere. A power below 0 has no number there, so nothing moves before the first step.
    pub(crate) fn first(self) -> f64 {
        Some(self.part(0.0))
            .filter(|part| part.is_finite())
            .unwrap_or_default()
    }
}

/// How the target of a bot flies a way up or down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glider {
    /// Its mean speed on a way, unless it is as fast as the bot.
    pub speed: Option<f64>,
    /// Its shortest way.
    pub shortest: f64,
    /// How fast it is at the start and at the end of a way, as parts of its mean speed.
    pub ends: [f64; 2],
    /// The curve that it follows instead of that, if it does.
    pub curve: Option<Curve>,
    /// Whether it ends each way before it begins another one.
    pub is_whole: bool,
    /// How close a floor and a ceiling have to be to turn it around.
    pub ranges: [f64; 2],
    /// How far it looks for them, as multiples of the sizes of the parts of its body from which it does.
    pub shares: [f64; 2],
    /// Whether these turn it around. If not, it only knows that they are too close.
    pub turns: bool,
}

impl Glider {
    /// Returns which part of a way is behind it after a part of the time for that.
    fn part(&self, time: f64) -> f64 {
        let [first, last] = self.ends;
        let time = time.min(1.0);
        if let Some(curve) = self.curve {
            return curve.part(time);
        }
        let rest = 1.0 - time;
        time * time * (3.0 - 2.0 * time) + time * rest * (first * rest - last * time)
    }
}

/// A way that a target flies.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Leg {
    /// How far it goes up, or down if that is negative.
    way: f64,
    /// Where the target was as it began, seen from its body (`LastFlyLocation`, 7100 in `AB_M_BOT`).
    from: f64,
    /// The time line for that, which never ends if nothing moves the target.
    reel: Reel,
}

/// Where a target is on its ways.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Glide {
    /// How far its last way went up, or down if that is negative.
    last: f64,
    /// Its way now.
    leg: Option<Leg>,
    /// Whether a floor and a ceiling were too close when it last looked for them.
    is_close: [bool; 2],
    /// Whether it has already flown in this frame.
    has_flown: bool,
    /// Whether an event has let it fly in this life (`EnableFly?`, 1802 and 5785 in `AB_M_BOT`). Its ways go on without that, but move nothing.
    can_fly: bool,
}

impl Glide {
    /// Returns that of a bot whose last way went so far up, maybe in an earlier life (`NextFlyDistance`).
    pub fn after(last: f64) -> Self {
        Self {
            last,
            ..Self::default()
        }
    }

    /// Returns how far its last way went up, or down if that is negative.
    pub fn last(&self) -> f64 {
        self.last
    }

    /// Begins a way from a place, unless the target has to end another one first, and returns where that puts it at once, if it does. The bot has a speed.
    pub fn begin(&mut self, glider: &Glider, way: f64, from: f64, speed: f64) -> Option<f64> {
        self.can_fly = true;
        if glider.is_whole && self.leg.is_some() {
            return None;
        }
        let way = if way.abs() > glider.shortest {
            way
        } else if way > 0.0 {
            glider.shortest
        } else {
            -glider.shortest
        };
        self.start(glider, way, from, speed)
    }

    /// Begins a way from a place, and returns where that puts the target at once, if it does.
    fn start(&mut self, glider: &Glider, way: f64, from: f64, speed: f64) -> Option<f64> {
        let mut reel = Reel::new(1.0);
        reel.last(way.abs() / glider.speed.unwrap_or(speed));
        if glider.curve != Some(Curve::Unknown) {
            reel.play_from_start();
        }
        self.last = way;
        self.leg = Some(Leg { way, from, reel });
        let first = glider.curve.map_or(0.0, Curve::first);
        (self.can_fly && first != 0.0).then_some(from + way * first)
    }

    /// Looks up and then down from the target, which is at a place and some way from the floor and from the ceiling. With each of them that is too close, it begins a way of
    /// another length, and turns around if it flies towards one of them. When it looks up, it only knows from the last frame whether the floor is close
    /// (`CheckWallDistance` 76240 and `ForceNextFlyMovement` 74334 in `AB_M_BOT`). Returns where these ways put it at once, if they do.
    pub fn look(
        &mut self,
        glider: &Glider,
        room: [f64; 2],
        (from, speed): (f64, f64),
        dice: &mut Dice,
    ) -> Option<f64> {
        let mut place = None;
        for side in [1, 0] {
            self.is_close[side] = room[side] < glider.ranges[side];
            if self.is_close[side] && glider.turns {
                let turns = self.is_close[usize::from(self.last > 0.0)];
                let factor = dice.span(SIMULATION.zones_glide.renewed);
                let way = if turns { -self.last } else { self.last };
                let begin = place.unwrap_or(from);
                place = self.start(glider, way * factor, begin, speed).or(place);
            }
        }
        place
    }

    /// Tells whether a floor and a ceiling were too close when it last looked for them.
    pub(super) fn close(&self) -> [bool; 2] {
        self.is_close
    }

    /// Begins a frame, in which it has not flown yet.
    pub fn begin_frame(&mut self) {
        self.has_flown = false;
    }

    /// Moves the target for a frame of the game with a length, and returns where its way puts it, whatever else has moved it meanwhile (`AB_M_BOT` 74968, 75348 and 75673). It does so before its
    /// body moves, and in the frame in which a way begins at the end of that.
    pub fn fly(&mut self, glider: &Glider, frame: f64) -> Option<f64> {
        let leg = self.leg.as_mut().filter(|_| !self.has_flown)?;
        let shown = leg.reel.step(frame)?;
        self.has_flown = true;
        let place = leg.from + leg.way * glider.part(shown.share);
        if shown.ended.is_some() {
            self.leg = None;
        }
        self.can_fly.then_some(place)
    }
}

#[cfg(test)]
mod tests;
