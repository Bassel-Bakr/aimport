//! Where a bot looks when it aims (0x141026d40, 0x141028860, 0x141028aa0, 0x141027450, 0x14103b270 and 0x141039f50 in KovaaKs,
//! docs/porting-followup.md, C-108).
//!
//! What it decides is in `constants/kovaaks/aim.json`. The code keeps the ways that it expects, and turns it along them.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::habits::Shared;
use crate::SIMULATION;
use crate::zones::figure::rig::Rig;
use crate::zones::pilot::{angles, places, wrapped};
use geometry::maths::Maths;
use geometry::space::{Point, Rotation};
use logic::{Ledger, Memory, Program, Rule, When};
use physics::heights::dice::Dice;
use serde::Deserialize;
use std::sync::Arc;

/// The names of what a bot knows, in the order of [`Eyes::values`].
const SENSES: [&str; 11] = [
    "is_alive",
    "has_target",
    "is_foe",
    "is_held",
    "far",
    "yaw",
    "uses_weapons",
    "can_fire",
    "has_weapon",
    "spread",
    "shift",
];

/// The names of what its geometry says.
const ANGLES: [&str; 7] = [
    "off",
    "aside",
    "way.left",
    "miss",
    "miss.last",
    "at",
    "is_free",
];

/// The names of what the rules tell, in the order of [`Tell`].
const TELLS: [&str; 10] = [
    "halt",
    "clear",
    "paths",
    "correct",
    "drop",
    "straight",
    "scan",
    "fire",
    "hold",
    "fire_once",
];

/// What the rules tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tell {
    /// All moves end, and it expects nothing any more.
    Halt,
    /// It expects nothing any more.
    Clear,
    /// It expects both to go on as they move now.
    Paths,
    /// It expects itself to go on as it moves now, and its target from where it expects it now.
    Correct,
    /// Its move ends early.
    Drop,
    /// It goes straight on to its new goal.
    Straight,
    /// It looks around for its target.
    Scan,
    /// It holds its trigger.
    Fire,
    /// It lets go of its trigger.
    Hold,
    /// It pulls its trigger for a frame.
    FireOnce,
}

/// The rules by which bots of a game aim, and the names in them that the simulation uses.
#[derive(Debug, Deserialize)]
#[serde(try_from = "Program")]
pub struct Aiming {
    /// All rules.
    program: Program,
    /// What a new target does, and what losing one does.
    targets: [Rule; 2],
    /// What begins a new prediction, and what corrects it a little later.
    paths: [Rule; 2],
    /// What looks for a free line, and what it does with one as a sniper.
    looks: [Rule; 2],
    /// What chooses a move, and how far that misses.
    moves: [Rule; 2],
    /// What each frame of a move does, and what its end does.
    turns: [Rule; 2],
    /// What comes after a move, and what the end of one that went too far does.
    ends: [Rule; 2],
    /// What says how fast it looks up.
    raise: Rule,
    /// What shoots while it moves its aim, and what shoots without any of that.
    shoots: [Rule; 2],
    /// What ends all that a sniper does not do.
    forget: Rule,
    /// Where the things are that it knows.
    senses: [usize; SENSES.len()],
    /// Where its angles are.
    angles: [usize; ANGLES.len()],
    /// Where the progress of its move is, where the middle of its pad, and where the time that it expects something for.
    progress: [usize; 3],
    /// Where the choice of a move is: whether there is one, its speed and its time.
    choice: [usize; 3],
    /// Where it says how far a move misses, and how much of the way up a frame takes.
    turn: [usize; 2],
    /// Where it says how it looks around: the speed, how far up and to the side, and what differs each time.
    scan: [usize; 5],
    /// Where its style is, how far above its target it aims, and how fast a sniper turns.
    style: [usize; 3],
    /// The numbers of what the rules tell.
    tells: [usize; TELLS.len()],
}

impl TryFrom<Program> for Aiming {
    type Error = String;

