//! A character that a player or the controller of a bot leads, as in KovaaKs (docs/porting-followup.md, C-107).
//!
//! Its middle is that of its capsule, which has room for its head too, because the game counts everything from there.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

pub mod hands;
mod leaper;
pub mod motion;
mod practice;
pub mod rig;
mod strides;
mod turned;

use super::crowd::Blocker;
use super::lean::Lean;
use super::passing::first;
use super::pilot::track::{Deck, Hold, Moved};
use super::pilot::{Act, Deeds, Held, Pilot};
use super::skills::Skills;
use super::stance::Stance;
use super::{Area, Run, Traveler};
use crate::SIMULATION;
use crate::clocks::Clock;
use crate::growth::takes;
use contracts::scenario::map::Map;
use contracts::scenario::profiles::{Character, Movement, Range};
use geometry::maths::Maths;
use geometry::mesh::Placement;
use geometry::space::{Point, Rotation};
use hands::{Bonds, Hands};
use logic::{Ledger, When};
use motion::{Motion, differ};
use physics::PHYSICS;
use physics::drag::rein;
use physics::ground::Way;
use physics::heights::dice::Dice;
use physics::obstacles::{Capsule, Form, Line, Obstacles};
use physics::walking::{Walls, lead, sight, way_through, weighed};
use practice::Spell;
use rig::{Rig, turn_of, view_of};
use strides::Strides;
use turned::Turned;

/// The places of the keys for crouching and for jumping, in the order in which the game looks at them.
const CROUCH: usize = 0;
/// See [`CROUCH`].
const JUMP: usize = 1;

/// How many numbers decide what others are told about a body ([`Figure::stamp`]): 6 of how it looks and crouches, 6 of its sizes, 2 points, 3 directions, and
/// 16 of how the physics moves it.
pub const NUMBERS: usize = 43;

/// The sizes of a character that only its game knows.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Sizes {
    /// The height of its body without its head, which is what gets lower while it crouches.
    pub trunk: f64,
    /// Its radius as it is written, also if that is below 0.
    pub radius: f64,
    /// Which part of that height it would have at the end of its way down.
    pub low: f64,
    /// How far its feet are below its middle for its controller.
    pub feet: f64,
    /// How far its eyes are ahead, to the right and up from its middle, or from that of its head if it has one.
    pub eyes: Point,
    /// The gap between its body and its head, if it has one.
    pub gap: Option<f64>,
    /// Whether it is a ball, which stays as high as it is.
    pub is_ball: bool,
    /// How far the middle of its body without its head is below its middle.
    pub lift: f64,
}

/// What a character got as the game looked for its profile (0x14106f7a0).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Gift {
    /// All that its profile says.
    #[default]
    All,
    /// Only the sizes with which a profile begins, because the scenario has none for the player, but lets the game put on his model anew as a run starts
    /// (`DisableCharacterSkinOverrides`, 0x1411df0b0).
    Sizes,
    /// Nothing, because the scenario has no profile for it. It keeps the body with which the game made it until it crouches (0x14105d270).
    Nothing,
}

/// What a character is.
pub struct Kind<'a> {
    /// The character on its map.
    traveler: Traveler<'a>,
    /// What it got from its profile.
    pub gift: Gift,
    /// Its sizes.
    pub sizes: Sizes,
    /// Its abilities as they are when it is new.
    pub skills: Skills,
}

impl<'a> Kind<'a> {
    /// Returns a character on a map. The height of its hitbox is that of its capsule, which holds its head too.
    pub fn new(
        character: &'a Character,
        sizes: Sizes,
        skills: Skills,
        map: &'a Map,
        obstacles: &'a Obstacles,
    ) -> Self {
        let mut starts = Vec::new();
        starts.extend([Area::default()]);
        Self {
            traveler: Traveler {
                character,
                patterns: &[],
                once: &[],
                pattern_time: Range::default(),
                starts,
                player: [0.0; 2],
                is_player: false,
                keeps_view: false,
                map,
                obstacles,
            },
            gift: Gift::All,
            sizes,
            skills,
        }
    }

    /// Returns it with only a part of what a profile gives.
    pub fn given(self, gift: Gift) -> Self {
        Self { gift, ..self }
    }

    /// Returns the character.
    pub fn character(&self) -> &'a Character {
        self.traveler.character
    }
}

/// Who leads a character.
pub enum Mind {
    /// The controller of a bot.
    Pilot(Box<Pilot>),
    /// A player.
    Player(Box<Hands>),
}

impl Mind {
    /// Returns the keys that it holds.
    pub fn held(&self) -> Held {
        match self {
            Self::Pilot(pilot) => pilot.held(),
            Self::Player(hands) => hands.held(),
        }
    }

    /// Returns where the character looks: the angle to the right of the x axis, up, and of its tilt, in degrees.
    pub fn view(&self) -> [f64; 3] {
        match self {
            Self::Pilot(pilot) => pilot.view(),
            Self::Player(hands) => hands.view(),
        }
    }

    /// Returns where the camera of the character looks, in the same way.
    pub fn camera(&self) -> [f64; 3] {
        match self {
            Self::Pilot(pilot) => pilot.camera(),
            Self::Player(hands) => hands.camera(),
        }
    }

    /// Returns which way the body of the character turns, to the right, in degrees.
    pub fn front(&self) -> f64 {
        match self {
            Self::Pilot(pilot) => pilot.view()[0],
            Self::Player(hands) => hands.front(),
        }
    }

    /// Lets the character look somewhere.
    pub fn look(&mut self, view: [f64; 3]) {
        match self {
            Self::Pilot(pilot) => pilot.look(view),
            Self::Player(hands) => hands.look(view),
        }
    }

    /// Lets the camera in its eyes look somewhere without its body.
    fn cast(&mut self, camera: [f64; 3]) {
        match self {
            Self::Pilot(pilot) => pilot.cast(camera),
            Self::Player(hands) => hands.cast(camera),
        }
    }

    /// Returns what plays its recordings.
    pub fn deck(&self) -> &Deck {
        match self {
            Self::Pilot(pilot) => pilot.deck(),
            Self::Player(hands) => hands.deck(),
        }
    }

    /// Returns what plays its recordings, to change it.
    pub fn deck_mut(&mut self) -> &mut Deck {
        match self {
            Self::Pilot(pilot) => pilot.deck_mut(),
            Self::Player(hands) => hands.deck_mut(),
        }
    }

    /// Lets its recorder write down in a list from now on when its step goes on or off.
    pub fn write_recorder_to(&mut self, switch: Ledger) {
        self.deck_mut().write_to(switch);
    }

    /// Lets its controller notice at once whether it stands.
    fn feel_ground(&mut self, stands: bool) {
        if let Self::Pilot(pilot) = self {
            pilot.feel_ground(stands);
        }
    }

    /// Hands over the first thing that its recording did with the keys for weapons and abilities, once.
    pub fn next_hold(&mut self) -> Option<Hold> {
        match self {
            Self::Pilot(pilot) => pilot.next_hold(),
            Self::Player(hands) => hands.next_hold(),
        }
    }

    /// Hands over the first thing that its controller or the ends of its recordings still do to its keys for crouching and for jumping, once.
    fn next_act(&mut self) -> Option<Act> {
        match self {
            Self::Pilot(pilot) => pilot.next_act(),
            Self::Player(_) => None,
        }
    }

