//! A recording that moves a player instead of the player's own keys, timer by timer as in the game (`StartPossession` in `AB_C_Trainer`, docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::takes::{LISTS, List, Take, Takes};
use crate::SIMULATION;
use crate::stage::alarms::{REINS, end};
use contracts::scenario::profiles::{Half, Step, Whims};
use geometry::space::Point;
use logic::beats::{Delay, Timer, Watch};
use physics::heights::dice::Dice;
use physics::obstacles::{Capsule, Obstacles};

/// The timers of a recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bell {
    /// It takes the direction of the step and the turn of the body (`UpdateNextMovementPosition`).
    Look,
    /// It turns the step away from what is near (`EnvironmentCheck`).
    Turn,
    /// It looks for what is near (`CheckWallDistance`).
    Feel,
    /// It decides whether the player stops (`IdleATimer`).
    Stop,
    /// It decides whether the player jumps (`JumpATimer`).
    Jump,
}

impl Bell {
    /// All of them, in the order in which they are set at first.
    const ALL: [Self; REINS] = [Self::Look, Self::Turn, Self::Feel, Self::Stop, Self::Jump];
}

/// A player whom a recording moves, and what is around.
pub(super) struct Around<'a> {
    /// The middle of the body.
    pub place: Point,
    /// The directions ahead of the body, to its right and from its feet to its head.
    pub axes: [Point; 3],
    /// What is solid.
    pub obstacles: &'a Obstacles,
    /// The targets of all bots, which are like walls here (channel `Camera`).
    pub targets: &'a [Capsule],
}

impl Around<'_> {
    /// Tells whether anything is on the line from the middle of the body to a mark in a direction (`CheckWallDistance` 60093 to 61877). The game compares the
    /// distance with 300 cm, but its line ends at the mark, which is nearer, because its parent has a quarter of the usual size.
    fn is_near(&self, direction: Point) -> bool {
        let [far, above] = SIMULATION.zones_reins.mark;
        let [_, _, up] = self.axes;
        let way = direction * far + up * above;
        let (length, way) = (way.length(), way.unit());
        let bots = self
            .targets
            .iter()
            .filter_map(|target| target.way(self.place, way));
        self.obstacles
            .way(self.place, way)
            .into_iter()
            .chain(bots)
            .any(|found| found <= length)
    }
}

/// What a recording lets a player do.
pub(super) struct Reins<'a> {
    /// What it says.
    whims: &'a Whims,
    /// Seconds of a frame of the game.
    beat: f64,
    /// Its steps.
    takes: Takes,
    /// Where it is.
    take: Take,
    /// The chance for everything.
    dice: Dice,
    /// The clock of its timers.
    watch: Watch,
    /// These, in the order of [`Bell::ALL`].
    timers: [Timer; Bell::ALL.len()],
    /// How far its step leads ahead and to the right, from -1 to 1, once anything has said that (`NextMovementFB` and `NextMovementLR`).
    step: [Option<f64>; 2],
    /// Whether something was near on the left, on the right and behind when it last looked for that.
    near: [bool; 3],
    /// The level way along which it leads since it last took one (`NextMovementPosition`).
    way: [f64; 2],
    /// The way for the next movement.
    input: [f64; 2],
    /// Whether the player jumps in the next movement.
    jumps: bool,
    /// Whether the player stops (`Is Possession Idle`).
    is_still: bool,
    /// After which that is over.
    rest: Delay,
}

impl<'a> Reins<'a> {
    /// Returns a recording that has not begun yet, in a game with frames of some seconds.
    pub(super) fn new(whims: &'a Whims, seed: u64, beat: f64) -> Self {
        let mut lists: [List; LISTS] = Default::default();
        lists[0] = List {
            steps: whims.steps.clone().into_boxed_slice(),
            times: whims.times,
        };
        Self {
            whims,
            beat,
            takes: Takes {
                lists,
                is_led: false,
                run: whims.run,
            },
            take: Take::default(),
            dice: Dice(seed),
            watch: Watch::default(),
            timers: [Timer::new(); Bell::ALL.len()],
            step: [None; 2],
            near: [false; 3],
            way: [0.0; 2],
            input: [0.0; 2],
            jumps: false,
            is_still: false,
            rest: Delay::default(),
        }
    }