    /// Finds the names that the simulation uses.
    fn try_from(program: Program) -> Result<Self, String> {
        let rule = |name: &str| program.rule(name);
        let mut tells = [0; TELLS.len()];
        for (tell, name) in tells.iter_mut().zip(TELLS) {
            *tell = program.tell(name)?;
        }
        Ok(Self {
            targets: [rule("take")?, rule("clear")?],
            paths: [rule("predict")?, rule("correct")?],
            looks: [rule("look")?, rule("snipe")?],
            moves: [rule("choose")?, rule("stray")?],
            turns: [rule("handle")?, rule("finish")?],
            ends: [rule("follow")?, rule("finish_beyond")?],
            raise: rule("raise")?,
            shoots: [rule("shoot")?, rule("shoot_simply")?],
            forget: rule("forget_correction")?,
            senses: places(&program, SENSES)?,
            angles: places(&program, ANGLES)?,
            progress: places(&program, ["progress", "pad", "length"])?,
            choice: places(&program, ["moves", "speed", "time"])?,
            turn: places(&program, ["turn", "raise"])?,
            scan: places(
                &program,
                [
                    "scan.speed",
                    "scan.pitch",
                    "scan.yaw",
                    "wave.pitch",
                    "wave.yaw",
                ],
            )?,
            style: places(&program, ["style", "rise", "turn.speed"])?,
            tells,
            program,
        })
    }
}

impl Aiming {
    /// Returns where a setting of an aim profile is.
    ///
    /// # Errors
    ///
    /// Says so if the rules do not know it.
    pub fn place(&self, name: &str) -> Result<usize, String> {
        self.program.place(name)
    }
}

/// How a bot aims.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// With moves of its hand that miss a little.
    Original,
    /// With a turn that gets slower and slower, and single shots.
    Sniper,
    /// At its target in every frame.
    Simple,
}

/// The settings of an aim profile, with their places in the rules.
#[derive(Debug, Clone, PartialEq)]
pub struct Sight {
    /// The style.
    pub style: Style,
    /// The settings.
    pub settings: Vec<(usize, f64)>,
    /// What it is for all bots, unless it is the usual one.
    pub shared: Option<Shared>,
}

/// One end of the line along which a bot aims.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct End {
    /// The middle of its capsule.
    pub middle: Point,
    /// Its speed.
    pub speed: Point,
    /// Its camera.
    pub camera: Point,
    /// The middle of its body, and that of its head. Without a head, both are the same.
    pub parts: [Point; 2],
    /// How high it is as the game counts it for the way up (0x141069620).
    pub height: f64,
}

/// What a bot needs to know to aim.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Eyes {
    /// Its own end.
    pub own: End,
    /// Where its camera looks before it aims, which is another way than its view while its body leans.
    pub camera: [f64; 2],
    /// Its target, if it has one.
    pub target: Option<End>,
    /// Whether the weapon that the player holds locks heads, so that simple aim looks at them and from there (0x141069740).
    pub locks_head: bool,
    /// Whether it lives.
    pub is_alive: bool,
    /// Whether the target is no member of its team.
    pub is_foe: bool,
    /// Whether an ability or a stun keeps it from turning.
    pub is_held: bool,
    /// Whether a recording turns it.
    pub is_led: bool,
    /// Whether it uses its weapons, and no recording does.
    pub uses_weapons: bool,
    /// Whether the weapon in its hands could shoot now.
    pub can_fire: bool,
    /// Whether it has chosen a weapon.
    pub has_weapon: bool,
    /// How far the shots of that weapon spread now.
    pub spread: f64,
    /// The time of its character.
    pub now: f64,
    /// The time of the game.
    pub time: f64,
}

/// What a bot does with its trigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    /// It holds it.
    Hold,
    /// It lets go of it.
    Release,
    /// It holds it until the next frame.
    Once,
}

/// Something that goes from 0 to 1 at a rate.
#[derive(Debug, Clone, Copy, Default)]
struct Reel {
    /// Where it is.
    at: f64,
    /// How much of the way it does in a second.
    rate: f64,
    /// Whether it goes on.
    runs: bool,
}

impl Reel {
    /// Goes on for a frame, also backwards. Returns where it is and whether it has just ended, if it went on (0x143051fe0).
    fn step(&mut self, beat: f64) -> Option<(f64, bool)> {
        if !self.runs {
            return None;
        }
        let at = self.at + self.rate * beat;
        self.at = at.clamp(0.0, 1.0);
        self.runs = self.at == at;
        Some((self.at, !self.runs))
    }

    /// Begins anew (0x14304b1a0).
    fn play(&mut self) {
        (self.at, self.runs) = (0.0, true);
    }
}

