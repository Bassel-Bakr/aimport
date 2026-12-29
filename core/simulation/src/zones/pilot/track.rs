//! Recorded movement that the controller of a bot repeats (0x1410493c0, 0x141049590 and 0x141048c90 in KovaaKs,
//! docs/porting-followup.md, C-107).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::SIMULATION;
use geometry::maths::Maths;
use geometry::space::{Point, Rotation};
use logic::Ledger;
use std::collections::VecDeque;
use std::sync::Arc;

/// A key at a moment of a recording.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Key {
    /// Whether it is held.
    pub is_held: bool,
    /// How often it was pressed since the moment before.
    pub presses: i32,
}

/// How many keys a recording has for the weapon in the hands.
pub const TOOLS: usize = 4;

/// How many keys it has for taking a weapon.
pub const SLOTS: usize = 8;

/// How many keys it has for abilities.
pub const SKILLS: usize = 4;

/// How many keys it has beside those for moving.
pub const GRIPS: usize = TOOLS + SLOTS + SKILLS;

/// What a key does that has nothing to do with moving.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grip {
    /// It attacks.
    Attack,
    /// It does nothing in the game.
    Nothing,
    /// It reloads the weapon.
    Reload,
    /// It looks through the sights.
    Sights,
    /// It takes the weapon with this place.
    Slot(usize),
    /// It uses the ability with this place.
    Skill(usize),
}

impl Grip {
    /// Returns what the key with a place does, in the order in which the game looks at them (0x140d00a40 and 0x140d00880).
    fn of(place: usize) -> Self {
        let tools = [Self::Attack, Self::Nothing, Self::Reload, Self::Sights];
        match tools.get(place) {
            Some(tool) => *tool,
            None if place < TOOLS + SLOTS => Self::Slot(place - TOOLS),
            None => Self::Skill(place - TOOLS - SLOTS),
        }
    }
}

/// What a recording does with the keys of weapons and abilities, and with its own step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    /// It presses a key.
    Press(Grip),
    /// It lets go of a key.
    Release(Grip),
    /// It leaves the keys to the controller again, which may hold them by now.
    Return,
    /// It gets its step, after it has let go of the keys (0x141048a40).
    Begin,
    /// It loses its step, after the controller has the keys again (0x141049250).
    Stop,
}

/// A moment of a recording.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Frame {
    /// Seconds since the start.
    pub time: f64,
    /// The keys ahead and to the right.
    pub ways: [f64; 2],
    /// The keys for crouching and for jumping, in the order of the game.
    pub keys: [Key; 2],
    /// The keys for the weapon in the hands, for taking weapons and for abilities.
    pub grips: [Key; GRIPS],
    /// Where the middle of the body is.
    pub place: Point,
    /// The angles up, to the right and of the tilt in degrees, in the order of the game.
    pub view: [f64; 3],
    /// How fast it moves.
    pub speed: Point,
    /// The way of moving by its number in the engine.
    pub mode: u8,
}

/// What a recording does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Plan {
    /// Whether it sets the places of the bot instead of pressing its keys.
    pub places: bool,
    /// Whether it turns the bot.
    pub turns: bool,
    /// Whether it moves the bot.
    pub moves: bool,
    /// Whether it uses the weapons of the bot.
    pub fights: bool,
    /// Whether it uses the abilities of the bot.
    pub casts: bool,
    /// Whether it begins again at its end.
    pub loops: bool,
    /// Whether it goes over to the keys as soon as something else changes the speed. With keys, it begins at its first place.
    pub breaks: bool,
}

/// A recording and what it does.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Track {
    /// Its moments in their order.
    pub frames: Vec<Frame>,
    /// What it does.
    pub plan: Plan,
}

/// Where a recording puts a bot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moved {
    /// Where the middle of its body is.
    pub place: Point,
    /// How fast it moves.
    pub speed: Point,
    /// The way of moving by its number in the engine.
    pub mode: u8,
}