    /// Ends the recording, if one plays.
    fn end_track(&mut self, now: f64, dice: &mut Dice) {
        match self {
            Self::Pilot(pilot) => pilot.end_track(now, dice),
            Self::Player(hands) => hands.end_track(),
        }
    }

    /// Begins the recording that comes each time that the character appears, if there is one.
    pub fn play_first(&mut self, now: f64, dice: &mut Dice) {
        match self {
            Self::Pilot(pilot) => pilot.play_first(now, dice),
            Self::Player(hands) => hands.play_first(),
        }
    }

    /// Returns what the character still has to do, once.
    fn deeds(&mut self) -> Deeds {
        match self {
            Self::Pilot(pilot) => pilot.deeds(),
            Self::Player(hands) => hands.deeds(),
        }
    }
}

/// A character.
pub struct Figure<'a> {
    /// What it is.
    pub kind: &'a Kind<'a>,
    /// Who leads it.
    pub mind: Mind,
    /// Its body.
    run: Run<'a>,
    /// Whether it never got a size, so that it has the body with which the game made it (0x14105d270).
    is_raw: bool,
    /// How far down it is while it crouches.
    stance: Stance,
    /// Which part of its height it had when it last moved down or up.
    share: f64,
    /// How it moves now.
    movement: Movement,
    /// What its abilities do to it.
    spell: Spell,
    /// Its abilities.
    skills: Skills,
    /// Whether it is stunned.
    is_stunned: bool,
    /// Whether its eyes stay level because its camera is behind it.
    pub is_level: bool,
    /// What holds a camera behind it.
    pub rig: Rig,
    /// How a place or a teleporter leans its body, if nothing else has turned it since then.
    lean: Lean,
    /// How it was turned as somebody asked for that last.
    turned: Turned,
    /// The factors for its highest speed and its acceleration that come from its weapons and from hits.
    burden: [f64; 2],
    /// Whether it wanted to hold its keys for crouching and for jumping when it was asked last.
    wanted: [bool; 2],
    /// Whether it holds them.
    held: [bool; 2],
    /// Whether a recording holds them.
    is_led: bool,
    /// When it was put where it appeared.
    born: f64,
    /// Whether nothing touches it, so that it does not move, because it is dead or only just comes back.
    is_away: bool,
    /// Whether it is dead, so that it has no way of moving.
    is_dead: bool,
    /// Whether its jump key does nothing yet because it has only just appeared.
    is_barred: bool,
    /// Whether its controller has not led it yet since it appeared.
    is_fresh: bool,
    /// How much health its abilities have given it since that was asked last.
    gained: f64,
    /// The chances of its body and its abilities.
    dice: Dice,
    /// The bodies of others that it cannot move through.
    crowd: Vec<Line>,
    /// Its way among all that is solid, if it moves as a capsule there.
    strides: Strides,
    /// How wide and how high it is, compared to what is written for it. It keeps that when it becomes another bot and when it appears again
    /// (0x142b9bb20).
    scale: [f64; 2],
    /// The scale that the body of its capsule has got last (0x142e8a520).
    grown: [f64; 2],
    /// The level speed that pushes add to its own in its next frame.
    urged: [f64; 2],
    /// The level speed that something gives it in its next frame instead of its own.
    tossed: Option<[f64; 2]>,
    /// Whether nothing pulls it down in the next part of its fall, because its keys lead it up or down (+0xba4 of its movement).
    is_light: bool,
    /// Where its keys lead it in its next frame.
    path: Option<Path>,
    /// When it takes the highest speed for its keys next.
    pace: f64,
    /// Whether it stood on the ground as its keys last did something, while somebody could see and touch it (`bLastOnGround`, +0xd99). A new life
    /// does not change that.
    stood: bool,
    /// Whether something has hit it since that was asked last while that had changed.
    is_shaken: bool,
    /// What the physics and others know of how its body moves.
    motion: Motion,
    /// Where its parts write their timers down, such as when it tries again to stand up because there was no room for that.
    ledger: Ledger,
}

/// Where the keys of a character led when its game asked for them (0x14106ce50).
#[derive(Debug, Clone, Copy)]
struct Path {
    /// The parts of its directions ahead and to the right.
    ways: [f64; 2],
    /// Where its keys for jumping and crouching lead it if it flies along its view: 1 for up, -1 for down, and 0 for neither or both.
    up: f64,
    /// The directions ahead, to the right and up along which they lead: those of its camera if it flies along its view, and otherwise those of
    /// its body.
    sight: [[f64; 3]; 3],
}

impl<'a> Figure<'a> {
    /// Returns a character that is not there yet, in a game with frames of some length. Its parts write their timers down in a list.
    pub fn new(kind: &'a Kind<'a>, mind: Mind, beat: f64, seed: u64, ledger: Ledger) -> Self {
        let mut run = Run::new(&kind.traveler, 0, None);
        let mut skills = kind.skills.clone();
        skills.write_to(&ledger);
        run.keep_time(beat);
        run.body.wait_for_most();
        let strides = Strides::new(run.middle());
        let motion = Motion::new(run.middle(), Rotation::from_degrees(0.0, 0.0, mind.front()));
        let mut figure = Self {
            kind,
            mind,
            run,
            is_raw: kind.gift == Gift::Nothing,
            stance: Stance::default(),
            share: 1.0,
            movement: kind.character().movement.clone(),
            spell: Spell::default(),
            skills,
            is_stunned: false,
            is_level: false,
            lean: Lean::default(),
            turned: Turned::default(),
            rig: Rig::default(),
            burden: [1.0; 2],
            wanted: [false; 2],
            held: [false; 2],
            is_led: false,
            born: 0.0,
            is_away: true,
            is_dead: true,
            is_barred: true,
            is_fresh: true,
            gained: 0.0,
            dice: Dice(seed),
            crowd: Vec::new(),
            strides,
            scale: [1.0; 2],
            grown: [1.0; 2],
            urged: [0.0; 2],
            tossed: None,
            is_light: false,
            path: None,
            ledger,
            pace: kind.character().movement.pace,
            stood: false,
            is_shaken: false,
            motion,
        };
        figure.shrink();
        if kind.gift == Gift::All {
            figure
                .run
                .climb
                .draw_jump(&figure.movement, &mut figure.dice);
        } else {
            figure
                .run
                .climb
                .begin_jumps(SIMULATION.zones_figure.first_jump);
        }
        let soars = figure.soars();
        figure.mind.feel_ground(!soars);
        figure
    }

    /// Returns where its middle is.
    pub fn middle(&self) -> Point {
        self.run.middle()
    }

    /// Returns how wide and how high it is, compared to what is written for it.
    pub fn scale(&self) -> [f64; 2] {
        self.scale
    }

    /// Gets another size around its middle, and tells whether that is a new one. It does not move, so that its feet can be in the floor until it
    /// moves again (0x142b9a570). The bodies in the physics only follow if it is another one than before by enough (0x142e8a520).
    pub fn resize(&mut self, scale: [f64; 2]) -> bool {
        let is_new = scale != self.scale;
        let follows_all = self.follows_all();
        self.scale = scale;
        if takes(self.grown, scale, follows_all) {
            self.grown = scale;
        }
        self.skills.resize(scale, follows_all);
        is_new
    }

    /// Tells whether its bodies follow each change of its size, however small it is.
    pub fn follows_all(&self) -> bool {
        !self.movement.rules.sweeps
    }

    /// Lets the body of its capsule have the size that it has now, which happens whenever the game gives that a height, unless it is too low for its width
    /// (0x141073510 and 0x142b26770).
    fn grow(&mut self) {
        if self.is_high() {
            self.grown = self.scale;
        }
    }

