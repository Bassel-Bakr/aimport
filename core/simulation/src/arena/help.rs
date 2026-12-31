//! What helps a player to aim and to shoot: the aim assistance and the trigger bot of his weapons (0x141139a20, 0x141139bb0, 0x141132d50 and
//! 0x14113a720 in KovaaKs, docs/porting-followup.md, C-107).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Arena;
use super::aim::{Trigger, apart};
use super::arms::{Arm, Dart, Path, Shot};
use crate::SIMULATION;
use crate::clocks::Clock;
use crate::zones::figure::Mind;
use crate::zones::figure::rig::turn_of;
use crate::zones::pilot::{angles, places};
use geometry::maths::Maths;
use geometry::space::{Point, Rotation};
use logic::{Ledger, Memory, Program, Rule, When};
use physics::heights::dice::Dice;
use serde::Deserialize;
use std::sync::Arc;

/// The settings of a weapon that the rules know, in the order of [`Assist::numbers`].
const SETTINGS: [&str; 8] = [
    "mode",
    "off.after",
    "back.after",
    "is_sticky",
    "trigger.on",
    "trigger.after",
    "trigger.fov",
    "ends.on.kill",
];

/// What the rules know about the weapon in the hands of the player, in the order of [`super::arms::Arms::grasp`].
const HANDS: [&str; 4] = ["kind", "is_passive", "rest", "is_pulled"];

/// What the rules know about the target, in the order of [`Line`].
const LINE: [&str; 4] = ["way", "off", "is_free", "meets"];

/// What the rules can tell, in the order of [`Tell`].
const TELLS: [&str; 7] = ["find", "turn", "lose", "pull", "release", "loose", "late"];

/// The rules by which a game helps its player.
#[derive(Debug, Deserialize)]
#[serde(try_from = "Program")]
pub struct Helping {
    /// All rules.
    program: Program,
    /// What begins something, in the order of [`Cause`].
    causes: [Rule; 7],
    /// Where the settings of the weapon are.
    settings: [usize; SETTINGS.len()],
    /// Where it knows what the weapon does.
    hands: [usize; HANDS.len()],
    /// Where it knows how the player looks at the target.
    line: [usize; LINE.len()],
    /// Where it knows whether there is a target.
    has_target: usize,
    /// The numbers of what the rules tell.
    tells: [usize; TELLS.len()],
}

impl TryFrom<Program> for Helping {
    type Error = String;

    /// Finds the names that the simulation uses.
    fn try_from(program: Program) -> Result<Self, String> {
        let rule = |name: &str| program.rule(name);
        let mut tells = [0; TELLS.len()];
        for (tell, name) in tells.iter_mut().zip(TELLS) {
            *tell = program.tell(name)?;
        }
        Ok(Self {
            causes: [
                rule("frame")?,
                rule("watch")?,
                rule("press")?,
                rule("release")?,
                rule("begin")?,
                rule("end")?,
                rule("kill")?,
            ],
            settings: places(&program, SETTINGS)?,
            hands: places(&program, HANDS)?,
            line: places(&program, LINE)?,
            has_target: program.place("has_target")?,
            tells,
            program,
        })
    }
}

/// What makes the help of a player do something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// A frame, in which it may turn his view (0x141139a20).
    Frame,
    /// The same frame after that, in which it may shoot for him (0x14113a720).
    Watch,
    /// The trigger of his weapon is pulled (0x14107f440).
    Press,
    /// His weapon lets go of its trigger (0x1410803f0).
    Release,
    /// He presses the key for the help (0x1411330e0).
    Begin,
    /// He lets go of that key (0x141133300).
    End,
    /// He has killed somebody (offsets 1303 to 1571 of the function `GotKillCredit` of the Blueprint `FPSCharacter`).
    Kill,
    /// The time of the timer with this number is over.
    Timer(usize),
}