/// What a recording does in a frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Step {
    /// Where the bot looks: the angle to the right, up and of its tilt.
    pub view: Option<[f64; 3]>,
    /// Where it is.
    pub moved: Option<Moved>,
    /// Its keys ahead and to the right.
    pub ways: Option<[f64; 2]>,
    /// Whether it presses the key for jumping, even if it lets go of it in the same frame.
    pub jumps: bool,
    /// Whether the recording goes over to the keys, for good.
    pub breaks: bool,
    /// Whether the recording is over.
    pub is_over: bool,
}

/// A key while a recording plays.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Button {
    /// Whether the recording holds it.
    is_held: bool,
    /// How often it has pressed it since the last moment.
    presses: i32,
}

/// What plays the recordings of a character. It lives as long as the character.
#[derive(Debug, Clone, Default)]
pub struct Deck {
    /// The recording that plays.
    track: Option<Arc<Track>>,
    /// Whether it sets places.
    places: bool,
    /// Its time.
    time: f64,
    /// The time that all frames since the start took. The game adds it to the time when it looks for keys, and never takes any of it
    /// away, because it does so only after it has gone on to the next moment.
    clock: f64,
    /// The number of the last moment, or none before the first one.
    at: Option<usize>,
    /// What counts as the moment before the first one.
    before: Frame,
    /// The turn from the recorded view to that of the bot.
    turn: Rotation,
    /// How far the turn of its body around the vertical axis alone is from where it looks, because it leans, in degrees to the right.
    twist: f64,
    /// The keys for crouching and for jumping.
    buttons: [Button; 2],
    /// The keys for weapons and abilities.
    grips: [Button; GRIPS],
    /// What it did with these keys and with its step, and nobody has heard of yet.
    holds: VecDeque<Hold>,
    /// Whether the character holds these keys.
    held: [bool; 2],
    /// The speed that a recording set last.
    speed: Point,
    /// The way of moving that a recording set last, by its number in the engine. A new character has none (0x141046430).
    mode: u8,
    /// Whether a floor would carry the character if the recording ended now. Nobody looks for one while nobody can see it.
    floor: Option<bool>,
    /// Whether one did when a recording ended, until the character has noticed that.
    landing: Option<bool>,
    /// Where it writes down that its step goes on or off.
    switch: Ledger,
}

/// Returns the turn to an angle on the level.
fn level(yaw: f64) -> Rotation {
    Rotation::from_degrees(0.0, 0.0, yaw)
}

/// Returns a share between 0 and 1, where nothing that is no number counts.
fn share(part: f64, whole: f64) -> f64 {
    let share = part / whole;
    if share >= 0.0 { share.min(1.0) } else { 0.0 }
}

impl Frame {
    /// Returns where the bot looks as a turn.
    fn turn(&self) -> Rotation {
        let [pitch, yaw, roll] = self.view;
        Rotation::from_degrees(roll, pitch, yaw)
    }
}

/// Returns the turn between two others (0x141555880), with a length of 1.
fn between(from: Rotation, to: Rotation, share: f64) -> Rotation {
    let cosine = from.x * to.x + from.y * to.y + from.z * to.z + from.w * to.w;
    let (keep, take) = if cosine.abs() >= SIMULATION.zones_pilot.nearly_same {
        (1.0 - share, share)
    } else {
        let angle = cosine.abs().min(1.0).arccosine();
        let whole = angle.sine();
        (
            ((1.0 - share) * angle).sine() / whole,
            (share * angle).sine() / whole,
        )
    };
    let take = if cosine < 0.0 { -take } else { take };
    let mix = |from: f64, to: f64| take * to + keep * from;
    let [x, y, z, w] = [
        mix(from.x, to.x),
        mix(from.y, to.y),
        mix(from.z, to.z),
        mix(from.w, to.w),
    ];
    let length = (x * x + y * y + z * z + w * w).sqrt();
    let [x, y, z, w] = [x, y, z, w].map(|part| part / length);
    Rotation { x, y, z, w }
}

