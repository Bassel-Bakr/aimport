//! Leaps and blinks of a player (docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::super::Run;
use super::super::capsule;
use crate::SIMULATION;
use crate::zones::lean::Lean;
use crate::zones::reels::Reel;
use contracts::scenario::profiles::{Leap, Range};
use geometry::maths::Maths;
use geometry::space::Point;
use physics::obstacles::Capsule;
use physics::walking::moved;
use std::mem;

/// Where the keys led in a frame.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Lead {
    /// How much they led ahead and to the right.
    pub ways: [f64; 2],
    /// On which of these axes both of two opposite keys were held.
    pub opposed: [bool; 2],
    /// Which ways ahead and to the right were then.
    pub front: [[f64; 2]; 2],
    /// How much a whole key accelerated the player.
    pub acceleration: f64,
}

/// The key for a leap or a blink.
#[derive(Debug, Clone, Copy)]
pub(super) struct Press {
    /// Whether it is held.
    pub is_down: bool,
    /// Whether the player has pressed it since the last frame, also if it was held before that.
    pub is_new: bool,
}

/// A blink on its way.
#[derive(Debug, Clone, Copy)]
struct Blink {
    /// Where it began, and where it ends.
    places: [Point; 2],
    /// How the body was turned to the right, up and to its right side as it began, in degrees.
    turn: [f64; 3],
    /// How long it has gone on.
    gone: f32,
}

/// Where a player is in a leap or a blink. A death does not end a blink, which then takes the next life to its end (`MoveComponentTo` at
/// 0x142a19e50, which nothing in `RespawnAtRandomSpawnPoint` stops).
#[derive(Debug)]
pub(super) struct Leaps {
    /// Whether the player waits for the next one.
    is_closed: bool,
    /// The time line after which that is over (`AbilityCooldown`).
    cooldown: Reel,
    /// Whether the key was held in the last frame.
    is_down: bool,
    /// Where the keys led in the last frame.
    pub last: Lead,
    /// The blink, if there is one.
    blink: Option<Blink>,
    /// What they have added to the score since somebody last took it.
    pub bonus: f64,
}

impl Leaps {
    /// Returns those of a player who can use them at once.
    pub fn new() -> Self {
        Self {
            is_closed: false,
            cooldown: Reel::new(1.0),
            is_down: false,
            last: Lead::default(),
            blink: None,
            bonus: 0.0,
        }
    }

    /// Does what the key wants at the start of a frame, in which the player stands on the ground or not and the body still looks along a direction from the last
    /// one, and returns the speed that a leap gives the player when they move (`AB_C_Trainer` 18714). The controller handles the keys
    /// before the player moves (0x142f20220, 0x142f18700, 0x142f20a50 and 0x142bf2720), and the leap comes before the axes of the same
    /// frame (0x142a27dc0 and 0x142a28200), so it goes where these led in the last one.
    pub fn press(
        &mut self,
        leap: &Leap,
        (run, targets): (&mut Run, &[Capsule]),
        (key, stood): (Press, bool),
        front: [f64; 2],
    ) -> Option<Point> {
        let was_down = mem::replace(&mut self.is_down, key.is_down);
        let is_new = key.is_new || (key.is_down && !was_down);
        if !is_new || self.is_closed || (leap.up.is_some() && stood) {
            return None;
        }
        self.is_closed = true;
        self.cooldown.last(leap.pause);
        self.cooldown.play_from_start();
        let Lead {
            ways,
            opposed,
            front: led,
            acceleration,
        } = self.last;
        self.bonus += bonus(leap, ways, opposed);
        let level = run.lean.level();
        let (way, part) = if ways == [0.0; 2] && opposed == [false; 2] {
            (front.map(|part| part * level), level)
        } else {
            let sign = if leap.up.is_some() {
                acceleration.signum()
            } else {
                1.0
            };
            let ([ahead, right], _) = run.lean.pressed(ways.map(|way| way * sign));
            (moved(led[0].map(|part| part * ahead), led[1], right), 1.0)
        };
        self.begin(leap, (run, targets), (way, part), front)
    }

    /// Lets the time line for the next one run for a frame of some seconds, which only ends beyond its length (75085 and 63801).
    pub fn cool(&mut self, beat: f64) {
        let shown = self.cooldown.step(beat);
        self.is_closed &= shown.is_none_or(|shown| shown.ended.is_none());
    }