    /// Tells whether its body without its head is not too low for its width. The game multiplies and compares numbers of 32 bits for that (0x141073510).
    fn is_high(&self) -> bool {
        let Sizes { trunk, radius, .. } = self.kind.sizes;
        trunk as f32 * self.share as f32 >= radius as f32 * 2.0
    }

    /// Returns a place on it that is this far from its middle at its written size while it stands upright.
    fn place(&self, away: Point) -> Point {
        let [width, height] = self.scale;
        self.middle() + self.tilted(away.scaled(Point::new(width, width, height)))
    }

    /// Returns the direction on the map to which its body turns.
    fn front_way(&self) -> [f64; 2] {
        self.turned.at(self.mind.front()).way
    }

    /// Returns how its body is turned (+0x290 of the character).
    pub fn turn(&self) -> Rotation {
        if self.lean.is_aslant() {
            self.turned.leaning(self.mind.front(), self.lean)
        } else {
            self.turned.at(self.mind.front()).body
        }
    }

    /// Returns how its body leans.
    pub(crate) fn lean(&self) -> Lean {
        self.lean
    }

    /// Tells whether its body does not stand upright.
    pub fn is_aslant(&self) -> bool {
        self.lean.is_aslant()
    }

    /// Returns a way from its middle to something that hangs on its body, from what it is while the body stands upright.
    pub fn tilted(&self, away: Point) -> Point {
        if self.lean.is_aslant() {
            self.lean.tilt(self.front_way(), away)
        } else {
            away
        }
    }

    /// Returns where its eyes are. They turn with it, get lower with its head while it crouches (0x141060dd0, 0x141061940,
    /// 0x141060350 and 0x14104ea50 in KovaaKs), and hang on its capsule, so that its size counts for them too.
    pub fn eyes(&self) -> Point {
        if self.is_raw {
            return self.place(Point::new(0.0, 0.0, SIMULATION.zones_figure.first_eyes));
        }
        let sizes = &self.kind.sizes;
        let (sin, cos) = self.mind.front().to_radians().sine_cosine();
        let Point { x, y, z } = sizes.eyes;
        let [_, height] = self.size();
        let height = if sizes.is_ball { sizes.trunk } else { height };
        let crown = sizes.gap.map_or(0.0, |gap| (height + gap) / 2.0);
        self.place(Point::new(x * cos - y * sin, x * sin + y * cos, z + crown))
    }

    /// Returns how far its eyes are from where they usually are while what holds them on its capsule is lifted. Its size counts for that too
    /// (0x14105d270).
    pub fn lifted(&self, lift: f64) -> Point {
        let [_, height] = self.scale;
        self.tilted(Point::new(0.0, 0.0, lift * height))
    }

    /// Returns where the middle of its body without its head is.
    pub fn trunk(&self) -> Point {
        self.place(Point::new(0.0, 0.0, -self.kind.sizes.lift))
    }

    /// Returns how wide and how high its body without its head is at its written size.
    pub fn size(&self) -> [f64; 2] {
        let trunk = self.kind.sizes.trunk;
        [
            self.kind.character().hitbox.radius * 2.0,
            trunk - self.run.lower,
        ]
    }

    /// Returns which part of its height it has while it crouches, also if it is too wide for that. It keeps that when it becomes another bot,
    /// until it moves down or up again (+0xda0, 0x141065d70 and 0x141065ef0).
    pub fn share(&self) -> f64 {
        self.share
    }

    /// Returns the same for its shapes, if these ever got a size.
    pub fn fitted(&self) -> Option<f64> {
        (!self.is_raw).then_some(self.share)
    }

    /// Returns whether it wants to hold its keys for crouching and for jumping.
    pub fn wanted(&self) -> [bool; 2] {
        self.wanted
    }

    /// Returns its speed.
    pub fn speed(&self) -> Point {
        self.run.speed()
    }

    /// Returns the square of its speed in the numbers of 32 bits of the game, whose rounding makes it a bit more or less after each frame on the
    /// ground or on its wings.
    pub fn speed_square(&self) -> f64 {
        let Point { x, y, z } = self.run.speed() + self.strides.slip();
        let [x, y, z] = [x, y, z].map(|axis| axis as f32);
        f64::from(x * x + y * y + z * z)
    }

    /// Returns its highest speed with all that changes it now.
    pub fn own_speed(&self) -> f64 {
        self.run.body.most(&self.movement)
    }

    /// Tells whether it stands on something, which nobody without a way of moving does (0x142b39c90).
    pub fn stands(&self) -> bool {
        self.run.climb.stands && !self.is_dead
    }

    /// Tells whether its way of moving is falling, which flying is not, and nobody without a way of moving does (0x142b399f0).
    pub fn falls(&self) -> bool {
        !self.run.climb.stands && self.movement.flight.is_none() && !self.is_dead
    }

    /// Returns which part of the way down to its crouch was behind it at its last step.
    pub fn depth(&self) -> f64 {
        self.stance.lowered()
    }

    /// Tells what keeps it from doing what it wants.
    pub fn bonds(&self) -> Bonds {
        Bonds {
            cannot_turn: self.spell.cannot_turn || self.is_stunned,
            keeps_keys: self.spell.keeps_keys || self.is_stunned,
            keeps_aside: self.spell.keeps_aside(),
        }
    }

    /// Tells whether nobody can see or touch it.
    pub fn is_away(&self) -> bool {
        self.is_away
    }

    /// Returns how fast it gets faster as it falls.
    pub fn gravity(&self) -> f64 {
        self.movement.gravity
    }

    /// Returns its body if others cannot move through it. Nobody can touch it while it is away.
    pub fn blocker(&self) -> Option<Blocker> {
        (!self.is_hidden()).then(|| self.motion.of(self.body().into(), self.speed()))
    }

    /// Tells whether something has put it somewhere, and nobody has asked for that yet.
    pub fn is_put(&self) -> bool {
        self.motion.is_put()
    }

    /// Returns all numbers that decide what others are told about its body, and what is so about it, as bits. They do not contain what its kind says.
    pub fn stamp(&self) -> ([f64; NUMBERS], u32) {
        let [yaw, pitch, roll] = self.mind.view();
        let ([wide, high], [grown, tall], [radius, half]) =
            (self.scale, self.grown, self.strides.size);
        let (middle, speed) = (self.middle(), self.speed());
        let [ahead, right, up] = self.lean.directions();
        let (turn, [place, drift, spin, told]) = self.motion.numbers();
        let numbers = [
            yaw,
            pitch,
            roll,
            self.mind.front(),
            self.share,
            self.run.lower,
            wide,
            high,
            grown,
            tall,
            radius,
            half,
            middle.x,
            middle.y,
            middle.z,
            speed.x,
            speed.y,
            speed.z,
            ahead.x,
            ahead.y,
            ahead.z,
            right.x,
            right.y,
            right.z,
            up.x,
            up.y,
            up.z,
            turn.x,
            turn.y,
            turn.z,
            turn.w,
            place.x,
            place.y,
            place.z,
            drift.x,
            drift.y,
            drift.z,
            spin.x,
            spin.y,
            spin.z,
            told.x,
            told.y,
            told.z,
        ];
        let facts = [
            self.is_raw,
            self.is_hidden(),
            self.stands(),
            self.movement.rules.sweeps,
        ];
        let facts = facts.into_iter().enumerate();
        (
            numbers,
            facts.fold(0, |all, (place, is_so)| all | u32::from(is_so) << place),
        )
    }