/// A way that a bot expects somebody to go.
#[derive(Debug, Clone, Copy, Default)]
struct Way {
    /// Its beginning and its end, if there is one.
    ends: Option<[Point; 2]>,
    /// How far on it is.
    reel: Reel,
    /// The time on it that counts. It is beyond its end if nothing is expected.
    time: f64,
    /// Where it leads now.
    place: Point,
}

impl Way {
    /// Returns a place on it. It stays at its end after that.
    fn at(&self, time: f64) -> Point {
        let [from, to] = self.ends.unwrap_or_default();
        from + (to - from) * time.clamp(0.0, 1.0)
    }

    /// Goes to a time.
    fn go_to(&mut self, time: f64) {
        self.time = time;
        self.place = self.at(time);
    }

    /// Goes on for a frame.
    fn step(&mut self, beat: f64) {
        if let Some((time, _)) = self.reel.step(beat) {
            self.go_to(time);
        }
    }

    /// Begins anew.
    fn play(&mut self) {
        self.reel.play();
        self.go_to(0.0);
    }

    /// Expects something from a place on, at a speed for a time.
    fn lead(&mut self, from: Point, speed: Point, time: f64) {
        self.ends = Some([from, from + speed * time]);
    }
}

/// A direction in degrees: to the right of the x axis, and up.
type View = [f64; 2];

/// Returns how far two directions are apart, as the game adds that up (0x1410a56f0).
pub(super) fn apart([yaw, pitch]: View, [other_yaw, other_pitch]: View) -> f64 {
    wrapped(yaw - other_yaw).abs() + wrapped(pitch - other_pitch).abs()
}

/// Returns a direction that is some share of the way from one to another.
fn between([yaw, pitch]: View, [to_yaw, to_pitch]: View, share: f64) -> View {
    [
        yaw + wrapped(to_yaw - yaw) * share,
        pitch + wrapped(to_pitch - pitch) * share,
    ]
}

/// Returns how far a move is after a part of its time. It begins slowly (`StartAimAtTargetCurve`).
fn ease(part: f64) -> f64 {
    let left = 1.0 - part;
    let bend = 1.0 - SIMULATION.arena_aim.tangent / 3.0;
    3.0 * left * part * part * bend + part * part * part
}

/// The moves of a hand, in the order in which they go on in a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Move {
    /// The one that begins slowly.
    Slow,
    /// The one that goes straight on.
    Straight,
    /// The one that goes too far.
    Beyond,
}

/// The aim of a bot.
#[derive(Debug, Clone)]
pub struct Aim {
    /// The rules.
    aiming: &'static Aiming,
    /// What they know.
    memory: Memory,
    /// How it aims.
    sight: Arc<Sight>,
    /// The three moves of its hand, in the order of [`Move`].
    moves: [Reel; 3],
    /// Where the move begins, where it leads, and where the last one began.
    views: [View; 3],
    /// Where it expects itself to go.
    own: Way,
    /// Where it expects its target to go.
    target: Way,
    /// The speed of the target when it expected that.
    speed: Point,
    /// Where it writes down when moves that went too far are over.
    settling: Ledger,
    /// What it does with its trigger, if that has changed.
    trigger: Option<Trigger>,
    /// Whether it has turned its bot.
    has_turned: bool,
    /// What holds the camera behind its bot, if it looks through that.
    rig: Option<Rig>,
}

/// Returns how a body is turned that stands upright and looks to a side, in degrees.
fn upright(yaw: f64) -> Rotation {
    Rotation::from_degrees(0.0, 0.0, yaw)
}

impl Aim {
    /// Returns the aim of a new bot, which writes down in two lists when its timers run, and when moves that went too far are over.
    pub fn new(
        aiming: &'static Aiming,
        sight: Arc<Sight>,
        [ledger, settling]: [Ledger; 2],
    ) -> Self {
        let mut memory = aiming.program.memory();
        memory.write_to(ledger);
        let mut aim = Self {
            aiming,
            memory,
            sight: sight.clone(),
            moves: [Reel::default(); 3],
            views: [[0.0; 2]; 3],
            own: Way::default(),
            target: Way::default(),
            speed: Point::default(),
            settling,
            trigger: None,
            has_turned: false,
            rig: None,
        };
        aim.halt();
        aim.take_sight(sight);
        aim
    }