/// Returns the place and the speed at a share of the way between two moments (0x141047860), on the curve that has their places and
/// speeds at its ends.
fn on_curve(from: &Frame, to: &Frame, share: f64) -> (Point, Point) {
    let span = to.time - from.time;
    let (leave, come) = (from.speed * span, to.speed * span);
    let (square, cube) = (share.whole_power(2), share.whole_power(3));
    let place = from.place * (cube * 2.0 - square * 3.0 + 1.0)
        + leave * (cube - square * 2.0 + share)
        + come * (cube - square)
        + to.place * (square * 3.0 - cube * 2.0);
    let slope = (to.place * 6.0 - (leave * 4.0 + from.place * 6.0 + come * 2.0)) * share
        + ((come + leave) * 3.0 + from.place * 6.0 - to.place * 6.0) * square
        + leave;
    (place, slope * (1.0 / span))
}

impl Button {
    /// Passes from one moment to the next one, of which a share is over (0x140d007f0). Returns whether it lets go of the key and
    /// whether it presses it.
    fn pass(&mut self, from: Key, to: Key, share: f64) -> [bool; 2] {
        let lets_go = self.is_held && (to.presses != 0 || (from.presses == 0 && !from.is_held));
        let presses = f64::from(self.presses) < (f64::from(from.presses) * share).ceil();
        self.is_held = presses || (self.is_held && !lets_go);
        self.presses += i32::from(presses);
        [lets_go, presses]
    }
}

impl Deck {
    /// Tells whether a recording plays.
    pub fn plays(&self) -> bool {
        self.track.is_some()
    }

    /// Returns what the recording does, if one plays.
    fn plan(&self) -> Option<Plan> {
        self.track.as_ref().map(|track| track.plan)
    }

    /// Tells whether a recording moves the character, so that its own keys do nothing.
    pub fn moves(&self) -> bool {
        self.plan().is_some_and(|plan| plan.moves)
    }

    /// Tells whether a recording turns the character.
    pub fn turns(&self) -> bool {
        self.plan().is_some_and(|plan| plan.turns)
    }

    /// Tells whether a recording sets places, so that the character does not move by itself. That is so even if the recording leaves
    /// the movement alone.
    pub fn places(&self) -> bool {
        self.plays() && self.places
    }

    /// Tells whether a recording puts the character to its places instead of moving it, so that nobody looks at its keys at all
    /// (0x141049980 and 0x141045bf0).
    pub fn leads(&self) -> bool {
        self.places() && self.moves()
    }

    /// Returns whether the keys for crouching and for jumping are held, if a recording decides that.
    pub fn held(&self) -> Option<[bool; 2]> {
        self.moves().then_some(self.held)
    }

    /// Tells whether a recording uses the weapons of the character, so that its own keys for them do nothing (0x141049960).
    pub fn fights(&self) -> bool {
        self.plan().is_some_and(|plan| plan.fights)
    }

    /// Tells whether a recording uses the abilities of the character, so that its own keys for them do nothing.
    pub fn casts(&self) -> bool {
        self.plan().is_some_and(|plan| plan.casts)
    }

    /// Tells whether the character counts as one on the ground while a recording sets its places, which depends on the last way of moving
    /// that a recording has set (0x141043100).
    pub fn stands(&self) -> bool {
        SIMULATION.zones_figure.walking.contains(&self.mode)
    }

    /// Tells whether a recording plays that does not know yet whether a floor would carry the character.
    pub fn needs_floor(&self) -> bool {
        self.plays() && self.floor.is_none()
    }

    /// Learns whether a floor would carry the character if the recording ended now.
    pub fn feel(&mut self, floor: Option<bool>) {
        self.floor = floor;
    }

    /// Returns whether a floor carried the character when a recording ended, if it has not noticed that yet.
    pub fn landing(&self) -> Option<bool> {
        self.landing
    }