    /// Returns where something has put it since that was asked last, and how it was turned there, if something has.
    pub fn hear_put(&mut self) -> Option<(Point, Rotation)> {
        self.motion.hear_put()
    }

    /// Lets the physics move its body after a movement in a frame of the game with a length, by which others find out how fast that was.
    pub fn settle(&mut self, frame: f64) {
        self.motion.step(self.middle(), self.turn(), frame);
    }

    /// Is put where it is now at once, as it is turned now, which is neither a way nor a turn for the physics (0x142e748f0).
    fn be_put(&mut self) {
        self.motion.jump(self.middle(), self.turn());
    }

    /// Is made somewhere, where its body is from the start, so that the physics knows no way to there (0x141034450).
    pub fn be_made(&mut self, place: Point) {
        self.put(place);
        self.be_put();
    }

    /// Notices that it has turned from somewhere to aim, unless it already was turned like that. The game puts its body there, so the physics forgets
    /// how it has moved since its last step too (0x14103a900 and 0x141026d40).
    pub fn aim_from(&mut self, turn: Rotation) {
        if differ(turn, self.turn()) {
            self.be_put();
        }
    }

    /// Tells it whether it moves through all others, for which a map also has fewer zones.
    pub fn loosen(&mut self, is_loose: bool) {
        self.strides.is_loose = is_loose;
    }

    /// Tells it about the bodies with flat sides that it cannot move through, each with its form, its place and how it moves.
    pub fn meet_trunks<'b>(
        &mut self,
        trunks: impl Iterator<Item = (Form<'b>, Placement, Blocker)>,
    ) {
        self.strides.meet_trunks(trunks);
    }

    /// Tells it about the others that it cannot move through.
    pub fn meet(&mut self, others: impl Iterator<Item = Blocker>) {
        self.crowd.clear();
        if self.movement.rules.sweeps {
            self.strides.meet(others);
            return;
        }
        self.strides.others.clear();
        if let Some(own) = self.blocker() {
            self.crowd
                .extend(others.filter_map(|other| other.wall_for(&own)));
        }
        if !self.crowd.is_empty() {
            self.run.body.free = 0.0;
        }
    }

    /// Returns when its capsule first touched a body in the last frame of its game, if it moves as one: on which of its ways, and after which
    /// part of that. It comes to what it passes in this order, before it leaves anything and comes to the rest (0x142b7b730). Only the ways count on
    /// which a search finds the body.
    pub fn passes(&self, corners: &[Point], finds: impl Fn(&Way) -> bool) -> Option<(usize, f64)> {
        first(self.strides.ways.iter().copied(), |way| {
            way.touches(corners).filter(|_| finds(way))
        })
    }

    /// Forgets these ways, as soon as everything has noticed them.
    pub fn forget_ways(&mut self) {
        self.strides.ways.clear();
    }

    /// Returns how much health its abilities have given it, once.
    pub fn gained(&mut self) -> f64 {
        std::mem::take(&mut self.gained)
    }

    /// Goes away as it dies (0x141065350).
    pub fn leave(&mut self, now: f64) {
        self.press(JUMP, false, false, now);
        self.is_away = true;
        self.halt_all();
    }

    /// Loses its way of moving, its speed and its gravity, as its controller wants after a death (0x14102a1f0). Who had come back at once by then
    /// gets the first one back in the first frame in which it uses its keys, or a little after it is there if it flies along its view, and its
    /// gravity only at that time ([`Figure::land`]). As it loses its way of moving, it forgets at once what waited to push it (0x142b46a60 and 0x141043d50).
    pub fn halt_all(&mut self) {
        if !self.is_dead {
            self.forget_pushes();
        }
        self.is_dead = true;
        self.run.climb.stands = false;
        self.movement.gravity = 0.0;
        self.mind.feel_ground(false);
        self.stand_still();
    }

    /// Is led by its controller in a frame, which may use its keys. The first time, these already lead it in this frame. Unless it flies along its
    /// view, it then walks, also if it has no way of moving or falls by now (0x1410392f0).
    pub fn be_led(&mut self, uses_keys: bool) {
        if self.is_fresh && uses_keys {
            if !self.stands() && !self.soars() {
                self.is_dead = false;
                self.walk_again();
            }
            self.path = Some(self.path());
        }
        self.is_fresh = false;
    }

    /// Returns where its keys lead it now.
    fn path(&self) -> Path {
        let [crouches, jumps] = self.held.map(|is_held| f64::from(u8::from(is_held)));
        Path {
            ways: self.mind.held().ways,
            up: jumps - crouches,
            sight: if self.soars() {
                self.sight()
            } else {
                self.stand()
            },
        }
    }

    /// Returns the directions of its body ahead, to the right and up.
    fn stand(&self) -> [[f64; 3]; 3] {
        self.lean.axes(self.front_way()).map(Point::axes)
    }

    /// Gets its gravity back, also if a dash without weight has begun by then, and its way of flying if that follows its view (offsets 157 and 234
    /// of the Blueprint `FPSCharacter`).
    pub fn land(&mut self) {
        self.movement.gravity = self.kind.character().movement.gravity;
        self.is_dead &= !self.soars();
        self.movement.flight = self.kind.character().movement.flight;
    }

    /// Tells whether it is somebody who flies along its view.
    fn soars(&self) -> bool {
        let flight = self.kind.character().movement.flight;
        flight.is_some_and(|flight| flight.whole.is_some())
    }

    /// Tells whether its keys for crouching and jumping lead it down and up.
    fn flies(&self) -> bool {
        self.kind.character().movement.flight.is_some()
    }

    /// Ends the recording that plays, if there is one.
    pub fn end_track(&mut self, now: f64) {
        self.mind.end_track(now, &mut self.dice);
        self.notice_end();
        self.use_keys(now);
    }

    /// Notices that a recording has ended, if one has (0x141044070).
    fn notice_end(&mut self) {
        if let Some(stands) = self.mind.deck_mut().land() {
            self.resume(stands);
        }
    }

    /// Tells whether a recording plays after which it would look for a floor.
    pub fn can_end_track(&self) -> bool {
        self.mind.deck().plays() && self.movement.rules.sweeps
    }

    /// Lets what plays its recording know whether a floor would carry it if that ended now.
    pub fn feel_floor(&mut self) {
        let floor = self.finds_floor();
        self.mind.deck_mut().feel(floor);
    }

    /// Becomes another bot of a rotation, or the same one anew, which has abilities of its own (0x14106f7a0). It keeps what its controller knows about
    /// them, and the last ones are still there for a moment.
    pub fn turn_into(&mut self, kind: &'a Kind<'a>, now: f64) {
        let (middle, [_, half]) = (self.middle(), self.strides.size);
        let girth = self.kind.character().hitbox.radius;
        self.kind = kind;
        self.run.turn_into(&kind.traveler);
        self.movement = kind.character().movement.clone();
        self.run.climb.draw_jump(&self.movement, &mut self.dice);
        self.skills.turn_into(&kind.skills, girth, &self.ledger);
        self.skills.keep_time(self.run.beat);
        self.skills.resize(self.scale, self.follows_all());
        self.begin_skills(now);
        self.is_raw = false;
        self.shrink();
        self.grow();
        if self.movement.rules.sweeps {
            let up = if self.is_high() {
                self.run.half() - half
            } else {
                0.0
            };
            self.stand_anew(middle + Point::new(0.0, 0.0, up));
        }
        self.bar(self.is_barred);
        let soars = self.soars();
        self.mind.feel_ground(!soars);
    }