    /// Aims by the profile of another weapon. A sniper begins anew then (0x141038090).
    pub fn turn_into(
        &mut self,
        sight: Arc<Sight>,
        eyes: &Eyes,
        view: &mut [f64; 3],
        dice: &mut Dice,
    ) {
        self.take_sight(sight);
        if self.sight.style == Style::Sniper {
            self.begin_anew();
            self.run(self.aiming.forget, eyes, view, dice);
        }
    }

    /// Takes the settings of a profile. A simple one ends all moves (0x141036d80).
    pub fn take_sight(&mut self, sight: Arc<Sight>) {
        for (place, value) in &sight.settings {
            self.memory.set(*place, *value);
        }
        let [style, _, _] = self.aiming.style;
        let number = match sight.style {
            Style::Original => 0.0,
            Style::Sniper => 1.0,
            Style::Simple => 2.0,
        };
        self.memory.set(style, number);
        self.sight = sight;
        if self.sight.style == Style::Simple {
            self.begin_anew();
        }
    }

    /// Runs one of its timers.
    pub fn wake(&mut self, timer: usize, eyes: &Eyes, view: &mut [f64; 3], dice: &mut Dice) {
        self.feel(eyes, *view);
        let program = &self.aiming.program;
        program.wake_up(timer, &mut self.memory, eyes.now, &mut || dice.roll());
        self.settle(eyes);
    }

    /// Notices that a move that went too far is over.
    pub fn end_settling(&mut self) {
        let [progress, _, _] = self.aiming.progress;
        self.memory.set(progress, 1.0);
    }

    /// Has a new target (0x14102ed00).
    pub fn take(&mut self, eyes: &Eyes, view: &mut [f64; 3], dice: &mut Dice) {
        let [take, _] = self.aiming.targets;
        self.run(take, eyes, view, dice);
    }

    /// Has no target any more, because it appears (0x14102b3b0).
    pub fn clear(&mut self, eyes: &Eyes, view: &mut [f64; 3], dice: &mut Dice) {
        let [_, clear] = self.aiming.targets;
        self.run(clear, eyes, view, dice);
    }

    /// Expects something anew, because something hit it (0x14103b270).
    pub fn flinch(&mut self, eyes: &Eyes, view: &mut [f64; 3], dice: &mut Dice) {
        let [predict, _] = self.aiming.paths;
        self.run(predict, eyes, view, dice);
    }

    /// Notices that it moves in another direction, and corrects what it expects a little later, also if it is dead by now (0x141035ca0,
    /// 0x141027920 and 0x14102b8b0).
    pub fn swerve(&mut self, eyes: &Eyes, view: &mut [f64; 3], dice: &mut Dice) {
        let [_, correct] = self.aiming.paths;
        self.run(correct, eyes, view, dice);
    }

    /// Lets its moves and what it expects go on at the beginning of a frame (0x141038ae0).
    pub fn go_on(&mut self, beat: f64, eyes: &Eyes, view: &mut [f64; 3], dice: &mut Dice) {
        if !eyes.is_led {
            for part in [Move::Slow, Move::Straight, Move::Beyond] {
                let step = self.moves[part as usize].step(beat);
                if let Some((at, is_over)) = step {
                    self.handle(part, at, eyes, view, dice);
                    if is_over {
                        self.finish(part, eyes, view, dice);
                    }
                }
            }
        }
        self.own.step(beat);
        self.target.step(beat);
    }

    /// Aims at its target in a frame. It may ask whether the way from its camera to that of the target is free.
    pub fn frame(
        &mut self,
        beat: f64,
        eyes: &Eyes,
        is_free: impl FnOnce() -> bool,
        view: &mut [f64; 3],
        dice: &mut Dice,
    ) {
        let [_, simple] = self.aiming.shoots;
        match self.sight.style {
            Style::Simple => {
                self.look_at_part(eyes, view);
                self.run(simple, eyes, view, dice);
            }
            Style::Sniper => self.snipe(beat, eyes, is_free, view, dice),
            Style::Original if self.target.ends.is_some() => {
                let [look, _] = self.aiming.looks;
                self.see(is_free());
                self.run(look, eyes, view, dice);
                self.see_aside(eyes, *view);
                self.run(self.aiming.shoots[0], eyes, view, dice);
                self.next_move(eyes, view, dice);
            }
            Style::Original => {}
        }
    }

    /// Returns what it does with its trigger, once.
    pub fn trigger(&mut self) -> Option<Trigger> {
        self.trigger.take()
    }