    /// Begins with a run, also with one that somebody begins again. From then on it goes on over all deaths (`StartPossession` 52355 to 52461).
    pub(super) fn start(&mut self, around: &Around) {
        self.is_still = false;
        self.answer(Bell::Look, around);
        self.set(Bell::Turn, self.beat);
        self.answer(Bell::Feel, around);
        if !self.whims.is_empty {
            let step = self.take.draw(&self.takes, None, &mut self.dice);
            self.lead_on(step);
        }
        self.answer(Bell::Stop, around);
        self.answer(Bell::Jump, around);
    }

    /// Returns the way along which it leads in the movement that begins now, whose length counts up to 1, and whether the player jumps then.
    pub(super) fn lead(&mut self) -> ([f64; 2], bool) {
        (
            std::mem::take(&mut self.input),
            std::mem::take(&mut self.jumps),
        )
    }

    /// Tells whether the player stops.
    pub(super) fn is_still(&self) -> bool {
        self.is_still
    }

    /// Ends the movement of a frame: its way counts for the next one, and its delays go on (`ReceiveTick` 52947, 16184 and 14619).
    pub(super) fn tick(&mut self) {
        let frame = self.beat;
        self.input = self.way;
        let [is_over, ..] = self.take.count_down(frame);
        if is_over {
            let step = self.take.go_on(0, &self.takes, None, &mut self.dice);
            self.lead_on(step);
        }
        self.is_still &= !self.rest.pass(frame);
    }

    /// Lets the clock of its timers go on for a frame.
    pub(super) fn pass(&mut self) {
        self.watch.pass(self.beat);
    }

    /// Returns when the timer with a number ends.
    pub(super) fn end(&self, number: usize) -> f64 {
        end(&self.timers[number], self.beat)
    }

    /// Lets the timer with a number ring, and tells whether that goes on by itself.
    pub(super) fn ring(&mut self, number: usize, around: &Around) -> bool {
        self.answer(Bell::ALL[number], around);
        Bell::ALL[number] == Bell::Turn
    }

    /// Sets a timer anew.
    fn set(&mut self, bell: Bell, time: f64) {
        self.timers[bell as usize].set(&self.watch, time);
    }

    /// Does what a timer is for. All but one of them set themselves anew each time, so they lose the rest of a frame (53067, 59998, 62925 and 63160).
    fn answer(&mut self, bell: Bell, around: &Around) {
        let frame = self.beat;
        match bell {
            Bell::Look => {
                self.set(bell, f64::from(frame as f32 * self.whims.frames as f32));
                self.look(around);
            }
            Bell::Turn => {
                let timer = &mut self.timers[bell as usize];
                if let Some((_, count)) = timer.due(&self.watch) {
                    timer.go_on(count);
                }
                self.turn();
            }
            Bell::Feel => {
                self.set(bell, frame);
                let [ahead, right, _] = around.axes;
                self.near = [right * -1.0, right, ahead * -1.0].map(|way| around.is_near(way));
            }
            Bell::Stop => {
                self.set(bell, self.whims.pause);
                if self.dice.chance(self.whims.stops) {
                    self.is_still = true;
                    self.rest
                        .begin_anew(self.dice.span([self.whims.time.min, self.whims.time.max]));
                }
            }
            Bell::Jump => {
                self.set(bell, self.whims.pause);
                self.jumps |= self.dice.chance(self.whims.jumps);
            }
        }
    }

    /// Takes the way along which its step leads as the body is turned now. A step without a direction leads away from the middle of the map (53067 to 54872).
    fn look(&mut self, around: &Around) {
        let [Some(along), Some(aside)] = self.step else {
            return;
        };
        let [ahead, right, _] = around.axes;
        let way = if [along, aside] == [0.0; 2] {
            around.place
        } else {
            ahead * along + right * aside
        };
        self.way = [way.x, way.y];
    }

    /// Turns its step away from what is near: to the right, else to the left, else ahead (`AdjustMovementTDS` 59074).
    fn turn(&mut self) {
        match self.near {
            [true, _, _] => self.step[1] = Some(1.0),
            [_, true, _] => self.step[1] = Some(-1.0),
            [_, _, true] => self.step[0] = Some(1.0),
            _ => {}
        }
    }

    /// Goes on with another step, if there is one.
    fn lead_on(&mut self, step: Option<Step>) {
        if let Some(step) = step {
            self.step = ways(step).map(Some);
        }
    }
}

/// Returns how much a step leads ahead and to the right.
fn ways(step: Step) -> [f64; 2] {
    let part = |half: Option<Half>| match half {
        None => 0.0,
        Some(Half::There) => 1.0,
        Some(Half::Back) => -1.0,
    };
    [part(step.forward), -part(step.sideways)]
}