    /// Becomes another bot of a rotation whose character has no profile. So it stays as it is, and only its controller is another one (0x14106f7a0).
    pub fn change_leader(&mut self, kind: &'a Kind<'a>) {
        self.kind = kind;
        self.skills.change_leader(&kind.skills, &self.ledger);
    }

    /// Lets its jump key do nothing for now, or lets it work again.
    pub fn bar(&mut self, is_barred: bool) {
        self.is_barred = is_barred;
        if let Some(key) = &mut self.movement.jump_key {
            key.blocked = [if is_barred { f64::INFINITY } else { 0.0 }; 2];
        }
    }

    /// Loses its speed, of which others only hear when its next movement is over (offsets 1849 and 5329 of the Blueprint `FPSCharacter` and 0x141070a60).
    pub fn stop(&mut self) {
        self.run.body.speed = [0.0; 2];
        self.run.climb.speed = 0.0;
    }

    /// Loses its speed, of which others hear at once (0x140f0f8b0).
    pub fn stand_still(&mut self) {
        self.stop();
        self.motion.tell(Point::default());
    }

    /// Is as new again, before it has a place (0x141070a60, 0x141070d10 and 0x141073910). It keeps the jumps that it had left in the air,
    /// and what its abilities know, but forgets what waited to push it (0x1410422a0). Who crouched as it died tries to stand up there, where it still
    /// is, before it gets a place. From then on it walks, or flies along its view, but it has no weight until it is put to a place ([`Figure::come`]).
    pub fn renew(
        &mut self,
        is_first: bool,
        now: f64,
        lift: f64,
        is_free: impl Fn(Point, Point) -> bool,
    ) {
        self.end_track(now);
        if is_first {
            self.run.climb.begin_first(now);
        } else {
            self.run.climb.begin_again(&self.movement, now);
        }
        if self.run.climb.is_low {
            self.stand_up(now, lift, is_free);
            (self.held[CROUCH], self.wanted[CROUCH]) = (false, false);
        }
        self.bar(true);
        self.is_dead = false;
        self.movement.flight = self.kind.character().movement.flight;
        self.movement.gravity = 0.0;
        self.stop();
        self.forget_pushes();
        if self.movement.rules.sweeps {
            self.begin_to_walk();
        }
        self.refill_skills(now);
    }

    /// Is put to a place, where nobody can touch it yet (0x141064600).
    pub fn come(&mut self, place: Point, now: f64) {
        self.run.put(place);
        self.be_put();
        self.free();
        self.is_fresh = true;
        self.born = now;
    }

    /// Is free again from all that its abilities do to it.
    fn free(&mut self) {
        self.spell = Spell::default();
        self.movement.gravity = self.kind.character().movement.gravity;
    }

    /// Is there again. Who moves as a capsule stays exactly where it was put, also if that is in something solid, until it moves (0x141064600).
    pub fn show(&mut self) {
        self.is_away = false;
        self.stop();
        if !self.movement.rules.sweeps {
            self.run.settle();
        }
    }

    /// Returns the step to the first free place for its capsule somewhere else, among the others that it knows. One whose life has not begun yet tries more
    /// places (0x142d45350).
    pub fn free_step(&self, capsule: &Capsule, is_new: bool) -> Option<Point> {
        self.run
            .traveler
            .obstacles
            .free_step(capsule, self.strides.all_others(), is_new)
    }

    /// Is put to a place at once among the bodies of others, and is still there. Who moves as a capsule and stood goes on standing if there is
    /// a floor (0x1410752b0 and 0x142b3be40).
    pub fn jump_to(&mut self, place: Point) {
        let stood = self.movement.rules.sweeps && self.run.climb.stands;
        let stands = stood && self.stands_at(place);
        self.stand_still();
        self.run.put(place);
        self.be_put();
        self.run.climb.stands = stands;
        self.run.look();
    }

    /// Gets another speed in place of its own in its next frame, as by dashes and jump pads, unless it has no way of moving. A speed of exactly 0
    /// is none, and only takes away the one that it was to get before (0x14106f620, 0x142b3a260 and 0x141042fa0).
    pub fn throw(&mut self, speed: Point) {
        if self.is_dead {
            return;
        }
        if speed == Point::default() {
            (self.tossed, self.run.climb.thrown) = (None, None);
            return;
        }
        self.tossed = Some([speed.x, speed.y]);
        self.run.throw_next(speed);
    }

    /// Gets some speed on top of its own in its next frame, unless it has no way of moving (0x141041090, 0x142b2d290,
    /// docs/porting-followup.md, C-009).
    pub fn push(&mut self, speed: Point) {
        if !self.is_dead {
            let [x, y] = self.urged;
            self.urged = [x + speed.x, y + speed.y];
            self.run.climb.urged += speed.z;
        }
    }

    /// Takes the speed that pushes and launches give it in this frame (0x142b3c470). A launch counts instead of all others, and takes
    /// away the way of flying of who flies along its view.
    fn be_urged(&mut self) {
        let own = &mut self.run.body.speed;
        let [x, y] = std::mem::take(&mut self.urged);
        *own = [own[0] + x, own[1] + y];
        if let Some(tossed) = self.tossed.take() {
            *own = tossed;
        }
    }

    /// Holds the keys for crouching and jumping as a recording does. When that is over, it takes them as they are wanted (0x1410643f0,
    /// 0x141064420).
    fn follow(&mut self, now: f64) {
        if let Some(led) = self.mind.held().led {
            self.held = led;
            self.is_led = true;
        } else if std::mem::take(&mut self.is_led) {
            self.match_keys(now);
        }
    }

    /// Holds its keys for crouching and jumping as they are wanted (0x1410643f0 and 0x141064420).
    fn match_keys(&mut self, now: f64) {
        for key in [CROUCH, JUMP] {
            let wanted = self.wanted[key];
            if wanted != self.held[key] {
                self.press(key, wanted, wanted, now);
            }
        }
    }

    /// Lets everything happen to its keys for crouching and jumping that its controller and the ends of its recordings want, one after the other.
    fn use_keys(&mut self, now: f64) {
        while let Some(act) = self.mind.next_act() {
            match act {
                Act::Press(key, is_held) => self.press(key, is_held, is_held, now),
                Act::Lead(is_led) => {
                    self.is_led = is_led;
                    self.held = self.held.map(|is_held| is_held && !is_led);
                }
                Act::Match => self.match_keys(now),
            }
        }
    }

    /// Presses one of these keys or lets go of it. That only has an effect later while something keeps its keys as they are, if that is a
    /// recording. It may let go of a key that it has just pressed.
    fn press(&mut self, key: usize, is_held: bool, was_pressed: bool, now: f64) {
        self.wanted[key] = is_held;
        if self.is_led || self.bonds().keeps_keys || (is_held && !self.can_hold(key)) {
            return;
        }
        self.held[key] = is_held;
        if key == JUMP && was_pressed {
            self.leap(now);
        }
    }

    /// Tells whether pressing one of these keys does anything. The one for crouching does nothing for who cannot crouch (0x141402c30).
    fn can_hold(&self, key: usize) -> bool {
        key != CROUCH || self.kind.character().movement.crouch.low.is_some()
    }