    /// Tells whether it has turned its bot, once.
    pub fn turned(&mut self) -> bool {
        std::mem::take(&mut self.has_turned)
    }

    /// Takes what holds the camera behind its bot now, if it looks through that.
    pub fn hold(&mut self, rig: Option<Rig>) {
        self.rig = rig;
    }

    /// Returns that as it has turned the camera.
    pub fn rig(&self) -> Option<Rig> {
        self.rig
    }

    /// Returns how far its camera is turned up against its body or against the arm that holds it (+0x128 of the camera).
    fn raised(&self, [_, pitch, _]: [f64; 3]) -> f64 {
        self.rig.map_or(pitch, |rig| rig.pitch())
    }

    /// Returns how it expects itself and its target to stand to each other.
    pub fn expected(&self) -> [Point; 2] {
        [self.own.place, self.target.place]
    }

    /// Looks at a part of its target, also with a camera behind it (0x141026d40).
    fn look_at_part(&mut self, eyes: &Eyes, view: &mut [f64; 3]) {
        let Some(target) = eyes.target.filter(|_| !eyes.is_led) else {
            return;
        };
        let [from, to] = [eyes.own, target].map(|end| end.parts[usize::from(eyes.locks_head)]);
        let [yaw, pitch] = angles(to + self.above() - from);
        *view = [yaw, pitch, 0.0];
        self.has_turned = true;
        if let Some(rig) = &mut self.rig {
            rig.look(upright(yaw), *view);
        }
    }

    /// Returns how far above its target it aims.
    fn above(&self) -> Point {
        let [_, rise, _] = self.aiming.style;
        Point::new(0.0, 0.0, self.memory.get(rise))
    }

    /// Turns toward its target, or looks around for it (0x141039f50).
    fn snipe(
        &mut self,
        beat: f64,
        eyes: &Eyes,
        is_free: impl FnOnce() -> bool,
        view: &mut [f64; 3],
        dice: &mut Dice,
    ) {
        let Some(target) = eyes.target else {
            return;
        };
        if !eyes.is_led {
            self.views[0] = [view[0], self.raised(*view)];
            self.views[1] = angles(target.camera + self.above() - eyes.own.camera);
        }
        self.see(is_free());
        let [from, to, _] = self.views;
        self.memory.set(self.aiming.angles[3], apart(from, to));
        let [_, snipe] = self.aiming.looks;
        self.run(snipe, eyes, view, dice);
        if self.has(Tell::Scan) && !eyes.is_led {
            self.look_around(eyes.time);
        }
        let [_, _, speed] = self.aiming.style;
        let share = beat * self.memory.get(speed);
        let [from, to, _] = self.views;
        self.look(between(from, to, share), eyes, view, dice);
    }

    /// Swings around the way to its target, by the time of the game.
    fn look_around(&mut self, now: f64) {
        let [speed, up, aside, wave_up, wave_aside] =
            self.aiming.scan.map(|place| self.memory.get(place));
        let [yaw, pitch] = &mut self.views[1];
        let steepest = SIMULATION.arena_aim.steepest;
        let rise = (2.0 * wave_up * now * speed).sine() * up;
        *pitch = (*pitch + rise).clamp(-steepest, steepest);
        *yaw += (now * speed * wave_aside).sine() * aside;
    }

    /// Takes whether the way to its target is free.
    fn see(&mut self, is_free: bool) {
        let place = self.aiming.angles[6];
        self.memory.set(place, f64::from(u8::from(is_free)));
    }

    /// Returns where its camera looks now (+0x970 of its character).
    fn looks(&self, eyes: &Eyes, view: [f64; 3]) -> View {
        if !self.has_turned {
            return eyes.camera;
        }
        let [yaw, pitch, _] = self.rig.map_or(view, |rig| rig.view(upright(view[0])));
        [yaw, pitch]
    }

    /// Takes how far to the side it looks past the place where it expects its target (0x141037270).
    fn see_aside(&mut self, eyes: &Eyes, view: [f64; 3]) {
        let [yaw, _] = angles(self.target.place - eyes.own.middle);
        let [own, _] = self.looks(eyes, view);
        let aside = wrapped(own - yaw).abs();
        self.memory.set(self.aiming.angles[1], aside);
    }

