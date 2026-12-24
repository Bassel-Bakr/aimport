//! A jetpack that starts and stops by its own times, and minds the floor and the ceiling.

use std::mem;

use crate::distances::{FRAME, draw};
use crate::heights::dice::Dice;
use crate::model::profiles::Range;

/// When a jetpack starts and stops, and what it does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Jet {
    /// Time until it may start.
    pub interval: Range,
    /// Time until it may stop.
    pub duration: Range,
    /// Chance to start after each time.
    pub starts: f64,
    /// Chance to stop after each time.
    pub stops: f64,
    /// Its acceleration, of which each start draws one.
    pub force: Range,
    /// Time after each start until that is there in full. It grows evenly.
    pub ramp: f64,
    /// Highest speed up while it is on, whatever led to it.
    pub speed: f64,
    /// How much of the speed of a fall it takes away in each second.
    pub braking: f64,
    /// How close the floor has to be so that it starts at once, and the ceiling so that it stops.
    pub clearances: [f64; 2],
    /// The jump at each start, if there is one.
    pub jump: Option<Hop>,
}

/// A jump that comes with the start of a jetpack.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hop {
    /// Its speed.
    pub speed: f64,
    /// Room above the bot that it needs.
    pub room: f64,
}

/// Whether a jetpack is on. It has a timer for each, and the one for the next stop also goes on after the
/// ceiling has stopped it.
#[derive(Debug)]
pub struct Burner {
    /// Its full acceleration since its last start, if it is on.
    force: Option<f64>,
    /// When it has that.
    full: f64,
    /// When it tries to start.
    start: f64,
    /// When it tries to stop.
    stop: f64,
    /// Whether it has just started.
    is_new: bool,
}

impl Burner {
    /// Returns a jetpack that is off and waits for its first start.
    pub fn new(jet: &Jet, now: f64, dice: &mut Dice) -> Self {
        Self {
            force: None,
            full: now,
            start: now + draw(jet.interval, dice),
            stop: f64::INFINITY,
            is_new: false,
        }
    }

    /// Returns the speed up of a bot after a frame with its jetpack, before gravity changes it. The bot has
    /// some room below and above it.
    pub fn step(
        &mut self,
        jet: &Jet,
        [below, above]: [f64; 2],
        speed: f64,
        now: f64,
        dice: &mut Dice,
    ) -> f64 {
        self.switch(jet, now, dice);
        let [floor, ceiling] = jet.clearances;
        if self.force.is_none() && below < floor {
            self.turn_on(jet, now, dice);
        } else if self.force.is_some() && above < ceiling {
            self.turn_off(jet, now, dice);
        }
        let is_new = mem::take(&mut self.is_new);
        let hop = jet.jump.filter(|hop| is_new && above >= hop.room);
        let speed = hop.map_or(speed, |hop| hop.speed);
        let Some(force) = self.force else {
            return speed;
        };
        let missing = ((self.full - now) / jet.ramp.max(FRAME)).clamp(0.0, 1.0);
        let force = force * (1.0 - missing);
        let kept = 1.0 - (jet.braking * FRAME).min(1.0);
        let braked = if speed < 0.0 { speed * kept } else { speed };
        (braked + force * FRAME).min(jet.speed)
    }

    /// Does what the timers want if they are over.
    fn switch(&mut self, jet: &Jet, now: f64, dice: &mut Dice) {
        if now >= self.stop {
            self.stop = now + draw(jet.duration, dice).max(FRAME);
            if dice.roll() < jet.stops {
                self.stop = f64::INFINITY;
                self.turn_off(jet, now, dice);
            }
        }
        if now >= self.start {
            self.start = now + draw(jet.interval, dice).max(FRAME);
            if dice.roll() < jet.starts {
                self.turn_on(jet, now, dice);
            }
        }
    }

    /// Starts it.
    fn turn_on(&mut self, jet: &Jet, now: f64, dice: &mut Dice) {
        self.is_new = true;
        self.force = Some(draw(jet.force, dice));
        self.full = now + jet.ramp;
        self.start = f64::INFINITY;
        self.stop = now + draw(jet.duration, dice).max(FRAME);
    }