    /// Lets the character notice that a recording has ended, once.
    pub fn land(&mut self) -> Option<bool> {
        self.landing.take()
    }

    /// Hands over the first thing that the recording did with the keys for weapons and abilities, once.
    pub fn next_hold(&mut self) -> Option<Hold> {
        self.holds.pop_front()
    }

    /// Writes down in a list from now on when its step goes on or off.
    pub fn write_to(&mut self, switch: Ledger) {
        self.switch = switch;
    }

    /// Loses its step, as somebody stops a recording. That is the last thing that happens then, so a recording that has begun because of that stands
    /// still until another one begins (0x141049250).
    pub fn turn_off(&mut self) {
        self.holds.extend([Hold::Stop]);
    }

    /// Gets its step or loses it now (0x142b268b0).
    pub fn flip(&mut self, is_on: bool) {
        if is_on {
            self.switch.soon(0);
        } else {
            self.switch.set(0, f64::INFINITY);
        }
    }

    /// Ends the recording, if one plays (0x141049300 and 0x141044070). It keeps its step if the recording ends by itself (0x141049590).
    pub fn end(&mut self) {
        if self.track.take().is_some() {
            self.holds.extend([Hold::Return]);
            self.landing = self.floor.take().or(self.landing);
        }
    }

    /// Begins a recording for a character that looks to a side. One that has gone over to the keys before does not set places. It gets a step by that
    /// if it has none, but not by an empty recording (0x141048a40 and 0x141048c90).
    pub fn play(&mut self, track: Arc<Track>, has_broken: bool, yaw: f64) -> Step {
        self.places = track.plan.places && !has_broken;
        self.at = Some(0);
        let mut step = Step::default();
        self.start(&track, yaw, &mut step);
        if !track.frames.is_empty() {
            self.holds.extend([Hold::Begin]);
        }
        self.track = Some(track);
        step
    }

    /// Notices how far the turn of the body around the vertical axis alone is from where it looks, in degrees to the right.
    pub fn lean(&mut self, twist: f64) {
        self.twist = twist;
    }

    /// Begins at the first moment (0x141048c90 and 0x1415566d0).
    fn start(&mut self, track: &Track, yaw: f64, step: &mut Step) {
        self.time = 0.0;
        self.clock = 0.0;
        let Some(first) = track.frames.first() else {
            return;
        };
        self.at = (first.time == 0.0).then_some(0);
        self.before = Frame {
            view: first.view,
            ..Frame::default()
        };
        let [pitch, own, roll] = first.view;
        self.turn = level(yaw + self.twist).after(level(own).inverse());
        if track.plan.breaks && !self.places && track.plan.moves {
            self.turn = Rotation::default();
            step.view = Some([own, pitch, roll]);
            step.moved = Some(Moved {
                place: first.place,
                speed: first.speed,
                mode: first.mode,
            });
        }
        if track.plan.moves {
            self.held = [false; 2];
        }
        if track.plan.fights {
            let tools = [Grip::Attack, Grip::Sights];
            self.holds.extend(tools.map(Hold::Release));
        }
        if track.plan.casts {
            let skills = (0..SKILLS).map(Grip::Skill);
            self.holds.extend(skills.map(Hold::Release));
        }
    }