/// What the rules tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tell {
    /// It looks for a target.
    Find,
    /// It turns his view to the target.
    Turn,
    /// It has no target any more.
    Lose,
    /// It pulls his trigger.
    Pull,
    /// It lets go of it.
    Release,
    /// It lets go of a weapon that is charged.
    Loose,
    /// It begins after a break, whatever happens until then.
    Late,
}

/// How a weapon helps its player (the settings `AA*` and `TriggerBot*` of KovaaKs, 0x141135c20).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Assist {
    /// The settings that the rules know: when it helps, after which time it takes a break, how long that is, whether it keeps its target,
    /// whether it shoots for the player, after which time, up to which angle, and whether a kill ends it.
    pub numbers: [f64; SETTINGS.len()],
    /// Whether it takes the nearest target and not the one that is least aside.
    pub prefers_near: bool,
    /// Which part of the way to its target it turns in a frame.
    pub share: f64,
    /// The most degrees that it turns in a frame.
    pub fastest: f64,
    /// How far around the target it does nothing, in centimetres.
    pub dead: f64,
    /// Up to how many degrees aside it finds a target.
    pub wide: f64,
    /// Whether nothing may be between them.
    pub needs_sight: bool,
    /// Whether it turns to the sides, and whether it turns up and down.
    pub turns: [bool; 2],
    /// Whether the mouse does nothing while it has a target.
    pub blocks_mouse: bool,
    /// Whether it aims at heads.
    pub locks_head: bool,
    /// How far above the part of the body it aims.
    pub up: f64,
}

/// How the player looks at his target.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Line {
    /// How his weapon shoots: at once, with something that flies, or not at all.
    way: Way,
    /// How far aside the target is, in degrees.
    off: f64,
    /// Whether nothing is between them.
    is_free: bool,
    /// Whether the target is what is straight ahead.
    meets: bool,
}

/// How a weapon shoots (+0x11f8 of the weapon).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Way {
    /// At once.
    Ray,
    /// With something that flies.
    Dart,
    /// Not at all.
    #[default]
    None,
}

/// The help of a player.
#[derive(Debug, Clone)]
pub struct Help {
    /// The rules.
    helping: &'static Helping,
    /// What they remember.
    memory: Memory,
    /// The number of the target, if it has one (+0x5a8 of the controller).
    target: Option<usize>,
    /// Where the target was when it looked last (+0x5b0).
    place: Point,
}

impl Help {
    /// Returns that of a player who has just begun, which writes its timers down in a list.
    pub fn new(helping: &'static Helping, ledger: Ledger) -> Self {
        let mut memory = helping.program.memory();
        memory.write_to(ledger);
        Self {
            helping,
            memory,
            target: None,
            place: Point::default(),
        }
    }

    /// Takes what the rules know.
    fn feel(&mut self, assist: &Assist, hands: [f64; HANDS.len()], line: &Line) {
        let is = |value: bool| f64::from(u8::from(value));
        let helping = self.helping;
        self.memory
            .set(helping.has_target, is(self.target.is_some()));
        let line = [
            f64::from(line.way as u8),
            line.off,
            is(line.is_free),
            is(line.meets),
        ];
        let settings = helping.settings.into_iter().zip(assist.numbers);
        for (place, value) in settings
            .chain(helping.hands.into_iter().zip(hands))
            .chain(helping.line.into_iter().zip(line))
        {
            self.memory.set(place, value);
        }
    }

    /// Does what a cause leads to or what one of its timers does, and returns what the rules tell then.
    fn run(&mut self, cause: Cause, now: f64, dice: &mut Dice) -> [bool; TELLS.len()] {
        let helping = self.helping;
        let [frame, watch, press, release, begin, end, kill] = helping.causes;
        let mut run = |rule| {
            helping
                .program
                .run(rule, &mut self.memory, now, &mut || dice.roll())
        };
        match cause {
            Cause::Frame => run(frame),
            Cause::Watch => run(watch),
            Cause::Press => run(press),
            Cause::Release => run(release),
            Cause::Begin => run(begin),
            Cause::End => run(end),
            Cause::Kill => run(kill),
            Cause::Timer(timer) => {
                helping
                    .program
                    .wake_up(timer, &mut self.memory, now, &mut || dice.roll())
            }
        }
        let told = helping.tells.map(|tell| self.memory.has_told(tell));
        if told[Tell::Lose as usize] {
            self.target = None;
        }
        told
    }
}

