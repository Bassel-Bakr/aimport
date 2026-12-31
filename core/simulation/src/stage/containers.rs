//! Blocks of a map that move, hide and vanish during a run (`Container` of Aimbeast).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

#[cfg(test)]
mod tests;

use super::events::News;
use super::fields::Field;
use super::numbers;
use crate::zones::doors::Trigger;
use crate::zones::glide::Curve;
use crate::zones::reels::Reel;
use contracts::scene::{BlockNews, BlockState};
use geometry::mesh::Placement;
use geometry::solid::{Solid, Surface};
use geometry::space::{Point, Rotation};
use logic::beats::{ending, lasting};
use physics::heights::dice::Dice;
use physics::heights::lots::Lots;
use physics::obstacles::Obstacles;
use std::cell::Cell;

/// A block of a map that changes during a run.
#[derive(Debug, Clone, PartialEq)]
pub struct Container {
    /// Where it is at first.
    pub place: Placement,
    /// The solids that it consists of where nothing has moved, turned or stretched it.
    pub shape: Vec<Solid>,
    /// What it does to whoever touches it, if it does something.
    pub touch: Option<Touch>,
    /// What lets it change, if something does.
    pub cue: Option<Cue>,
    /// How it changes.
    pub change: Option<Change>,
}

/// What a block does to whoever touches it: it takes them away or ends the run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Touch {
    /// The lowest and the highest corner of its box, before it is moved, turned and stretched.
    pub ends: [Point; 2],
    /// Whether it ends the run.
    pub ends_run: bool,
    /// Whether it does nothing to the player.
    pub spares_player: bool,
}

/// What lets a container change.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cue {
    /// A timer that ends again and again. It does nothing while the container moves.
    Timer {
        /// The time between two of its ends.
        time: f64,
        /// How much later the first one is.
        delay: f64,
        /// The chance that an end changes something.
        chance: f64,
    },
    /// The first whole second at which more than these are left, but not the last one.
    Above(f64),
    /// The first whole second at which fewer than these are left, but not the last one.
    Below(f64),
    /// So many kills, only once.
    Kills(f64),
}

/// How a container changes.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// It moves to its next place.
    Cycle(Cycle),
    /// It hides or appears by chance.
    Hide {
        /// The ranges of the weights with which it hides and appears (`GetRandomWeight` in `Container`).
        lots: Lots,
        /// Whether it still stops others while nobody sees it.
        stays: bool,
    },
    /// It hides if it is there, and appears if it is not.
    Toggle {
        /// Whether it still stops others while nobody sees it.
        stays: bool,
    },
    /// It is gone.
    Vanish,
}

/// The places to which a container moves.
#[derive(Debug, Clone, PartialEq)]
pub struct Cycle {
    /// All of them, each with its turn and its size.
    pub places: Vec<Placement>,
    /// Whether chance decides about their order. Each comes once before any comes again.
    pub is_random: bool,
    /// Whether it begins again after the last one.
    pub repeats: bool,
    /// How long it moves to each of them. At 0, it never gets there (`Divide_FloatFloat`, 0x143192650).
    pub time: f64,
    /// How evenly it moves.
    pub ease: Ease,
}

/// How evenly something moves (0x142d32660 in the program of Aimbeast).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ease {
    /// It is always as fast.
    Even,
    /// It jumps this often, less one.
    Steps(f64),
    /// It follows a curve.
    Curved(Curve),
}

impl Ease {
    /// Returns which part of a way is behind something after a part of the time.
    pub(crate) fn part(self, time: f64) -> f64 {
        match self {
            Self::Even => time,
            Self::Steps(steps) => f64::from(steps_of(steps as f32, time as f32)),
            Self::Curved(curve) => curve.part(time),
        }
    }

    /// Returns which part of a way is already behind something as its time line begins, which sends an update at once ([`Curve::first`]).
    pub(crate) fn first(self) -> f64 {
        match self {
            Self::Even | Self::Steps(_) => 0.0,
            Self::Curved(curve) => curve.first(),
        }
    }
}

/// Returns which part of a way is behind something that jumps so often, less one, in numbers of 32 bits (0x142d32697 to 0x142d326f2).
fn steps_of(steps: f32, time: f32) -> f32 {
    if steps <= 1.0 || time <= 0.0 {
        0.0
    } else if time >= 1.0 {
        1.0
    } else {
        (steps * time).floor() / (steps - 1.0)
    }
}

