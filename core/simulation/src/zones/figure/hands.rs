//! What a player does with keys and mouse (docs/porting-followup.md, C-107).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::{CROUCH, JUMP};
use crate::SIMULATION;
use crate::zones::pilot::track::{Deck, Hold, Step, Track};
use crate::zones::pilot::{Deeds, Held};
use contracts::run::{Key, Stroke};
use geometry::space::Point;
use std::sync::Arc;

/// What a player wants to do in a frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Wish {
    /// The keys ahead and to the right.
    pub ways: [f64; 2],
    /// Where the player looks: the angle to the right of the x axis, and up, in degrees.
    pub view: [f64; 2],
    /// How many steps his mouse has gone to the right since the run began.
    pub steps: f64,
    /// Whether the player holds the keys for crouching and for jumping.
    pub held: [bool; 2],
    /// The keys for his weapons and abilities.
    pub grips: Grips,
}

/// The keys of a player for his weapons and abilities.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Grips {
    /// Whether he holds the key for shooting.
    pub shoots: bool,
    /// Whether he holds the key for reloading.
    pub reloads: bool,
    /// Whether he holds the key for his sights.
    pub peers: bool,
    /// The place of the weapon whose key he pressed last, while he holds it.
    pub weapon: Option<usize>,
    /// Whether he holds the key that lets his weapon help him to aim.
    pub helps: bool,
    /// The keys of his abilities, with a bit for each that he holds. The lowest one is that of the first ability.
    pub skills: u32,
}

impl Grips {
    /// Returns how the player gets from here to other keys if he changes all of them at once: abilities, weapon, reloading, sights, help and
    /// shooting. That is an order of AimPort, because nobody knows the true one then.
    pub fn strokes_to(self, goal: Self) -> impl Iterator<Item = Stroke> {
        let stroke = |key, index, is_down| Stroke {
            key,
            index,
            is_down,
            at: None,
        };
        let changes = self.skills ^ goal.skills;
        let skills = (0..u32::BITS as usize).filter(move |skill| changes >> skill & 1 != 0);
        let skills =
            skills.map(move |skill| stroke(Key::Skill, skill, goal.skills >> skill & 1 != 0));
        let old = self.weapon.filter(|_| goal.weapon.is_none());
        let new = goal.weapon.filter(|_| goal.weapon != self.weapon);
        let weapons = [
            old.map(|weapon| stroke(Key::Weapon, weapon, false)),
            new.map(|weapon| stroke(Key::Weapon, weapon, true)),
        ];
        let others = [
            (Key::Reload, self.reloads, goal.reloads),
            (Key::Sights, self.peers, goal.peers),
            (Key::Help, self.helps, goal.helps),
            (Key::Fire, self.shoots, goal.shoots),
        ];
        let others = others.into_iter().filter(|(_, was, is)| was != is);
        let others = others.map(move |(key, _, is)| stroke(key, 0, is));
        skills.chain(weapons.into_iter().flatten()).chain(others)
    }

    /// Takes a key that the player presses or lets go of. Those for jumping, crouching and walking are not here.
    pub fn take(
        &mut self,
        Stroke {
            key,
            index,
            is_down,
            ..
        }: Stroke,
    ) {
        match key {
            Key::Fire => self.shoots = is_down,
            Key::Reload => self.reloads = is_down,
            Key::Sights => self.peers = is_down,
            Key::Help => self.helps = is_down,
            Key::Weapon if is_down => self.weapon = Some(index),
            Key::Weapon => self.weapon = self.weapon.filter(|weapon| *weapon != index),
            Key::Skill => {
                let bit = u32::try_from(index)
                    .ok()
                    .and_then(|index| 1_u32.checked_shl(index))
                    .unwrap_or(0);
                self.skills = if is_down {
                    self.skills | bit
                } else {
                    self.skills & !bit
                };
            }
            Key::Jump | Key::Crouch | Key::Way => {}
        }
    }
}

/// What keeps a character from doing what its player or its controller wants.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Bonds {
    /// Whether it cannot turn.
    pub cannot_turn: bool,
    /// Whether its keys stay as they are.
    pub keeps_keys: bool,
    /// Whether its keys to the sides stay as they are while it goes ahead.
    pub keeps_aside: bool,
}