    /// Jumps between two frames, because its key was pressed just now (0x14106de40, 0x14106c810). Who flies uses its keys once more by that. All of
    /// this also goes on while it is dead and until it is there again: who has no way of moving uses up a jump in the air by that, and who flies
    /// may get one again.
    fn leap(&mut self, now: f64) {
        if self.flies() {
            self.held[JUMP] = true;
            self.hold();
            self.use_wings(now);
            return;
        }
        self.run.climb.stoops = self.held[CROUCH];
        let up = self.run.climb.leap(&self.movement, now, &mut self.dice);
        self.jump(up);
    }

    /// Jumps in its next frame with some speed up. On the ground, who keeps its speed as it lands also keeps the one that leads up or down, and it
    /// draws the speed of its next jump. In the air, its speed also turns to the way of its keys (0x14106e900).
    fn jump(&mut self, up: Option<f64>) {
        let Some(up) = up else { return };
        let Some(part) = self.run.climb.turn.take() else {
            self.run.climb.draw_jump(&self.movement, &mut self.dice);
            let own = self.kept_speed();
            let kept = if self.movement.rules.keeps_fall {
                own.z
            } else {
                0.0
            };
            self.throw(Point::new(own.x, own.y, up + kept));
            return;
        };
        let own = self.run.body.speed;
        let [ahead, right, _] = self.stand();
        let level = [ahead, right].map(|[x, y, _]| [x, y]);
        self.run
            .body
            .turn_to(&self.movement, self.mind.held().ways, level, part);
        let [x, y] = std::mem::replace(&mut self.run.body.speed, own);
        self.throw(Point::new(x, y, up));
    }

    /// Returns the directions of its camera ahead, to the right and up (0x14106ce50).
    fn sight(&self) -> [[f64; 3]; 3] {
        let view = self.camera();
        let [_, _, tilt] = view;
        if tilt == 0.0 {
            return directions(view);
        }
        turn_of(view).axes().map(Point::axes)
    }

    /// Forgets all that waits to change its speed in its next frame (0x1410422a0 and 0x142b325c0).
    fn forget_pushes(&mut self) {
        (self.urged, self.tossed) = ([0.0; 2], None);
        let climb = &mut self.run.climb;
        (climb.urged, climb.thrust, climb.thrown) = (0.0, 0.0, None);
    }

    /// Moves for a frame of its game that begins now, as its keys led it at the end of the last one, unless a recording puts it somewhere.
    /// What should change its speed by then waits for the end of the recording. While nobody can touch it, it only moves if it falls, and nothing is
    /// in its way then (0x141045dc0 and 0x141045bf0).
    pub fn travel(&mut self, now: f64) {
        let path = self.path.take();
        self.strides.ways.clear();
        if self.is_dead {
            self.rest();
            return;
        }
        if self.mind.deck().leads() {
            return;
        }
        let path = path.unwrap_or_else(|| Path {
            ways: [0.0; 2],
            up: 0.0,
            sight: self.stand(),
        });
        self.look();
        if self.mind.deck().places() {
            self.wait(now, path);
        } else {
            self.go(now, path);
        }
    }

    /// Stays where it is for a frame of its game, because it has no way of moving. All that waits to change its speed is over then. Its own frames
    /// go on, which bring back the speed that it had after the last one (0x142b3c470 and 0x141042480).
    fn rest(&mut self) {
        self.strides.forget();
        let count = self.run.begin_ticks();
        self.run.recall_speed();
        for _ in 0..count {
            self.run.begin_tick();
            self.forget_pushes();
        }
        self.run.end_ticks();
        self.run.show_speed();
    }

    /// Moves for all of its own frames in one of its game that begins now.
    fn go(&mut self, now: f64, path: Path) {
        let count = self.run.begin_ticks();
        self.run.recall_speed();
        for _ in 0..count {
            self.run.begin_tick();
            self.tick(now, path);
            self.motion.tell(self.speed());
            self.bump(now + self.run.beat);
        }
        self.run.end_ticks();
        self.run.show_speed();
    }

    /// Has no way of moving of its own for a frame of its game that begins now, because of a recording with places that leaves its movement
    /// alone. It stays where it is, and what pushes it only changes its speed. A launch or a push off the floor makes it fall for the rest of
    /// this frame. After that, it moves as before (0x141045dc0, 0x141043100, 0x1410410f0 and 0x141042fa0).
    fn wait(&mut self, now: f64, path: Path) {
        let own = (self.run.climb.stands, self.movement.flight);
        self.run.climb.stands = self.mind.deck().stands();
        let mut falls = false;
        let count = self.run.begin_ticks();
        self.run.recall_speed();
        for _ in 0..count {
            self.run.begin_tick();
            falls = falls || self.takes_off();
            if falls {
                self.tick(now, path);
                self.bump(now + self.run.beat);
            }
            self.motion.tell(self.speed());
        }
        self.run.end_ticks();
        self.run.show_speed();
        (self.run.climb.stands, self.movement.flight) = own;
    }

    /// Gets the speed of pushes and of a launch while it has no way of moving of its own, and tells whether it falls from now on.
    fn takes_off(&mut self) -> bool {
        let is_launched = self.is_launched();
        let out = self.strides.out();
        let climb = &mut self.run.climb;
        let (stood, speed) = (climb.stands, climb.speed + climb.urged + climb.thrust);
        climb.heave(&self.movement);
        climb.speed = speed;
        self.tossed = self.tossed.filter(|_| is_launched);
        if let Some(([up, _], [x, y])) = climb.thrown.take().zip(self.tossed) {
            let away = out.map_or(f64::INFINITY, |out| Point::new(x, y, up).dot(out));
            climb.stands &= away < PHYSICS.walking.leaves;
            climb.speed = up;
        }
        let falls = !climb.stands && (stood || is_launched);
        self.be_urged();
        if falls && self.soars() {
            self.movement.flight = None;
        }
        falls
    }

    /// Looks for what is around it, unless it moves as a capsule that always does that.
    fn look(&mut self) {
        if !self.movement.rules.sweeps {
            self.run.look();
        }
    }

    /// Does what its keys want after it has moved in a frame with this begin and end. Its next frame follows its keys, it jumps and uses its
    /// jetpack with that, and it crouches at once. With a recording that puts it somewhere, its keys do nothing (offsets 2161 to 2209 and
    /// 4602 to 4722 of the Blueprint `FPSCharacter`). It only stands up if a line from its lifted eyes is free. After all of that, it gets its jumps in the
    /// air back if it is on the ground (offset 2334). While nobody can see or touch it, also because an ability takes it back, none of this
    /// happens, and nothing limits its speed (offsets 5156 to 5281).
    pub fn act(&mut self, times: [f64; 2], lift: f64, is_free: impl Fn(Point, Point) -> bool) {
        if self.is_hidden() {
            return;
        }
        self.strides.last = self.run.speed();
        self.stood = self.run.climb.stands;
        if !self.mind.deck().leads() {
            self.follow_keys(times, lift, &is_free);
        }
        if self.stands() {
            self.run.climb.refill(&self.movement);
        }
    }

    /// Stands up if nothing is right beside its eyes, which something may have lifted. Otherwise it stays as it is and tries again later
    /// (0x1410747b0).
    fn stand_up(&mut self, now: f64, lift: f64, is_free: impl Fn(Point, Point) -> bool) {
        let eyes = self.eyes() + self.lifted(lift);
        let low = self.kind.sizes.low;
        if is_free(eyes, eyes - Point::new(low, low, low)) {
            self.run.climb.is_low = false;
        } else {
            Clock::Rise
                .list(0, &self.ledger)
                .add(When::At(now + SIMULATION.zones_figure.rising));
        }
    }