impl Arena<'_> {
    /// Helps a player for a frame: it looks for a target, turns to it and may shoot. It does not ask whether he lives. Nothing happens to a
    /// bot, or if the scenario blocks cheats (0x141139a20 and 0x1411dedc0).
    pub(super) fn help(&mut self, index: usize) {
        let [blocks_help, _] = self.stage.blocks;
        let Some(arm) = self.helper(index).filter(|_| !blocks_help) else {
            return;
        };
        let told = self.go_help(index, Cause::Frame, &arm, &Line::default());
        if told[Tell::Find as usize] {
            let target = self.seek(index, &arm);
            self.all[index].help.target = target;
        }
        if told[Tell::Turn as usize] {
            self.turn_to(index, &arm);
            let line = self.look_along(index, &arm);
            self.go_help(index, Cause::Watch, &arm, &line);
        }
    }

    /// Lets the help of a player know that something happened to his trigger or to the key for it. Nothing happens to a bot.
    pub(super) fn tell_help(&mut self, index: usize, cause: Cause) {
        if let Some(arm) = self.helper(index) {
            self.go_help(index, cause, &arm, &Line::default());
        }
    }

    /// Runs a timer of the help of a player.
    pub(super) fn wake_help(&mut self, index: usize, timer: usize) {
        if let Some(arm) = self.helper(index) {
            self.go_help(index, Cause::Timer(timer), &arm, &Line::default());
        }
    }

    /// Tells whether the weapon that the player holds locks heads, which decides where bots look with simple aim (0x141069740).
    pub(super) fn locks_head(&self) -> bool {
        let plain = self.player.and_then(|player| self.all[player].arms.plain());
        plain.is_some_and(|arm| arm.assist.locks_head)
    }

    /// Lets the mouse of a player do nothing while the help of his weapon has a target, if it wants that or if a stun or an ability keeps
    /// him from turning (0x14106dbd0 and 0x14106dd50).
    pub(super) fn heed_mouse(&mut self, index: usize) {
        let blocks = self
            .helper(index)
            .is_some_and(|arm| arm.assist.blocks_mouse);
        let being = &mut self.all[index];
        let is_aimed = being.help.target.is_some() && (blocks || being.figure.bonds().cannot_turn);
        if let Mind::Player(hands) = &mut being.figure.mind {
            hands.is_aimed = is_aimed;
        }
    }

    /// Returns the weapon in the hands of a player as it is now.
    fn helper(&self, index: usize) -> Option<Arc<Arm>> {
        let being = &self.all[index];
        being
            .arms
            .aiming()
            .filter(|_| being.wits.is_none())
            .cloned()
    }

    /// Does what a cause leads to, and returns what the rules told. Its timers are among those that all characters share, so they count the
    /// time of the game (0x1411330e0, 0x141134de0, 0x141135100, 0x14113a330 and 0x14113a720). Only the one that lets it begin later is among those
    /// of the player, and counts his own time (0x14107f440).
    fn go_help(
        &mut self,
        index: usize,
        cause: Cause,
        arm: &Arm,
        line: &Line,
    ) -> [bool; TELLS.len()] {
        let own = self.time_of(index);
        let being = &mut self.all[index];
        being.help.feel(&arm.assist, being.arms.grasp(), line);
        let told = being.help.run(cause, self.time, &mut being.dice);
        if told[Tell::Late as usize] {
            let [_, _, back, ..] = arm.assist.numbers;
            Clock::Late.list(0, &being.ledger).add(When::At(own + back));
        }
        if told[Tell::Loose as usize] {
            self.loose(index);
        }
        if told[Tell::Pull as usize] {
            self.use_trigger(index, Trigger::Hold);
        }
        if told[Tell::Release as usize] {
            self.use_trigger(index, Trigger::Release);
        }
        told
    }

    /// Returns where a player looks: his view, and the angles of it to the right and up.
    fn outlook(&self, index: usize) -> (Rotation, [f64; 2]) {
        let [yaw, pitch, tilt] = self.all[index].figure.mind.view();
        (Rotation::from_degrees(tilt, pitch, yaw), [yaw, pitch])
    }

    /// Returns how far the middles of two characters are apart.
    fn gap_to(&self, index: usize, other: usize) -> f64 {
        (self.seen[other].end.middle - self.seen[index].end.middle).length()
    }

    /// Looks for the target of a player among all that somebody can see: the one that is least aside, or the nearest one. The line that asks
    /// whether something is between them begins at the other one (0x141132d50).
    fn seek(&self, index: usize, arm: &Arm) -> Option<usize> {
        let (assist, own, eyes) = (&arm.assist, &self.seen[index], self.camera(index));
        let (_, view) = self.outlook(index);
        let mut best = (SIMULATION.arena_help.farthest, None);
        for (other, seen) in self.seen.iter().enumerate() {
            if other == index || seen.is_gone || seen.is_hidden || !seen.lives || own.is_mate(seen)
            {
                continue;
            }
            let place = self.goal(other, arm);
            let off = apart(angles(place - eyes), view);
            let worth = if assist.prefers_near {
                self.gap_to(index, other)
            } else {
                off
            };
            let is_better = off < assist.wide && worth < best.0;
            if is_better && (!assist.needs_sight || self.stage.walls.is_clear(place, eyes)) {
                best = (worth, Some(other));
            }
        }
        best.1
    }

    /// Returns the part of a character at which a weapon aims (0x141069740).
    fn part(&self, other: usize, assist: &Assist) -> Point {
        self.seen[other].end.parts[usize::from(assist.locks_head)] + Point::new(0.0, 0.0, assist.up)
    }

    /// Returns where the help of a player aims at a target: at a part of its body, or for something that flies at where that part would be,
    /// as it was in the last frame (0x141135700).
    fn goal(&self, other: usize, arm: &Arm) -> Point {
        match arm.shots.first() {
            Some(Shot {
                path: Path::Dart(_),
                ..
            }) => self.all[other].meeting,
            _ => self.part(other, &arm.assist),
        }
    }

    /// Notes where what the player shoots would meet a character with a speed, which happens after that has moved for a frame, and only if
    /// his weapon shoots something that flies without its sights. While nobody can see the character or a recording puts it to its places, the
    /// place stays as it was (offsets 2161, 4602 to 4692 and 5156 to 5281 of the Blueprint `FPSCharacter`, 0x141075b90 and 0x141045bf0).
    pub(super) fn foresee(&mut self, index: usize, speed: Point) {
        let being = &self.all[index];
        let is_led = being.figure.is_hidden() || being.figure.mind.deck().leads();
        let [_, blocks_leads] = self.stage.blocks;
        if is_led || blocks_leads || being.wits.is_none() || !being.health.is_alive() {
            return;
        }
        let Some((player, plain)) = self
            .player
            .and_then(|player| Some((player, self.all[player].arms.plain()?)))
        else {
            return;
        };
        if let Some(Shot {
            path: Path::Dart(dart),
            from,
            ..
        }) = plain.shots.first()
        {
            self.all[index].meeting = self.meeting(
                [player, index],
                [self.part(index, &plain.assist), speed],
                (*from, dart),
            );
        }
    }

    /// Returns where a part of a target will be when a projectile gets there. The time for that is reckoned twice. The projectile begins next to
    /// the camera in the eyes of the player, turned like his view, and has the part of his own speed that leads ahead of that camera
    /// (0x141075b90, 0x141069c50 and 0x141065a60).
    fn meeting(
        &self,
        [index, other]: [usize; 2],
        [part, speed]: [Point; 2],
        (muzzle, dart): (Point, &Dart),
    ) -> Point {
        let (being, target) = (&self.all[index], &self.seen[other]);
        let (view, _) = self.outlook(index);
        let from = self.eyes(index) + view.apply(muzzle);
        let own = turn_of(being.figure.lens())
            .inverse()
            .apply(being.figure.speed())
            * dart.own;
        let [least, _] = dart.speed;
        let pace = ((least - dart.start) * being.arms.charge(self.world) + dart.start + own).x;
        let fall = if target.stands {
            0.0
        } else {
            self.all[other].figure.gravity()
        };
        let mut place = part;
        for _ in 0..SIMULATION.arena_help.reckonings {
            let time = if pace == 0.0 {
                0.0
            } else {
                (from - place).length() / pace
            };
            place = part + speed * time - Point::new(0.0, 0.0, time * time * fall / 2.0);
        }
        place
    }

    /// Turns the view of a player some part of the way to his target. The part of the recoil that his view does not show is not a part of
    /// that (0x141139bb0).
    fn turn_to(&mut self, index: usize, arm: &Arm) {
        let (assist, being) = (&arm.assist, &self.all[index]);
        let Some(other) = being.help.target else {
            return;
        };
        if being.figure.bonds().cannot_turn || being.figure.is_stunned() {
            return;
        }
        if !self.seen[other].lives {
            self.all[index].help.target = None;
            return;
        }
        let (place, eyes) = (self.goal(other, arm), self.camera(index));
        self.all[index].help.place = place;
        if assist.needs_sight && !self.stage.walls.is_clear(eyes, place) {
            return;
        }
        let being = &self.all[index];
        let [yaw, pitch] = angles(place - eyes);
        let [up, right] = being.arms.lean(being.arms.held());
        let goal =
            Rotation::from_degrees(0.0, pitch, yaw).after(Rotation::from_degrees(0.0, -up, -right));
        let (now, view) = self.outlook(index);
        let Some([yaw, pitch]) = assist.step((now, view), goal, self.gap_to(index, other)) else {
            return;
        };
        let [aside, upward] = assist.turns;
        let view = [
            if aside { yaw } else { view[0] },
            if upward { pitch } else { view[1] },
        ];
        if let Mind::Player(hands) = &mut self.all[index].figure.mind {
            let [yaw, pitch] = view;
            hands.turn([yaw, pitch, 0.0]);
        }
    }

    /// Returns how a player looks at his target now (0x14113a720 and 0x1411372d0).
    fn look_along(&self, index: usize, arm: &Arm) -> Line {
        let being = &self.all[index];
        let (place, eyes) = (being.help.place, self.camera(index));
        let (_, view) = self.outlook(index);
        Line {
            way: arm.shots.first().map_or(Way::None, |shot| match shot.path {
                Path::Ray { .. } => Way::Ray,
                Path::Dart(_) => Way::Dart,
                Path::Nowhere => Way::None,
            }),
            off: apart(angles(place - eyes), view),
            is_free: self.stage.walls.is_clear(eyes, place),
            meets: being.help.target.is_some() && self.ahead(index) == being.help.target,
        }
    }
}

/// Returns the angles of a view to the right and up.
fn sides(view: Rotation) -> [f64; 2] {
    let [_, pitch, yaw] = view.degrees();
    [yaw, pitch]
}

impl Assist {
    /// Returns where a player looks after a frame in which it helps him to look somewhere, if it does something. It gets no nearer than
    /// its dead zone, which looks smaller from afar (0x141139bb0).
    fn step(
        &self,
        (now, view): (Rotation, [f64; 2]),
        goal: Rotation,
        far: f64,
    ) -> Option<[f64; 2]> {
        let dead = self.dead.arctangent_over(far).to_degrees();
        let end = sides(goal);
        let mut next = now.toward(goal, self.share);
        let step = apart(sides(next), view);
        if dead > step {
            return None;
        }
        if self.fastest < step {
            next = now.toward(next, self.fastest / step);
        }
        let whole = apart(view, end);
        if apart(sides(next), end) < dead {
            next = now.toward(goal, (whole - dead) / whole);
        }
        Some(sides(next))
    }
}