/// The hands of a player. A recording can take over what they do.
#[derive(Debug, Clone, Default)]
pub struct Hands {
    /// The keys ahead and to the right that count.
    ways: [f64; 2],
    /// Where the player looks: the angle to the right of the x axis, up, and of the tilt.
    view: [f64; 3],
    /// Which way his body turns, to the right, in degrees. It only turns with his view when the mouse or a recording does.
    front: f64,
    /// How far his camera is turned to the right of his body, up, and to its right side, in degrees.
    lens: [f64; 3],
    /// How far his view is from where his mouse leads it, because something else has turned it: to the right and up, in degrees.
    drift: [f64; 2],
    /// How far something else than his mouse still turns it in his next frame: to the right and up, in degrees (+0x420 of the controller).
    pending: [f64; 2],
    /// Where his mouse led it last, if it has moved yet: to the right and up, in degrees.
    mouse: Option<[f64; 2]>,
    /// How many steps his mouse had gone to the right in his last frame.
    steps: f64,
    /// How much his mouse turned him in his last frame in which it did something, as the game counts that (`TurnAxis`, +0x9a4).
    turn: f64,
    /// Whether his mouse does nothing because something else aims for him.
    pub is_aimed: bool,
    /// Whether the player holds the keys for crouching and for jumping.
    held: [bool; 2],
    /// The keys for his weapons and abilities that he held last.
    grips: Grips,
    /// What plays the recording.
    deck: Deck,
    /// The recording that comes each time that the player appears, if there is one.
    first: Option<Arc<Track>>,
    /// Whether that one has gone over to the keys.
    has_broken: bool,
    /// What the player still has to do.
    deeds: Deeds,
}

impl Hands {
    /// Returns the hands of a player who repeats a recording each time that he appears, if there is one.
    pub fn new(first: Option<Arc<Track>>) -> Self {
        Self {
            first,
            ..Self::default()
        }
    }

    /// Notices which of the keys for crouching and for jumping the player presses or lets go, and tells whether he has just pressed the one
    /// for jumping. That one does not reach his character while nobody can see it (0x141137230, 0x1411372a0, 0x141134d70 and 0x141134dc0).
    pub fn touch(&mut self, keys: [bool; 2], is_hidden: bool) -> bool {
        let jumps = keys[JUMP] && !self.held[JUMP];
        for (key, held) in self.held.iter_mut().enumerate() {
            if *held != keys[key] && !(is_hidden && key == JUMP) {
                self.deeds.keys[key] = Some(keys[key]);
                self.deeds.jumps |= keys[key] && key == JUMP;
            }
            *held = keys[key];
        }
        jumps
    }

    /// Does the same for one key that he presses or lets go of, so that a press counts even if he lets go of it in the same frame.
    pub fn tap(&mut self, stroke: Stroke, is_hidden: bool) -> bool {
        let mut keys = self.held;
        match stroke.key {
            Key::Crouch => keys[CROUCH] = stroke.is_down,
            Key::Jump => keys[JUMP] = stroke.is_down,
            _ => return false,
        }
        self.touch(keys, is_hidden)
    }

    /// Does what the player wants, as far as nothing keeps him from it (0x14106db20 and 0x14106dc80), and returns how far up his mouse turns his
    /// view, in degrees (0x14106dbd0). His view only turns by that in [`Hands::swing`].
    pub fn press(&mut self, wish: &Wish, bonds: Bonds) -> f64 {
        let up = self.follow(wish);
        if !bonds.keeps_keys && !self.deck.moves() {
            let keeps_aside = bonds.keeps_aside && self.ways[0] == 1.0;
            let [ahead, aside] = wish.ways;
            self.ways = [ahead, if keeps_aside { self.ways[1] } else { aside }];
        }
        up
    }

    /// Notices how far his mouse has moved, unless that does nothing now, and returns how far up. No ability and no recording keeps his mouse from
    /// turning his view (0x14106dbd0 and 0x14106dd50).
    fn follow(&mut self, wish: &Wish) -> f64 {
        if self.is_aimed {
            self.ignore(wish);
            return 0.0;
        }
        self.turn = (wish.steps - self.steps) * SIMULATION.arena_hands.step;
        self.steps = wish.steps;
        let mouse = wish.view;
        let [_, last] = self
            .mouse
            .replace(mouse)
            .unwrap_or([self.view[0], self.view[1]]);
        mouse[1] - last
    }

    /// Notices where the mouse is without turning his view.
    pub fn ignore(&mut self, wish: &Wish) {
        let mouse = wish.view;
        self.steps = wish.steps;
        let [yaw, pitch] = self
            .mouse
            .replace(mouse)
            .unwrap_or([self.view[0], self.view[1]]);
        self.drift = [
            self.drift[0] + yaw - mouse[0],
            self.drift[1] + pitch - mouse[1],
        ];
    }

    /// Turns his view as far as his mouse and all else have turned it since the last frame, with his body and with the camera in his eyes, before
    /// anything else happens in a frame. That goes on while nobody can see him. He never looks straight up or down (0x142edf750, 0x142ed5750,
    /// 0x142e79440, and then 0x141139a20, 0x142edeed0 and 0x142af8400).
    pub fn swing(&mut self) {
        let [right, up] = std::mem::take(&mut self.pending);
        self.drift = [self.drift[0] + right, self.drift[1] + up];
        let [yaw, pitch] = self.mouse.unwrap_or([self.view[0], self.view[1]]);
        let ([right, up], most) = (self.drift, SIMULATION.arena_hands.steepest);
        let lean = (pitch + up).clamp(-most, most);
        self.drift[1] += lean - (pitch + up);
        self.view = [yaw + right, lean, self.view[2]];
        self.front = self.view[0];
        self.focus();
    }

    /// Returns the keys for his weapons and abilities that the player holds.
    pub fn grips(&self) -> Grips {
        self.grips
    }