    /// Tries to stand up once more, even if it holds its crouch key again by now.
    pub fn rise(&mut self, now: f64, lift: f64, is_free: impl Fn(Point, Point) -> bool) {
        self.stand_up(now, lift, is_free);
    }

    /// Does what its keys want in a frame with this begin and end.
    fn follow_keys(
        &mut self,
        [begin, now]: [f64; 2],
        lift: f64,
        is_free: impl Fn(Point, Point) -> bool,
    ) {
        self.path = Some(self.path());
        self.hold();
        if self.flies() {
            self.use_wings(now);
        } else {
            let up = self.run.climb.spring(&self.movement, now, &mut self.dice);
            self.jump(up);
        }
        let climb = &mut self.run.climb;
        let was_low = climb.is_low;
        climb.bow(&self.movement, climb.stands);
        if was_low && !climb.is_low {
            climb.is_low = true;
            self.stand_up(now, lift, is_free);
        }
        let run = &mut self.run;
        run.climb
            .jet(&self.movement, run.beat, [begin.next_down(), now]);
        rein(&self.movement, &mut run.body, &mut run.climb, run.beat);
    }

    /// Has frames of another length from now on.
    pub fn keep_time(&mut self, beat: f64) {
        self.run.take_beat(beat);
        self.skills.keep_time(beat);
    }

    /// Takes the highest speed for its keys, as its game does all the time after a short pause (offset 1664 of the Blueprint `FPSCharacter`),
    /// and returns when it does that again.
    pub fn go_on_with_pace(&mut self) -> f64 {
        self.pace += self.kind.character().movement.pace;
        self.take_pace();
        self.pace
    }

    /// Takes the highest speed for its keys now (0x141072160).
    pub fn take_pace(&mut self) {
        let keys = self.mind.held().ways;
        self.sprint(keys);
        self.run.body.take_most_for(&self.movement, keys);
    }

    /// Lets its controller notice the walls that stopped it, in a frame of its game that ends now (0x1410333f0).
    fn bump(&mut self, now: f64) {
        let Mind::Pilot(pilot) = &mut self.mind else {
            return;
        };
        let (sin, cos) = pilot.view()[0].to_radians().sine_cosine();
        let [ahead, right, _] = self.lean.axes([cos, sin]);
        let sides = [ahead, right];
        for [x, y] in self.run.body.touches.iter().flatten() {
            pilot.collide(Point::new(*x, *y, 0.0), sides, now, &mut self.dice);
        }
        for out in &self.strides.bumps {
            pilot.collide(*out, sides, now, &mut self.dice);
        }
    }

    /// Moves for one of its own frames, where its keys led it. Who flies along its view falls from its first launch on until it appears
    /// again, and its keys only lead it as far as they are level (0x141042fa0).
    fn tick(
        &mut self,
        now: f64,
        Path {
            ways,
            up,
            sight: view,
        }: Path,
    ) {
        let own = self.soars();
        if own && self.run.climb.thrown.is_some() {
            self.movement.flight = None;
        }
        let soars = own && self.movement.flight.is_some();
        self.run.body.part = 1.0;
        let (ways, front) = if own && !soars {
            let keys = weighed(&self.movement.directions, [ways[0], ways[1], up]);
            self.be_pressed(way_through(keys, view).unwrap_or_default())
        } else if !soars && view[2][2] != 1.0 {
            let directions = &self.movement.directions;
            let ([ahead, right], _) = lead(directions, ways);
            let own = [ahead, right, 0.0];
            let [ahead, right, _] = if self.movement.rules.stretches {
                weighed(directions, [ways[0], ways[1], 0.0])
            } else {
                own
            };
            self.be_pressed(std::array::from_fn(|axis| {
                view[0][axis] * ahead + view[1][axis] * right
            }))
        } else {
            (ways, front(view[0]))
        };
        if self.movement.rules.sweeps {
            self.sweep((ways, front), soars.then_some((up, view)));
            self.collide();
            return;
        }
        let (run, movement) = (&mut self.run, &self.movement);
        if soars {
            run.climb.heave(movement);
            run.climb.take_off();
        } else {
            let fall = run.climb.speed - movement.gravity * run.frame;
            let (heights, stood) = (run.heights, run.climb.stands);
            run.climb
                .rise(movement, stood, |_, _| 0.0, heights, now, &mut self.dice);
            run.slip(fall);
        }
        self.be_urged();
        let run = &mut self.run;
        let walls = Walls {
            near: run.near.all(),
            others: &self.crowd,
            radius: self.kind.character().hitbox.radius,
            reach: run.reach,
        };
        if soars {
            let keys = ([ways[0], ways[1], up], view);
            run.body
                .soar(&self.movement, &mut run.climb, keys, (walls, run.heights));
        } else {
            run.body.go(&self.movement, ways, front, &run.climb, walls);
        }
        self.collide();
    }

    /// Lets its keys lead it along a way of which only the level part counts, because it does not fly. That is how much it speeds up, and the same part of
    /// its highest speed is the most then (0x142b34b30, 0x141045dc0 and 0x1410423e0). Returns the keys for that, and their directions.
    fn be_pressed(&mut self, [x, y, _]: [f64; 3]) -> ([f64; 2], [[f64; 2]; 2]) {
        let level = x.hypotenuse(y);
        if level == 0.0 {
            return ([0.0; 2], [[1.0, 0.0], [0.0; 2]]);
        }
        let part = level.min(1.0);
        self.run.body.part = part;
        ([1.0, 0.0], [[x, y].map(|way| way / level * part), [0.0; 2]])
    }

    /// Lets its body feel the keys for jumping and crouching.
    fn hold(&mut self) {
        let [crouches, jumps] = self.held;
        let flies = self.flies();
        let climb = &mut self.run.climb;
        if flies {
            let both_lead_up = self.movement.crouch.both_lead_up;
            climb.lifts = Some([jumps, crouches && !(jumps && both_lead_up)]);
        } else {
            climb.hold(jumps);
        }
        climb.stoops = crouches;
    }

    /// Goes down or up over a frame with this begin and end, after its jump key and the ground have decided whether its crouch key works
    /// (docs/porting-followup.md, C-022). That goes on while it is dead and until it is there again (0x141075300 and 0x143051fe0). Its timers have
    /// just run, one of which lets its jump key count, so that this only does something in its next frame (0x141073910).
    pub fn bow(&mut self, times: [f64; 2]) {
        let [_, now] = times;
        self.run.climb.count(&self.movement, now.next_down());
        let own = &self.kind.character().movement;
        let before = self.stance.lowered();
        for time in times {
            self.stance
                .step(own.crouch.low, self.run.climb.is_low, time);
        }
        let depth = self.stance.lowered();
        if depth != before {
            self.share = share(self.kind.sizes.low, depth);
            self.take_height();
        }
        let [speed, acceleration] = self.burden;
        self.movement.speed = (own.speed * self.stance.speed() + self.stance.own_speed()) * speed;
        let usual = own.acceleration * self.stance.acceleration() + self.stance.own_acceleration();
        self.movement.acceleration = usual * acceleration;
    }

    /// Gets the height that it has now on its way down or up, or its first size. Its middle moves by as much as half of its height differs from half of that
    /// of its capsule. So its feet stay where they are, unless its capsule could not be as low as its height (0x141073510).
    fn take_height(&mut self) {
        self.is_raw = false;
        if !self.is_high() {
            return;
        }
        let [_, half] = self.strides.size;
        let sunk = self.run.half() - half;
        self.shrink();
        if sunk != 0.0 {
            self.run.put(self.middle() + Point::new(0.0, 0.0, sunk));
        }
        self.grow();
    }