    /// Begins another move if there is time for one, and tells whether it did (0x141028860, 0x141028aa0). Where its camera looks chooses the move, but that
    /// begins where its body does, and as far up as the camera is turned against that.
    fn next_move(&mut self, eyes: &Eyes, view: &mut [f64; 3], dice: &mut Dice) -> bool {
        if eyes.is_led || eyes.target.is_none() {
            return false;
        }
        let goal = angles(self.target.at(self.target.time) - eyes.own.middle);
        let [off, _, left, miss, ..] = self.aiming.angles;
        let now = [view[0], self.raised(*view)];
        self.memory.set(off, apart(self.looks(eyes, *view), goal));
        self.memory.set(left, self.target.time);
        let [choose, stray] = self.aiming.moves;
        self.run(choose, eyes, view, dice);
        let [moves, speed, time] = self.aiming.choice.map(|place| self.memory.get(place));
        if moves == 0.0 {
            return false;
        }
        let [_, _, length] = self.aiming.progress;
        let rate = speed / self.memory.get(length);
        let own = self.own.at(self.own.time + time);
        let goal = angles(self.target.at(self.target.time + time) - own);
        self.memory.set(miss, apart(goal, now));
        self.run(stray, eyes, view, dice);
        let [turn, _] = self.aiming.turn;
        self.views[0] = now;
        self.views[1] = [goal[0] + self.memory.get(turn), goal[1]];
        let [slow, straight, beyond] = &mut self.moves;
        (slow.rate, straight.rate) = (rate, rate);
        beyond.rate = rate * SIMULATION.arena_aim.beyond_rate;
        self.play(Move::Slow, eyes, view, dice);
        true
    }

    /// Begins a move, which turns it at once to where that begins. The move goes on after that, whatever is in its way there (0x14304b1a0).
    fn play(&mut self, part: Move, eyes: &Eyes, view: &mut [f64; 3], dice: &mut Dice) {
        self.handle(part, 0.0, eyes, view, dice);
        self.moves[part as usize].play();
    }

    /// Turns it as far as a move is, unless something keeps it from that or its hand has to go back to the middle of its pad
    /// (0x141027450).
    fn handle(&mut self, part: Move, at: f64, eyes: &Eyes, view: &mut [f64; 3], dice: &mut Dice) {
        self.memory.set(self.aiming.angles[5], at);
        let [handle, _] = self.aiming.turns;
        self.run(handle, eyes, view, dice);
        if self.has(Tell::Drop) {
            self.moves[part as usize].runs = false;
            return;
        }
        let [from, to, last] = self.views;
        let goal = match part {
            Move::Slow => between(from, to, ease(at)),
            Move::Straight => between(from, to, at),
            Move::Beyond => between(last, from, 1.0 + SIMULATION.arena_aim.beyond * at),
        };
        self.look(goal, eyes, view, dice);
    }

    /// Ends a move, after which another one may follow (0x141027390, 0x1410276f0).
    fn finish(&mut self, part: Move, eyes: &Eyes, view: &mut [f64; 3], dice: &mut Dice) {
        let [follow, finish_beyond] = self.aiming.ends;
        if part == Move::Beyond {
            self.run(finish_beyond, eyes, view, dice);
            self.settling
                .add(When::At(eyes.now + SIMULATION.arena_aim.settling));
            return;
        }
        let [_, finish] = self.aiming.turns;
        self.run(finish, eyes, view, dice);
        self.views[2] = self.views[0];
        if !self.next_move(eyes, view, dice) {
            return;
        }
        let [from, to, last] = self.views;
        let [_, _, _, miss, miss_last, ..] = self.aiming.angles;
        self.memory.set(miss, apart(from, to));
        self.memory.set(miss_last, apart(last, to));
        self.run(follow, eyes, view, dice);
        let next = if self.has(Tell::Straight) {
            Move::Straight
        } else {
            Move::Beyond
        };
        self.play(next, eyes, view, dice);
    }