    /// Stops it. It waits for its next start from now on.
    fn turn_off(&mut self, jet: &Jet, now: f64, dice: &mut Dice) {
        self.force = None;
        self.start = now + draw(jet.interval, dice).max(FRAME);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns a jetpack that is on and off for a second each, with a force of 1200 cm/s².
    fn jet() -> Jet {
        let second = Range::new(1.0, 1.0);
        Jet {
            interval: second,
            duration: second,
            starts: 1.0,
            stops: 1.0,
            force: Range::new(1200.0, 1200.0),
            ramp: 0.0,
            speed: 1000.0,
            braking: 0.0,
            clearances: [0.0; 2],
            jump: None,
        }
    }

    /// Returns how much a jetpack changes the speed of a bot in each half second, always with the same room
    /// below and above and without gravity. The bot falls with 600 cm/s before each frame.
    fn gains(jet: &Jet, room: [f64; 2]) -> Vec<f64> {
        let mut dice = Dice(1);
        let mut burner = Burner::new(jet, 0.0, &mut dice);
        let mut gain = |now: f64| burner.step(jet, room, -600.0, now, &mut dice) + 600.0;
        let half = (0.5 / FRAME).round() as usize;
        let mut all = (0..6).map(|part| {
            let frames = (part * half + 1)..(part * half + half);
            frames.map(|frame| gain(frame as f64 * FRAME)).sum()
        });
        all.by_ref().collect()
    }

    /// A jetpack waits first, and is then on and off in turns.
    #[test]
    fn jets_are_on_and_off() {
        let is_on: Vec<_> = gains(&jet(), [500.0; 2])
            .iter()
            .map(|it| *it > 300.0)
            .collect();
        assert_eq!(is_on, [false, false, true, true, false, false]);
    }

    /// A floor that is close starts a jetpack at once, and a ceiling stops it.
    #[test]
    fn jets_mind_floors_and_ceilings() {
        let minds = Jet {
            clearances: [200.0, 100.0],
            ..jet()
        };
        assert!(gains(&minds, [150.0, 500.0]).iter().all(|it| *it > 300.0));
        assert!(gains(&minds, [500.0, 50.0]).iter().all(|it| *it < 50.0));
    }

    /// A jetpack that stops close to the floor starts again at once, with another jump.
    #[test]
    fn jets_jump_again_close_to_the_floor() {
        let hop = Hop {
            speed: 700.0,
            room: 0.0,
        };
        let jumps = Jet {
            clearances: [200.0, 0.0],
            force: Range::default(),
            jump: Some(hop),
            ..jet()
        };
        let mut dice = Dice(1);
        let mut burner = Burner::new(&jumps, 0.0, &mut dice);
        let mut speed = |frame: u32| {
            let now = f64::from(frame) * FRAME;
            burner.step(&jumps, [100.0, 500.0], 0.0, now, &mut dice)
        };
        let jumps = (0..200).filter(|frame| speed(*frame) == 700.0).count();
        assert_eq!(jumps, 4);
    }

    /// The force of a jetpack grows evenly after each start.
    #[test]
    fn jets_need_time_for_their_force() {
        let slow = Jet { ramp: 0.5, ..jet() };
        let [quick, slow] = [jet(), slow].map(|jet| gains(&jet, [500.0; 2]));
        assert!((slow[2] / quick[2] - 0.5).abs() < 0.05, "{slow:?}");
        assert!((slow[3] / quick[3] - 1.0).abs() < 0.03, "{slow:?}");
    }

    /// A jetpack brakes a fall, never makes a bot faster than it allows, and jumps when it starts.
    #[test]
    fn jets_brake_limit_and_jump() {
        let on = Jet {
            interval: Range::default(),
            ..jet()
        };
        let after = |jet: &Jet, speed: f64| {
            let mut dice = Dice(1);
            let mut burner = Burner::new(jet, 0.0, &mut dice);
            burner.step(jet, [500.0; 2], speed, 0.0, &mut dice)
        };
        let gain = 1200.0 * FRAME;
        assert!((after(&on, -600.0) - (gain - 600.0)).abs() < 1e-9);
        assert_eq!(after(&on, 5000.0), 1000.0);
        let brakes = Jet { braking: 6.0, ..on };
        let braked = -600.0 * (1.0 - 6.0 * FRAME) + gain;
        assert!((after(&brakes, -600.0) - braked).abs() < 1e-9);
        for (room, expected) in [(400.0, 700.0 + gain), (600.0, gain - 600.0)] {
            let hop = Hop { speed: 700.0, room };
            let jumps = Jet {
                jump: Some(hop),
                ..on
            };
            assert!((after(&jumps, -600.0) - expected).abs() < 1e-9);
        }
    }
}