    /// Gets as low as it is on its way down or up, which its head does not. It keeps its height instead of getting lower than it is wide. Its capsule keeps the
    /// size that it had before then too, which is a tiny one if it was always too low. It is never lower than wide, even if its head is far inside of it
    /// (0x141073510, 0x142b26770 and the Blueprint `FPSCharacter`).
    fn shrink(&mut self) {
        let trunk = self.kind.sizes.trunk;
        if self.is_high() && !self.is_raw {
            self.run.lower_by(trunk - trunk * self.share);
            let radius = self.kind.character().hitbox.radius;
            self.strides.size = [radius, self.run.half().max(radius)];
        }
    }

    /// Returns where its camera looks: to the right, up and to its right side, in degrees (+0x970 of the character).
    pub fn camera(&self) -> [f64; 3] {
        if self.is_level {
            self.rig.view(self.turn())
        } else {
            self.mind.camera()
        }
    }

    /// Returns how far up its camera looks. For the one in its eyes that is as far as it is turned up against its body (+0x128 of the camera), because that
    /// stands upright before it aims (0x14103a900 and 0x141039f50).
    pub fn raised(&self) -> f64 {
        if self.is_level {
            let [_, pitch, _] = self.camera();
            return pitch;
        }
        let camera = self.mind.camera();
        let [_, pitch, _] = if self.is_aslant() {
            view_of(self.turn().inverse().after(turn_of(camera)))
        } else {
            camera
        };
        pitch
    }

    /// Lets its recording go on after a frame that ends now. One that turns it also turns its camera (0x141047da0 and 0x141048c90).
    pub fn replay(&mut self, beat: f64, now: f64, dice: &mut Dice) {
        let (speed, is_pushed) = (self.speed(), self.is_pushed());
        let turns = self.mind.deck().turns();
        match &mut self.mind {
            Mind::Pilot(pilot) => pilot.go_on(beat, speed, is_pushed, now, dice),
            Mind::Player(hands) => hands.go_on(beat, speed, is_pushed),
        }
        if turns {
            self.be_turned();
        }
    }

    /// Notices that a recording has turned its body and its camera, and its controller too (0x141047da0 and 0x141048c90).
    fn be_turned(&mut self) {
        self.straighten();
        self.rig.lead = self.mind.view();
        self.follow_view();
    }

    /// Turns its body as a place does at which it appears, or a teleporter, up and to its side too. The cameras hang on the body, so they
    /// keep their turn against it, and that in its eyes looks as far up as before (0x142b9b5b0 and 0x142a0c050). Its controller looks where
    /// the place does (0x142bf0fc0).
    pub fn face(&mut self, view: [f64; 3]) {
        let ([front, pitch, tilt], [yaw, up, aside]) = (view, self.mind.camera());
        let (own, was_aslant) = (self.turn(), self.lean.is_aslant());
        self.lean = Lean::turned([pitch, tilt]);
        let camera = if was_aslant || self.lean.is_aslant() {
            let hold = own.inverse().after(turn_of([yaw, up, aside]));
            view_of(turn_of(view).after(hold))
        } else {
            [front + yaw - self.mind.front(), up, aside]
        };
        match &mut self.mind {
            Mind::Pilot(pilot) => pilot.look(view),
            Mind::Player(hands) => hands.face(view),
        }
        self.mind.cast(camera);
        self.be_put();
        self.mind.deck_mut().lean(self.lean.twist());
        self.rig.lead = view;
    }

    /// Lets the camera in its eyes look where its body does, as another one takes its place (0x141071380).
    pub fn level(&mut self) {
        self.mind.cast(view_of(self.turn()));
    }

    /// Notices that its body stands upright again, because it has turned to a target, to a waypoint or as a recording does (0x14103a900,
    /// 0x141026d40, 0x141028d70 and 0x141047da0).
    pub fn straighten(&mut self) {
        self.lean = Lean::default();
        self.mind.deck_mut().lean(0.0);
        if let Mind::Pilot(pilot) = &mut self.mind {
            pilot.aside = 0.0;
        }
    }

    /// Lets the camera behind it look where it does.
    pub fn follow_view(&mut self) {
        if self.is_level {
            self.rig.look(self.turn(), self.mind.view());
        }
    }

    /// Tells whether a push or a launch waits for its next frame, of which one without any speed counts as none (0x141047860).
    fn is_pushed(&self) -> bool {
        let climb = &self.run.climb;
        self.urged != [0.0; 2] || climb.urged != 0.0 || climb.thrust != 0.0 || self.is_launched()
    }

    /// Tells whether a launch with any speed waits for its next frame (0x141042fa0).
    fn is_launched(&self) -> bool {
        let level = self.tossed.is_some_and(|speed| speed != [0.0; 2]);
        level || self.run.climb.thrown.is_some_and(|[up, _]| up != 0.0)
    }

    /// Does what its controller or its recording still wants, and tells whether it has to die and whether it aims anew.
    pub fn obey(&mut self, now: f64) -> [bool; 2] {
        let deeds = self.mind.deeds();
        self.notice_end();
        self.use_keys(now);
        self.follow(now);
        if deeds.is_turned {
            self.be_turned();
        }
        if let Some(moved) = deeds.moved {
            self.be_moved(moved);
        }
        if self.mind.deck().needs_floor() {
            self.feel_floor();
        }
        if deeds.is_led_to_jump {
            self.leap(now);
        }
        for key in [CROUCH, JUMP] {
            if let Some(is_held) = deeds.keys[key] {
                self.press(key, is_held, deeds.jumps && key == JUMP, now);
            }
        }
        [deeds.dies, deeds.aims_anew]
    }

    /// Is put to where its recording wants it (0x141045dc0).
    fn be_moved(&mut self, moved: Moved) {
        let run = &mut self.run;
        run.shift(moved.place);
        run.body.speed = [moved.speed.x, moved.speed.y];
        run.climb.speed = moved.speed.z;
        run.climb.stands = SIMULATION.zones_figure.walking.contains(&moved.mode);
        self.look();
    }

    /// Returns how old it is, since it was put where it appeared.
    pub fn age(&self, now: f64) -> f64 {
        now - self.born
    }

    /// Returns the length of a frame of the page in those of its game.
    pub fn beats(&self) -> usize {
        (PHYSICS.clock.frame / self.run.beat).round() as usize
    }
}

/// Returns which part of its height a character has at a part of its way down, from the one that it has at the end of that. The game calculates it in
/// numbers of 32 bits (0x141065d70 and 0x141065ef0).
fn share(low: f64, depth: f64) -> f64 {
    f64::from((low as f32 - 1.0) * depth as f32 + 1.0)
}

/// Returns the directions ahead, to the right and up of a view.
fn directions(view: [f64; 3]) -> [[f64; 3]; 3] {
    let [yaw, pitch, _] = view.map(f64::to_radians);
    let ((y, x), (up, out)) = (yaw.sine_cosine(), pitch.sine_cosine());
    sight([x * out, y * out, up])
}

/// Returns the level directions ahead and to the right of a view.
fn front([x, y, _]: [f64; 3]) -> [[f64; 2]; 2] {
    let length = x.hypotenuse(y);
    let ahead = [x / length, y / length];
    [ahead, [-ahead[1], ahead[0]]]
}