impl Touch {
    /// Returns what notices others if the block is at a place. That is only its surface.
    pub(crate) fn field(&self, place: &Placement) -> Field {
        let [low, high] = self.ends;
        let middle = ((low + high) * 0.5).scaled(place.scale);
        let sides = (high - low).scaled(place.scale).axes();
        Field {
            trigger: Trigger {
                middle: place.position + place.rotation.apply(middle),
                turn: place.rotation,
                sides: sides.map(|side| side.abs() / 2.0),
                is_hollow: true,
            },
            ends: self.ends_run,
            spares_player: self.spares_player,
        }
    }
}

/// Returns the place that is some part of the way between two others. It turns the shorter way (0x142d45190 in the program of
/// Aimbeast).
fn between(from: &Placement, to: &Placement, part: f64) -> Placement {
    let [old, new] = [from.rotation, to.rotation].map(|it| [it.x, it.y, it.z, it.w]);
    let dot: f64 = old.iter().zip(new).map(|(old, new)| old * new).sum();
    let share = if dot >= 0.0 { 1.0 - part } else { part - 1.0 };
    let mixed: [f64; 4] = std::array::from_fn(|axis| old[axis] * share + new[axis] * part);
    let length = mixed.iter().map(|part| part * part).sum::<f64>().sqrt();
    let [x, y, z, w] = mixed.map(|part| part / length);
    Placement {
        position: from.position + (to.position - from.position) * part,
        rotation: Rotation { x, y, z, w },
        scale: from.scale + (to.scale - from.scale) * part,
    }
}

/// How a container is in a run.
#[derive(Debug, Clone)]
struct State {
    /// Where it is.
    place: Placement,
    /// Where its last move began.
    from: Placement,
    /// Where it moves to.
    goal: Option<Placement>,
    /// The time line of that (`TransformTranslation_TL`).
    reel: Reel,
    /// Whether that has begun since the time lines last ran.
    has_begun: bool,
    /// Whether it has run in this frame.
    has_run: bool,
    /// When its timer ends.
    next: f64,
    /// The number of its next place.
    turn: usize,
    /// The numbers of the places that chance has not chosen yet.
    left: Vec<usize>,
    /// Whether these have been filled.
    is_filled: bool,
    /// Whether it moves.
    is_busy: bool,
    /// Whether that what only happens once has happened.
    is_spent: bool,
    /// Whether it has not hidden.
    is_seen: bool,
    /// What chance has chosen last: 0 to hide and 1 to appear.
    drawn: usize,
    /// Whether it stops and notices others.
    is_solid: bool,
    /// Whether the obstacles do not know yet how it is.
    is_new: bool,
    /// Where the obstacles know it, if it stops and notices others there.
    known: Option<Placement>,
    /// How often that has changed.
    shifts: u32,
    /// Whether nobody who asked what has changed knows yet how it is.
    is_untold: Cell<bool>,
}

impl State {
    /// Begins it with a run (`InitiateContainer` 3424). The engine sets no timer for a time of 0 (0x1430716bf), and the first end is the
    /// delay after that time (0x142a18936), unless that is below 0 (0x143071867).
    fn new(container: &Container, now: f64, beat: f64) -> Self {
        let next = match container.cue {
            Some(Cue::Timer { time, delay, .. }) if time > 0.0 && time + delay >= 0.0 => {
                now + lasting(time + delay, beat)
            }
            Some(Cue::Timer { time, .. }) => now + ending(time, beat),
            _ => f64::INFINITY,
        };
        Self {
            place: container.place,
            from: container.place,
            goal: None,
            reel: Reel::new(1.0),
            has_begun: false,
            has_run: false,
            next,
            turn: 0,
            left: Vec::new(),
            is_filled: false,
            is_busy: false,
            is_spent: false,
            is_seen: true,
            drawn: 0,
            is_solid: true,
            is_new: true,
            known: None,
            shifts: 0,
            is_untold: Cell::new(true),
        }
    }

    /// Moves it for a frame of some seconds if its time line runs (`TransformTranslation_TL` 308, 6 and 7).
    fn glide(&mut self, container: &Container, beat: f64) {
        let (Some(Change::Cycle(cycle)), Some(goal)) = (&container.change, self.goal) else {
            return;
        };
        let Some(shown) = self.reel.step(beat).filter(|_| cycle.time != 0.0) else {
            return;
        };
        self.has_run = true;
        self.place = between(&self.from, &goal, cycle.ease.part(shown.share));
        self.is_new = true;
        if shown.ended.is_some() {
            self.goal = None;
            self.is_busy = false;
        }
    }