    /// Goes on for a frame, after the character has moved. It looks to a side and has a speed, and may have been pushed by something
    /// that has no effect yet.
    pub fn step(&mut self, frame: f64, yaw: f64, speed: Point, is_pushed: bool) -> Step {
        let mut step = Step::default();
        let Some(track) = self.track.clone() else {
            return step;
        };
        self.clock += frame;
        let is_done = track
            .frames
            .last()
            .is_none_or(|last| last.time <= self.time);
        if is_done && (!track.plan.loops || track.frames.is_empty()) {
            self.end();
            step.is_over = true;
            return step;
        }
        if is_done {
            self.start(&track, yaw, &mut step);
        }
        let until = self.time + frame;
        let (at, next) = passed(&track, self.at, until);
        let to = &track.frames[next];
        let from = match at {
            Some(at) => &track.frames[at],
            None if self.places => &track.frames[0],
            None => &self.before,
        };
        let share = share(until - from.time, to.time - from.time);
        if track.plan.moves && self.places {
            let is_other = is_pushed || speed != self.speed;
            step.breaks = track.plan.breaks && at.is_some() && is_other;
            if !step.breaks {
                let (place, speed) = on_curve(from, to, share);
                let mode = from.mode;
                step.moved = Some(Moved { place, speed, mode });
            }
        } else if track.plan.moves {
            step.ways = Some(from.ways);
        }
        if let (Some(moved), true) = (step.moved, self.places) {
            (self.speed, self.mode) = (moved.speed, moved.mode);
        }
        self.places &= !step.breaks;
        if track.plan.turns {
            let turn = between(from.turn(), to.turn(), share);
            let turn = if self.places {
                turn
            } else {
                self.turn.after(turn)
            };
            let [roll, pitch, yaw] = turn.degrees();
            step.view = Some([yaw, pitch, roll]);
        }
        step.jumps = self.press(&track, at);
        self.time = until;
        step
    }

    /// Presses the keys of all moments up to one (0x141046830), and tells whether that of jumping is one of them.
    fn press(&mut self, track: &Track, target: Option<usize>) -> bool {
        let time = |at: Option<usize>| at.map_or(0.0, |at| track.frames[at].time);
        let mut jumps = false;
        if self.at == target || time(target) - time(self.at) >= self.clock {
            return jumps;
        }
        let until = self.clock + self.time;
        while self.at != target {
            let before = self.at;
            let (at, next) = passed_once(track, before, until);
            if at != before {
                let grips = self.grips.iter_mut();
                self.buttons
                    .iter_mut()
                    .chain(grips)
                    .for_each(|it| it.presses = 0);
            }
            let to = &track.frames[next];
            let from = at.map_or(&self.before, |at| &track.frames[at]);
            let share = share(until - from.time, to.time - from.time);
            if track.plan.moves && !self.places {
                for key in 0..self.buttons.len() {
                    let [lets_go, presses] =
                        self.buttons[key].pass(from.keys[key], to.keys[key], share);
                    self.held[key] = presses || (self.held[key] && !lets_go);
                    jumps |= presses && key == 1;
                }
            }
            for place in 0..GRIPS {
                let grip = Grip::of(place);
                let counts = match grip {
                    Grip::Skill(_) => track.plan.casts,
                    _ => track.plan.fights,
                };
                if !counts {
                    continue;
                }
                let [lets_go, presses] =
                    self.grips[place].pass(from.grips[place], to.grips[place], share);
                self.holds.extend(lets_go.then_some(Hold::Release(grip)));
                self.holds.extend(presses.then_some(Hold::Press(grip)));
            }
            self.at = at;
        }
        jumps
    }
}

/// Returns the last moment before a time, from another one on, and the one after it. The last moment of all never counts as begun.
fn passed(track: &Track, at: Option<usize>, until: f64) -> (Option<usize>, usize) {
    let mut place = (at, after(track, at));
    loop {
        let next = passed_once(track, place.0, until);
        if next == place {
            return place;
        }
        place = next;
    }
}

/// Goes on by a single moment if that has begun before a time. Returns the last moment and the one after it.
fn passed_once(track: &Track, at: Option<usize>, until: f64) -> (Option<usize>, usize) {
    let next = after(track, at);
    if track.frames[next].time < until && next + 1 < track.frames.len() {
        (Some(next), next + 1)
    } else {
        (at, next)
    }
}

/// Returns the moment after another one, or the last one.
fn after(track: &Track, at: Option<usize>) -> usize {
    at.map_or(0, |at| at + 1).min(track.frames.len() - 1)
}

#[cfg(test)]
mod tests;
