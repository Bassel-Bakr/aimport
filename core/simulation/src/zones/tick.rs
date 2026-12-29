//! The own frames of a character that does not move in those of its game (docs/porting-followup.md, C-106).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::SIMULATION;
use geometry::space::Point;

/// Where the own frames of a character have led it.
///
/// Before its first own frame, it is at the origin of the map without a speed (0x141040e70).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Tick {
    /// Time that is not over yet by its own frames.
    left: f64,
    /// Where it was before the last one.
    pub last: Point,
    /// Where it is after that.
    pub now: Point,
    /// Where everybody sees it.
    shown: Point,
    /// Its speed before the last one, and after that.
    speeds: [Point; 2],
}

impl Tick {
    /// Begins at a place, without a speed.
    pub fn new(place: Point) -> Self {
        Self {
            left: 0.0,
            last: place,
            now: place,
            shown: place,
            speeds: [Point::default(); 2],
        }
    }

    /// Goes on from another place with a speed. The time of a frame that has already begun still counts.
    fn go_on(&mut self, place: Point, speed: Point) {
        *self = Self {
            left: self.left,
            speeds: [speed; 2],
            ..Self::new(place)
        };
    }

    /// Goes on somewhere else, after something has carried it along on a way.
    pub fn carry(&mut self, way: Point) {
        let places = [&mut self.last, &mut self.now, &mut self.shown];
        places.into_iter().for_each(|place| *place = *place + way);
    }

    /// Returns how many of its frames with a length are over after another frame of the game. If something else has put it to
    /// another place, it goes on from there with the speed that it has. The game allows only some of them at once, and leaves the rest out.
    pub fn count(&mut self, (place, speed): (Point, Point), beat: f64, frame: f64) -> usize {
        let numbers = &SIMULATION.zones_tick;
        if (place - self.shown).length() > numbers.moved {
            self.go_on(place, speed);
        }
        self.left += beat;
        let whole = ((self.left / frame).ceil() - 1.0).max(0.0);
        self.left -= whole * frame;
        (whole as usize).min(numbers.most)
    }

    /// Begins one of its frames at a place with a speed.
    pub fn begin(&mut self, place: Point, speed: Point) {
        self.last = place;
        self.speeds[0] = speed;
    }

    /// Returns the speed with which its last frame ended, from which the next one goes on. Whatever else has changed its speed since then is lost,
    /// unless it was put somewhere else too (0x141042480).
    pub fn speed(&self) -> Point {
        let [_, now] = self.speeds;
        now
    }

    /// Returns the speed that everybody sees, which is between the last two like its place.
    pub fn shown_speed(&self, frame: f64) -> Point {
        let [last, now] = self.speeds;
        last + (now - last) * (self.left / frame)
    }

    /// Returns where everybody sees it after its frames, the last of which has led it to a place and given it a speed.
    pub fn end(&mut self, (place, speed): (Point, Point), frame: f64) -> Point {
        self.now = place;
        self.speeds[1] = speed;
        self.shown = self.last + (self.now - self.last) * (self.left / frame);
        self.shown
    }
}