    /// Notices that the player presses a key for his weapons and abilities or lets go of it, and tells whether that is new.
    pub fn grab(&mut self, stroke: Stroke) -> bool {
        let last = self.grips;
        self.grips.take(stroke);
        self.grips != last
    }

    /// Lets something turn his view up and to the right, which counts from the next time on that his view turns.
    pub fn jolt(&mut self, [up, right]: [f64; 2]) {
        self.pending = [self.pending[0] + right, self.pending[1] + up];
    }

    /// Forgets what would still turn his view, as the game does when the frame of his controller is over (0x142edd080).
    pub fn forget_jolts(&mut self) {
        self.pending = [0.0; 2];
    }

    /// Returns how much his mouse turned him in his last frame in which it did something, as the game counts that (0x14113ab20 and 0x14106dd50).
    pub fn swerve(&self) -> f64 {
        self.turn
    }

    /// Returns the keys that count.
    pub fn held(&self) -> Held {
        Held {
            ways: self.ways,
            led: self.deck.held(),
        }
    }

    /// Returns where the player looks.
    pub fn view(&self) -> [f64; 3] {
        self.view
    }

    /// Returns where the camera of the player looks. If something turns his view after his mouse in a frame, such as the aim assist, it only
    /// notices that at the end of the frame (0x14108e170 and 0x142af8400).
    pub fn camera(&self) -> [f64; 3] {
        let [aside, pitch, tilt] = self.lens;
        [self.front + aside, pitch, tilt]
    }

    /// Returns which way the body of the player turns, to the right, in degrees.
    pub fn front(&self) -> f64 {
        self.front
    }

    /// Lets the camera look where the player does. The game does that twice in a frame: after his mouse has turned his view (0x141139a20), and
    /// after everything else (0x142d51b00 and 0x142edf380).
    pub fn focus(&mut self) {
        let [yaw, pitch, tilt] = self.view;
        self.lens = [yaw - self.front, pitch, tilt];
    }

    /// Lets the camera in his eyes look somewhere without his body, until it takes his view again.
    pub fn cast(&mut self, [yaw, pitch, tilt]: [f64; 3]) {
        self.lens = [yaw - self.front, pitch, tilt];
    }

    /// Lets the player look somewhere at once, with his body and his camera. His mouse leads his view on from there (0x141047da0).
    pub fn look(&mut self, view: [f64; 3]) {
        self.turn(view);
        self.front = view[0];
        self.focus();
    }

    /// Lets the player look somewhere, which his body and his camera only notice later.
    pub fn turn(&mut self, view: [f64; 3]) {
        self.drift = [
            self.drift[0] + view[0] - self.view[0],
            self.drift[1] + view[1] - self.view[1],
        ];
        self.view = view;
    }

    /// Returns what plays the recording.
    pub fn deck(&self) -> &Deck {
        &self.deck
    }

    /// Returns what plays the recording, to change it.
    pub fn deck_mut(&mut self) -> &mut Deck {
        &mut self.deck
    }

    /// Returns what the player still has to do, once.
    pub fn deeds(&mut self) -> Deeds {
        std::mem::take(&mut self.deeds)
    }

    /// Lets the player look somewhere with his body, but not with his camera.
    pub fn face(&mut self, view: [f64; 3]) {
        self.turn(view);
        self.front = view[0];
    }

    /// Lets go of all keys and ends the recording, as a new life does.
    pub fn appear(&mut self, view: [f64; 3]) {
        self.end_track();
        self.ways = [0.0; 2];
        self.view = view;
        self.drift = self
            .mouse
            .map_or([0.0; 2], |[yaw, pitch]| [view[0] - yaw, view[1] - pitch]);
    }

    /// Hands over the first thing that the recording did with the keys for weapons and abilities, once.
    pub fn next_hold(&mut self) -> Option<Hold> {
        self.deck.next_hold()
    }

    /// Ends the recording, if one plays.
    pub fn end_track(&mut self) {
        if self.deck.plays() {
            self.deck.end();
            self.deck.turn_off();
        }
    }

    /// Begins the recording that comes each time that the player appears (0x14106d320).
    pub fn play_first(&mut self) {
        if let Some(track) = self.first.clone() {
            let step = self.deck.play(track, self.has_broken, self.view[0]);
            self.take_step(&step);
        }
    }

    /// Lets the recording go on for a frame, after the player has moved.
    pub fn go_on(&mut self, frame: f64, speed: Point, is_pushed: bool) {
        if self.deck.plays() {
            let step = self.deck.step(frame, self.view[0], speed, is_pushed);
            self.take_step(&step);
        }
    }

    /// Takes what the recording did.
    fn take_step(&mut self, step: &Step) {
        if let Some(view) = step.view {
            self.look(view);
        }
        self.ways = step.ways.unwrap_or(self.ways);
        self.deeds.is_turned |= step.view.is_some();
        self.deeds.is_led_to_jump |= step.jumps;
        self.deeds.moved = step.moved.or(self.deeds.moved);
        self.has_broken |= step.breaks;
    }
}