    /// Looks somewhere. Unless it is a sniper, its way up only follows that of its target, from where its camera looks once its body has turned. A camera
    /// behind it keeps its own turn to the side against the body (0x14103a900).
    fn look(&mut self, [yaw, pitch]: View, eyes: &Eyes, view: &mut [f64; 3], dice: &mut Dice) {
        let Some(target) = eyes.target.filter(|_| !eyes.is_led) else {
            return;
        };
        if let Some(rig) = self.rig {
            [_, view[1], _] = rig.view(upright(yaw));
        }
        let pitch = if self.sight.style == Style::Sniper {
            pitch
        } else {
            let up = target.height - eyes.own.height;
            let way = target.middle + self.above() + Point::new(0.0, 0.0, up) - eyes.own.middle;
            let [_, direct] = angles(way);
            self.run(self.aiming.raise, eyes, view, dice);
            let [_, raise] = self.aiming.turn;
            view[1] + (direct - view[1]) * self.memory.get(raise)
        };
        *view = [yaw, pitch, 0.0];
        self.has_turned = true;
        if let Some(rig) = &mut self.rig {
            rig.raise(upright(yaw), pitch);
        }
    }

    /// Ends all moves, and expects nothing any more (0x1410376b0).
    fn halt(&mut self) {
        for part in &mut self.moves {
            part.runs = false;
        }
        for way in [&mut self.own, &mut self.target] {
            way.ends = None;
            way.time = SIMULATION.arena_aim.unset;
        }
    }

    /// Ends all moves outside of the rules, after which the next one can begin at once (0x1410376b0).
    fn begin_anew(&mut self) {
        self.halt();
        let [progress, _, _] = self.aiming.progress;
        self.memory.set(progress, 1.0);
    }

    /// Expects both to go on as they move now (0x14103b270).
    fn expect(&mut self, eyes: &Eyes) {
        let Some(target) = eyes.target else {
            return;
        };
        let [_, _, length] = self.aiming.progress;
        let length = self.memory.get(length);
        self.speed = target.speed;
        self.target.lead(target.middle, target.speed, length);
        self.own.lead(eyes.own.middle, eyes.own.speed, length);
        for way in [&mut self.target, &mut self.own] {
            way.reel.rate = 1.0 / length;
            way.play();
        }
    }

    /// Expects itself to go on as it moves now, and its target from where it expects it now (0x14102b7d0).
    fn correct(&mut self, eyes: &Eyes) {
        if self.own.ends.is_none() {
            return;
        }
        let [_, _, length] = self.aiming.progress;
        let length = self.memory.get(length);
        self.own.lead(eyes.own.middle, eyes.own.speed, length);
        self.target.lead(self.target.place, self.speed, length);
        self.own.play();
        self.target.play();
    }

    /// Takes what it knows.
    fn feel(&mut self, eyes: &Eyes, view: [f64; 3]) {
        let [_, pad, _] = self.aiming.progress;
        let shift = wrapped(view[0] - self.memory.get(pad)).abs();
        let is = |value: bool| f64::from(u8::from(value));
        let far = eyes
            .target
            .map_or(0.0, |target| (target.middle - eyes.own.middle).length());
        let values = [
            is(eyes.is_alive),
            is(eyes.target.is_some()),
            is(eyes.is_foe),
            is(eyes.is_held),
            far,
            view[0],
            is(eyes.uses_weapons),
            is(eyes.can_fire),
            is(eyes.has_weapon),
            eyes.spread,
            shift,
        ];
        for (place, value) in self.aiming.senses.into_iter().zip(values) {
            self.memory.set(place, value);
        }
    }

    /// Runs a rule and does what it tells.
    fn run(&mut self, rule: Rule, eyes: &Eyes, view: &mut [f64; 3], dice: &mut Dice) {
        self.feel(eyes, *view);
        let program = &self.aiming.program;
        program.run(rule, &mut self.memory, eyes.now, &mut || dice.roll());
        self.settle(eyes);
    }

    /// Does what the last run of the rules told, but for what only counts for who ran them.
    fn settle(&mut self, eyes: &Eyes) {
        if self.has(Tell::Halt) {
            self.halt();
        }
        if self.has(Tell::Clear) {
            (self.own.ends, self.target.ends) = (None, None);
        }
        if self.has(Tell::Paths) {
            self.expect(eyes);
        }
        if self.has(Tell::Correct) {
            self.correct(eyes);
        }
        for (tell, trigger) in [
            (Tell::Fire, Trigger::Hold),
            (Tell::Hold, Trigger::Release),
            (Tell::FireOnce, Trigger::Once),
        ] {
            if self.has(tell) {
                self.trigger = Some(trigger);
            }
        }
    }

    /// Tells whether the last run of the rules told something.
    fn has(&self, tell: Tell) -> bool {
        self.memory.has_told(self.aiming.tells[tell as usize])
    }
}