    /// Begins a leap or a blink along a way (`AB_C_Trainer` 17859 and 25607). A leap is as long whatever that is, but only a part of it is level without
    /// any key if the body leans (18416). With keys, it goes where these accelerated the player (18244 to 18512), so it only leads up if they did not, and the other way with an acceleration
    /// below 0. A blink goes by the keys themselves (26106), ends before the map and the targets of bots, and moves nobody who is already in one of them (26547 and
    /// 26956).
    fn begin(
        &mut self,
        leap: &Leap,
        (run, targets): (&mut Run, &[Capsule]),
        (way, part): ([f64; 2], f64),
        front: [f64; 2],
    ) -> Option<Point> {
        let mut draw = |Range { min, max }: Range| run.dice.span([min, max]);
        let up = leap.up.map(&mut draw);
        let far = draw(leap.way);
        if let Some(up) = up {
            let level = way[0].hypotenuse(way[1]);
            let far = if self.is_pushed(level) {
                far * part / level
            } else {
                0.0
            };
            let [x, y] = moved(run.body.speed, way, far);
            return Some(Point::new(x, y, up));
        }
        let start = run.middle();
        let way = Point::new(way[0] * far, way[1] * far, 0.0);
        let body = capsule(run.traveler.character, start);
        let part = run.traveler.obstacles.free_part(&body, way);
        let far = way.length();
        let ways = targets.iter().filter_map(|target| target.stops(&body, way));
        let part = ways
            .filter(|near| *near < far)
            .fold(part, |part, near| part.min(near / far));
        self.blink = Some(Blink {
            places: [start, start + way * part],
            turn: turn(run, front),
            gone: 0.0,
        });
        None
    }

    /// Tells whether a leap has a level direction, whose way is so long. The one ahead always has one, but keys only if they accelerated the player.
    fn is_pushed(&self, level: f64) -> bool {
        let Lead {
            ways,
            opposed,
            acceleration,
            ..
        } = self.last;
        let has_keys = ways != [0.0; 2] || opposed != [false; 2];
        let pushed = if has_keys {
            level.min(1.0) * acceleration
        } else {
            1.0
        };
        level > 0.0 && pushed * pushed >= SIMULATION.zones_hero.still
    }

    /// Moves the body to where a blink is at the end of a frame, which goes ever slower, by the square root of its time (0x142a1cc8f), and ends once that time is
    /// there, in numbers of 32 bits (0x142a1cbea). That comes after the player has moved, also in the frame in which it begins (0x142a4d1fb). It also turns the
    /// body along the x axis and upright (27011, 0x142a1a002). The controller turns it back to the side in the next frame, but nothing leans it again.
    pub fn travel(&mut self, leap: &Leap, run: &mut Run) {
        let Some(Blink {
            places: [start, end],
            turn,
            gone,
        }) = &mut self.blink
        else {
            return;
        };
        let time = leap.time as f32;
        *gone += run.beat as f32;
        let is_over = *gone >= time;
        let part = if is_over {
            1.0
        } else {
            f64::from((*gone / time).sqrt())
        };
        let place = *start + (*end - *start) * part;
        let [yaw, up, aside] = turn.map(|angle| angle * (1.0 - part));
        run.body.place = [place.x, place.y];
        run.climb.height = place.z - run.base;
        run.lean = Lean::turned([up, aside]);
        run.stay();
        let (y, x) = yaw.to_radians().sine_cosine();
        let axis = run.lean.up([x, y]);
        if let Some(feet) = &mut run.feet {
            feet.lean(axis);
            feet.face([x, y]);
        }
        if is_over {
            self.blink = None;
        }
    }
}

/// Returns how a body that looks along a direction on the map is turned to the right of the x axis, up and to its right side, in degrees.
pub(super) fn turn(run: &Run, [x, y]: [f64; 2]) -> [f64; 3] {
    let [up, aside] = run.lean.angles();
    [y.arctangent_over(x).to_degrees(), up, aside]
}

/// Returns what a leap or a blink adds to the score with keys that lead ahead and to the right (`AB_C_Trainer` 19058 to 19745 and 21000 to
/// 21683). Those to the sides and those ahead or back count both, also if they are opposite, and none count like those ahead.
fn bonus(leap: &Leap, ways: [f64; 2], opposed: [bool; 2]) -> f64 {
    let [along, sides] = [0, 1].map(|axis| ways[axis] != 0.0 || opposed[axis]);
    let parts = [sides, along || !sides];
    let bonuses = parts.into_iter().zip(leap.bonuses);
    bonuses
        .filter(|(counts, _)| *counts)
        .map(|(_, bonus)| bonus)
        .sum()
}