    /// Lets its timer end as often as it has to (0x143079198 to 0x1430793a8, `TimerEvent` 3355). The game has frames of some seconds.
    fn tick(&mut self, container: &Container, (now, beat): (f64, f64), dice: &mut Dice) {
        let Some(Cue::Timer { time, chance, .. }) = container.cue else {
            return;
        };
        if now <= self.next {
            return;
        }
        let time = lasting(time, beat);
        let ends = ((now - self.next) / time).floor() + 1.0;
        for _ in 0..ends as u32 {
            if dice.chance(chance) && !self.is_busy {
                self.play(container, dice);
            }
        }
        self.next += ends * time;
    }

    /// Notices something that has happened in the run, which only lets it change once.
    fn hear(&mut self, container: &Container, news: News, dice: &mut Dice) {
        let is_cue = match (container.cue, news) {
            (Some(Cue::Above(seconds)), News::Left(left)) => left != 0.0 && left > seconds,
            (Some(Cue::Below(seconds)), News::Left(left)) => left != 0.0 && left < seconds,
            (Some(Cue::Kills(number)), News::Kills(kills)) => f64::from(kills) == number,
            _ => false,
        };
        if is_cue && !std::mem::replace(&mut self.is_spent, true) {
            self.play(container, dice);
        }
    }

    /// Lets it change (`PlayEvent` 3507).
    fn play(&mut self, container: &Container, dice: &mut Dice) {
        match &container.change {
            Some(Change::Cycle(cycle)) => {
                let goal = self.choose(cycle, dice);
                self.is_busy = goal.is_some();
                self.from = self.place;
                self.goal = goal.map(|number| cycle.places[number]);
                self.reel.last(cycle.time);
                self.reel.play_from_start();
                self.has_begun = self.is_busy;
                self.leave(cycle.ease.first());
            }
            Some(Change::Hide { lots, stays }) => {
                self.drawn = lots.draw(dice).unwrap_or(self.drawn);
                self.show(self.drawn == 1, *stays);
            }
            Some(Change::Toggle { stays }) => self.show(!self.is_seen, *stays),
            Some(Change::Vanish) => self.show(false, false),
            None => {}
        }
    }

    /// Puts it to a first part of its new way, if there is one (`TransformTranslation_TL` 74 and 6452).
    fn leave(&mut self, part: f64) {
        if let Some(goal) = self.goal.filter(|_| part != 0.0) {
            self.place = between(&self.from, &goal, part);
            self.is_new = true;
        }
    }

    /// Hides it or lets it appear.
    fn show(&mut self, is_seen: bool, stays: bool) {
        self.is_seen = is_seen;
        self.is_solid = is_seen || stays;
        self.is_new = true;
    }

    /// Returns the number of its next place, if there is one.
    fn choose(&mut self, cycle: &Cycle, dice: &mut Dice) -> Option<usize> {
        let count = cycle.places.len();
        if cycle.is_random {
            let is_first = !std::mem::replace(&mut self.is_filled, true);
            if is_first || (self.left.is_empty() && cycle.repeats) {
                self.left.clear();
                self.left.extend(0..count);
            }
            let drawn = dice.pick(self.left.len());
            return (drawn < self.left.len()).then(|| self.left.remove(drawn));
        }
        if self.turn >= count && cycle.repeats {
            self.turn = 0;
        }
        let number = self.turn;
        self.turn = count.min(number + 1);
        (number < count).then_some(number)
    }
}

/// Describes how a container is that is somewhere, if it is seen and if it stops others.
pub(crate) fn state(place: &Placement, [is_seen, is_solid]: [bool; 2]) -> BlockState {
    let [x, y, z] = place.rotation.axes();
    let long = place.scale;
    BlockState {
        place: numbers(place.position),
        axes: [x * long.x, y * long.y, z * long.z].map(|axis| axis.axes().map(|part| part as f32)),
        is_seen,
        is_solid,
    }
}

/// Adds the solids of all containers that stop something to its obstacles.
pub(crate) fn join(
    all: &[Container],
    mut obstacles: Obstacles,
    stops: fn(Surface) -> bool,
) -> Obstacles {
    for (number, container) in all.iter().enumerate() {
        let shape = container.shape.iter();
        obstacles.add(number, shape.filter(|solid| stops(solid.surface)));
        obstacles.put(number, Some(&container.place));
    }
    obstacles
}

/// How all containers of a map are in a run.
#[derive(Debug, Clone)]
pub(crate) struct Containers<'a> {
    /// Seconds of a frame of the game.
    beat: f64,
    /// How each of them is.
    states: Vec<State>,
    /// What stops characters and what stops shots, in which they are.
    rooms: Option<[&'a Obstacles; 3]>,
}

impl<'a> Containers<'a> {
    /// Returns none yet, for a game with frames of some seconds.
    pub fn new(beat: f64) -> Self {
        Self {
            beat,
            states: Vec::new(),
            rooms: None,
        }
    }

    /// Tells them what stops characters, what stops shots and what ends the way of a ball, so that they change there.
    pub fn stand_in(&mut self, rooms: [&'a Obstacles; 3]) {
        self.rooms = Some(rooms);
    }

    /// Begins them with a run (`ToggleContainerBlocks` 1178 in `T_HUD`). Those of the run before go back to their first places, and only the last answer of chance stays (`ResetContainer` 2209 to
    /// 2576, `ResetDoOnes` 5869, `GetRandomWeight` 4010).
    pub fn begin(&mut self, all: &[Container], now: f64) {
        let beat = self.beat;
        for (state, container) in self.states.iter_mut().zip(all) {
            let fresh = State::new(container, now, beat);
            *state = State {
                drawn: state.drawn,
                known: state.known,
                shifts: state.shifts,
                ..fresh
            };
        }
        let known = self.states.len();
        let states = all
            .iter()
            .skip(known)
            .map(|container| State::new(container, now, beat));
        self.states.extend(states);
        self.settle();
    }

    /// Tells the obstacles about those that have changed. Whoever touched one of them does not do so any more, wherever it is now: it asks for that itself, but it only has
    /// triangles, and the game does not look for others with these (0x142e8bf3d to 0x142e8bf41, 0x142b9c5cb).
    pub fn settle(&mut self) {
        let states = self.states.iter_mut().enumerate();
        for (number, state) in states.filter(|(_, state)| state.is_new) {
            state.is_new = false;
            state.is_untold.set(true);
            let last = std::mem::replace(&mut state.known, state.is_solid.then_some(state.place));
            state.shifts += u32::from(state.known != last);
            let place = state.known.as_ref();
            self.rooms
                .iter()
                .flatten()
                .for_each(|room| room.put(number, place));
        }
    }

    /// Returns those that have changed since the last question.
    pub fn told(&self) -> impl Iterator<Item = BlockNews> {
        let states = self.states.iter().enumerate();
        states
            .filter(|(_, it)| it.is_untold.take())
            .map(|(number, it)| BlockNews {
                number,
                state: state(&it.place, [it.is_seen, it.is_solid]),
            })
    }

    /// Moves those for a frame that moved already at its begin. The obstacles do not know it before they settle.
    pub fn glide(&mut self, all: &[Container]) {
        for (state, container) in self.states.iter_mut().zip(all) {
            state.has_run = false;
            if !state.has_begun {
                state.glide(container, self.beat);
            }
        }
    }

    /// Moves those that have begun to since then, if they have not moved in this frame yet, and tells whether there are any. A time line that begins during a
    /// frame still runs in it (0x143069f50, 0x143073960 and 0x143073d30), also after its timers (0x142d60503, then 0x142d60613).
    pub fn glide_on(&mut self, all: &[Container]) -> bool {
        let mut has_moved = false;
        for (state, container) in self.states.iter_mut().zip(all) {
            if std::mem::take(&mut state.has_begun) && !state.has_run {
                state.glide(container, self.beat);
                has_moved = true;
            }
        }
        has_moved
    }

    /// Lets the physics find out how fast they moved since it did that last, which it does once in a frame after the first movements of that
    /// (0x142d60358 to 0x142d6039f).
    pub fn measure(&self) {
        self.rooms
            .iter()
            .flatten()
            .for_each(|room| room.begin_frame(self.beat));
    }

    /// Returns how many of them there are.
    pub fn count(&self) -> usize {
        self.states.len()
    }

    /// Returns when the timer of one of them ends.
    pub fn rings(&self, number: usize) -> f64 {
        self.states[number].next
    }

    /// Lets the timer of one of them end.
    pub fn tick(&mut self, all: &[Container], number: usize, now: f64, dice: &mut Dice) {
        self.states[number].tick(&all[number], (now, self.beat), dice);
        self.settle();
    }

    /// Lets them notice something that has happened in the run.
    pub fn hear(&mut self, all: &[Container], news: News, dice: &mut Dice) {
        let all = self.states.iter_mut().zip(all);
        all.for_each(|(state, container)| state.hear(container, news, dice));
        self.settle();
    }

    /// Returns what each of them does to whoever touches it now, if it does something, and how often it has changed.
    pub fn fields(&self, all: &[Container]) -> impl Iterator<Item = (Option<Field>, u32)> {
        self.states.iter().zip(all).map(|(state, container)| {
            let touch = container.touch.filter(|_| state.is_solid);
            (touch.map(|touch| touch.field(&state.place)), state.shifts)
        })
    }
}
