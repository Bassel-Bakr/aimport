//! Bots that fly up and down by rules in a file (docs/logic.md, docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::legs::rules;
use super::marks::{Ends, Marks};
use crate::SIMULATION;
use crate::stage::alarms::before;
use geometry::space::Point;
use logic::beats::Since;
use logic::{Memory, Program, Rule};
use physics::heights::dice::Dice;
use physics::obstacles::{Capsule, Obstacles};
use serde::Deserialize;

/// The rules by which bots of a game fly, and the names in them that the simulation uses.
#[derive(Debug, Deserialize)]
#[serde(try_from = "Program")]
pub struct Flying {
    /// All rules.
    program: Program,
    /// How it finds the chance of each direction.
    shares: Rule,
    /// What a new bot does.
    begin: Rule,
    /// How it flies for a frame, what comes after all that this has led to, and how the rules tell that it does so.
    moves: (Rule, Rule, usize),
    /// What it does after a step that may have ended the way of an event.
    arrive: Rule,
    /// That it does not count as alive while it appears, and that it does then.
    lives_on: [Rule; 2],
    /// How it looks up and down.
    looks: [Rule; 2],
    /// What the bot does some time after something else, before the timers of a frame run.
    delays: [Rule; 3],
    /// What its timer does.
    timers: [Rule; 1],
    /// What a bot does with a new direction once the other axes have answered to that.
    finish: Rule,
    /// What a bot does with a new direction once its events have answered to that, and where it says what that is.
    answer: (Rule, usize),
    /// Where it says that the bot does not look for anything.
    is_blind: usize,
    /// Where it says that the bot has begun to fly in this life (`Initiate Fly Up/Down`).
    flies: usize,
    /// Where it says that the flight takes a part of its whole speed.
    normalizes: usize,
    /// What a bot does that an event sends up or down.
    send: Rule,
    /// The length of a frame for what flies in it, which can be another one (`Delta`).
    step: usize,
    /// Where the height of the middle of the bot is.
    height: usize,
    /// Where the heights of the floor and of the ceiling are.
    surfaces: [usize; 2],
    /// Where it says whether these are too close.
    close: [usize; 2],
    /// Where it says how far below and above its middle the bot looks for them.
    marks: [usize; 2],
    /// Where it says that, and how far these looks lead.
    ends: Ends,
    /// Where it says how far down and up it looks, which can be below 0.
    sights: [usize; 2],
    /// Where the part is by which a way along a body that leans leads up.
    lean: usize,
    /// Where the factor for its speed is.
    lift: usize,
    /// Where the way is on which an event sends it.
    asked: usize,
    /// Where the way is on which it was last sent, maybe the other way because of a floor or a ceiling.
    sent: usize,
    /// Where its next height is.
    place: usize,
    /// Where its direction is: above 0 for up, below for down, and 0 for a rest.
    direction: usize,
    /// Where the part of its whole speed is that its flight takes.
    drain: usize,
    /// How the rules tell that it has another direction.
    turned: usize,
    /// What the bot does after another axis of its movement took a new direction.
    cool: Rule,
    /// Where the time is by which this delays it.
    delay: usize,
    /// Where the time is by which it delays another axis, and how the rules tell that.
    cooled: [usize; 2],
    /// Where it says which tries came first, which a bot knows over all its lives.
    tries: [usize; 2],
    /// Where its speeds up and down are, which only change with its settings or by chance.
    speeds: [usize; 2],
    /// What ends with a life, and what goes on while the bot is dead.
    lives: [Rule; 2],
    /// What of that goes on in its next life, with a value that it needs for that.
    resumes: [(Rule, usize); 3],
    /// Where it says that its timer is active.
    active: usize,
}

impl TryFrom<Program> for Flying {
    type Error = String;

    fn try_from(program: Program) -> Result<Self, String> {
        Ok(Self {
            shares: program.rule("find_shares")?,
            begin: program.rule("begin")?,
            moves: (
                program.rule("move")?,
                program.rule("end_move")?,
                program.tell("moves")?,
            ),
            arrive: program.rule("arrive")?,
            lives_on: rules(&program, ["wait", "live"])?,
            looks: rules(&program, ["look_up", "look_down"])?,
            delays: rules(
                &program,
                ["first_choice", "pause_is_over", "wait_until_free"],
            )?,
            timers: rules(&program, ["time_is_over"])?,
            finish: program.rule("finish")?,
            answer: (program.rule("answer")?, program.place("then")?),
            is_blind: program.place("is_blind")?,
            flies: program.place("flies")?,
            normalizes: program.place("normalizes")?,
            send: program.rule("send")?,
            step: program.place("step")?,
            height: program.place("height")?,
            surfaces: [
                program.place("floor.height")?,
                program.place("ceiling.height")?,
            ],
            close: [
                program.place("floor.is_close")?,
                program.place("ceiling.is_close")?,
            ],
            marks: [program.place("down.mark")?, program.place("up.mark")?],
            ends: Ends::of(&program)?,
            sights: [
                program.place("floor.sight")?,
                program.place("ceiling.sight")?,
            ],
            lean: program.place("lean")?,
            lift: program.place("lift")?,
            asked: program.place("asked")?,
            sent: program.place("sent.way")?,
            place: program.place("place")?,
            direction: program.place("direction")?,
            drain: program.place("drain")?,
            turned: program.tell("turned")?,
            cool: program.rule("cool")?,
            delay: program.place("cooldown.asked")?,
            cooled: [program.place("cooldown")?, program.tell("cooled")?],
            tries: [
                program.place("first_is_down")?,
                program.place("second_is_down")?,
            ],
            speeds: [program.place("up.speed")?, program.place("down.speed")?],
            lives: [program.rule("die")?, program.rule("rest")?],
            resumes: [
                (program.rule("time_is_over")?, program.place("time.runs")?),
                (program.rule("pause_is_over")?, program.place("next")?),
                (program.rule("wait_until_free")?, program.place("next")?),
            ],
            active: program.place("time.runs")?,
            program,
        })
    }
}

impl Flying {
    /// Returns the wings of a bot with these settings, each with its name in the rules. A name that they do not have is a
    /// mistake in their file.
    pub fn wings(&'static self, settings: &[(&str, f64)]) -> Wings {
        let mut memory = self.program.memory();
        for (name, value) in settings {
            let place = self.program.place(name);
            memory.set(place.unwrap_or_else(|error| panic!("{error}")), *value);
        }
        memory.set(self.step, SIMULATION.play.beat);
        memory.keep_time(SIMULATION.play.beat);
        Wings {
            flying: self,
            memory,
            cooled: None,
            has_flown: false,
            has_moved: false,
            begun: None,
            frame: SIMULATION.play.beat,
        }
    }
}

/// How a bot flies up and down.
#[derive(Debug, Clone)]
pub struct Wings {
    /// The rules for that.
    flying: &'static Flying,
    /// What these know about it.
    memory: Memory,
    /// By which time a new direction delays the other axes, once there is one.
    pub cooled: Option<f64>,
    /// Whether it has already flown in this frame.
    has_flown: bool,
    /// Whether that has moved it, and it has not finished that yet.
    has_moved: bool,
    /// How far up its first step has led it, if it has just begun to fly.
    begun: Option<f64>,
    /// Seconds of one of its frames.
    frame: f64,
}

impl Wings {
    /// Lets it fly as if its frames had another length, as a multiple of theirs (`Delta` in `AB_M_BOT`).
    pub fn hasten(&mut self, haste: f64) {
        self.memory.set(self.flying.step, self.frame * haste);
    }

    /// Lets it play in a game with frames of some seconds.
    pub fn keep_time(&mut self, beat: f64) {
        self.frame = beat;
        self.hasten(1.0);
        self.memory.keep_time(beat);
    }

    /// Returns it with frames of another length, for a flight that is played without a run.
    pub fn with_frames(mut self, frame: f64) -> Self {
        self.keep_time(frame);
        self
    }

    /// Takes over what the bot knows from its last life, with its speeds if it still has the same settings (`Reset Bot Variables` and
    /// `Load Bot Config` in `AB_M_BOT`).
    pub fn keep(&mut self, last: &Self, is_same: bool) {
        let speeds = self.flying.speeds.iter().filter(|_| is_same);
        for place in self.flying.tries.iter().chain(speeds) {
            self.memory.set(*place, last.memory.get(*place));
        }
        for (rule, place) in &self.flying.resumes {
            self.memory.take(&last.memory, *place, *rule);
        }
    }

    /// Returns a new flight for a life that begins without any settings, so that only the old timer leads it on (`Load Bot Config` 34 in `AB_M_BOT`).
    pub fn revived(&self, last: &Self, now: f64, dice: &mut Dice) -> Self {
        let mut wings = self.clone();
        wings.run(self.flying.shares, now, dice);
        wings.keep(last, true);
        wings
    }

    /// Ends what a death ends (`Disable Bot` 636 in `AB_M_BOT`).
    pub fn die(&mut self, now: f64, dice: &mut Dice) {
        self.run(self.flying.lives[0], now, dice);
    }

    /// Goes on with what has begun since it died. Its timer does not begin then (51950).
    pub fn rest(&mut self, now: f64, dice: &mut Dice) {
        self.run(self.flying.lives[1], now, dice);
        self.settle(now, dice);
    }

    /// Returns when it is time for something next.
    pub fn next(&self) -> f64 {
        self.memory.next()
    }

    /// Lets the times begin anew after a time.
    pub fn pass(&mut self, time: f64) {
        self.memory.pass(time);
    }

    /// Begins to fly.
    pub fn begin(&mut self, now: f64, dice: &mut Dice) {
        self.run(self.flying.begin, now, dice);
    }

    /// Tells its rules how large the body is now.
    pub fn measure(&mut self, marks: &Marks) {
        self.flying.ends.measure(&mut self.memory, marks);
    }

    /// Looks for the floor and the ceiling around the middle of the bot, as its game does anew in each frame (`CheckWallDistance` 76265 to 76417 in `AB_M_BOT`). One that is around the
    /// place from which it looks is just there. The body of the player can be such a floor or ceiling too.
    pub fn look(&mut self, obstacles: &Obstacles, guest: Option<Capsule>, middle: Point) {
        let Flying {
            surfaces, marks, ..
        } = self.flying;
        let [down, up] = marks.map(|place| self.memory.get(place));
        let starts = [middle.z - down, middle.z + up];
        for ((place, start), way) in surfaces.iter().zip(starts).zip(self.ways()) {
            let start = Point::new(middle.x, middle.y, start);
            let seen = seen(obstacles, start, way);
            let guest = guest.and_then(|guest| guest.way(start, Point::new(0.0, 0.0, way)));
            let height = guest.map_or(seen, |far| way * (way * seen).min(way * start.z + far));
            self.memory.set(*place, height);
        }
    }

    /// Returns in which directions it looks for a floor and a ceiling: down and up, but the other way with a range below 0 (`Get Wall Detection Vectors New` 3116 and 3665 in `AB_M_BOT`).
    fn ways(&self) -> [f64; 2] {
        let sights = self.flying.sights.map(|place| self.memory.get(place));
        let turns = sights.map(|sight| if sight < 0.0 { -1.0 } else { 1.0 });
        [-turns[0], turns[1]]
    }

    /// Looks for them along a body that leans in this direction. Its own ways count then, but its game only takes their height (`AB_M_BOT` 52989 and
    /// 54119).
    pub fn look_along(
        &mut self,
        obstacles: &Obstacles,
        guest: Option<Capsule>,
        middle: Point,
        up: Point,
    ) {
        let Flying {
            surfaces,
            marks,
            lean,
            ..
        } = self.flying;
        self.memory.set(*lean, up.z);
        let looks = self.ways();
        for (((place, mark), out), way) in surfaces.iter().zip(marks).zip([-1.0, 1.0]).zip(looks) {
            let (mark, out, way) = (self.memory.get(*mark), up * out, up * way);
            let start = middle + out * mark;
            let far = if obstacles.contains(start) {
                Some(0.0)
            } else {
                obstacles.way(start, way)
            };
            let guest = guest.and_then(|guest| guest.way(start, way));
            let far = far
                .into_iter()
                .chain(guest)
                .fold(SIMULATION.zones.endless, f64::min);
            self.memory
                .set(*place, middle.z + mark.copysign(out.z) + way.z * far);
        }
    }

    /// Begins a frame, in which it has not flown yet.
    pub fn begin_frame(&mut self) {
        self.has_flown = false;
    }

    /// Flies for a frame with a factor for the speed, and returns the height of its middle then. It does so before its body moves, and in the frame in which
    /// it begins to fly at the end of that (`FlyUp/Down_TL`, 77967 in `AB_M_BOT`).
    pub fn fly(&mut self, height: f64, lift: f64, now: f64, dice: &mut Dice) -> Option<f64> {
        let flying = self.flying;
        if self.has_flown || self.memory.get(flying.flies) == 0.0 {
            return None;
        }
        self.has_flown = true;
        self.memory.set(flying.height, height);
        self.memory.set(flying.place, height);
        self.memory.set(flying.lift, lift);
        let (moves, _, told) = flying.moves;
        self.run(moves, now, dice);
        self.has_moved = self.memory.has_told(told);
        self.begun = None;
        if self.has_moved {
            self.run(flying.arrive, now, dice);
        }
        Some(self.memory.get(flying.place))
    }

    /// Tells its rules how high it is and the factor for its speed, as long as it has not begun to fly. Its first step comes as it does so, and leads on from there.
    pub(super) fn wait_at(&mut self, height: f64, lift: f64) {
        let flying = self.flying;
        if self.memory.get(flying.flies) == 0.0 {
            self.memory.set(flying.height, height);
            self.memory.set(flying.lift, lift);
        }
    }

    /// Returns how far up its first step has led it, if it has begun to fly since the last time. The time line sends an update as it begins, and still runs for the whole frame after that
    /// (`PlayFromStart` 77934 and 77967 in `AB_M_BOT`, 0x143073010).
    pub(super) fn take_off(&mut self) -> Option<f64> {
        self.begun.take()
    }

    /// Finds out which part of the whole speed it takes, once all is done that has come of its last step. If a way ended with that on which an event has sent it, it already has the speed of the next
    /// direction (`Update Movement Speed` 78569 after 23972 in `AB_M_BOT`).
    pub fn end_move(&mut self, now: f64, dice: &mut Dice) {
        if std::mem::take(&mut self.has_moved) {
            let (_, ends, _) = self.flying.moves;
            self.run(ends, now, dice);
        }
    }

    /// Counts as alive from now on, or not yet. Until then, a new direction neither begins its time nor delays the other axes (`Is Disabled?`, 51950 and `Add Movement Dodge Cooldowns` 7963 in
    /// `AB_M_BOT`).
    pub(super) fn count_as_alive(&mut self, lives: bool, now: f64, dice: &mut Dice) {
        self.run(self.flying.lives_on[usize::from(lives)], now, dice);
    }

    /// Returns the steps in which it looks up and down from a height, unless it is blind.
    pub fn looks(&mut self, height: f64) -> &'static [Rule] {
        let flying = self.flying;
        self.memory.set(flying.height, height);
        if self.memory.get(flying.is_blind) == 0.0 {
            &flying.looks
        } else {
            &[]
        }
    }

    /// Flies for a whole frame that ends at a moment, with the target of a bot at a place that moves in no other way, and returns its height then.
    pub fn step(&mut self, obstacles: &Obstacles, middle: Point, now: f64, dice: &mut Dice) -> f64 {
        self.begin_frame();
        let flown = self.fly(middle.z, 1.0, now, dice).unwrap_or(middle.z);
        self.settle(now, dice);
        self.end_move(now, dice);
        self.wait_at(flown, 1.0);
        self.look(obstacles, None, Point { z: flown, ..middle });
        for rule in self.looks(flown) {
            self.run(*rule, now, dice);
            self.settle(now, dice);
        }
        for (number, _) in self
            .count_down(self.frame)
            .into_iter()
            .enumerate()
            .filter(|it| it.1)
        {
            self.go_on(number, now, dice);
            self.settle(now, dice);
        }
        if self.end() < before(now) {
            self.end_timer(now, dice);
            self.settle(now, dice);
            self.end_time();
        }
        let flown = flown + self.take_off().unwrap_or_default();
        let flown = self.fly(flown, 1.0, now, dice).unwrap_or(flown);
        self.settle(now, dice);
        self.end_move(now, dice);
        flown
    }

    /// Ends what it does with a new direction if there are no events and no other axes that answer to that.
    pub fn settle(&mut self, now: f64, dice: &mut Dice) {
        let rest = self.hold();
        if rest != 0.0 {
            self.answer(rest, now, dice);
        }
        if self.cooled.take().is_some() {
            self.finish(now, dice);
        }
    }

    /// Tells which of its delays wait.
    pub(super) fn delayed(&self) -> [Since; 3] {
        self.memory.delayed(&self.flying.delays)
    }

    /// Lets a frame pass for its delays, and tells which of them are over. Those that begin while it looks around already lose the frame in which it does so.
    pub fn count_down(&mut self, frame: f64) -> [bool; 3] {
        self.memory.count_down(&self.flying.delays, frame)
    }

    /// Forgets some of its delays, as if they had never begun.
    pub(super) fn halt(&mut self, which: [bool; 3]) {
        self.memory.halt(&self.flying.delays, which);
    }

    /// Does what it has waited for with a delay.
    pub fn go_on(&mut self, number: usize, now: f64, dice: &mut Dice) {
        self.run(self.flying.delays[number], now, dice);
    }

    /// Returns when its timer ends.
    pub fn end(&self) -> f64 {
        let [end] = self.memory.ends(&self.flying.timers);
        end
    }

    /// Does what its timer wants, which is over.
    pub fn end_timer(&mut self, now: f64, dice: &mut Dice) {
        let [rule] = self.flying.timers;
        self.memory.end(rule);
        self.run(rule, now, dice);
    }

    /// Ends the time after which its timer has let it go on. That counts as active until everything is done that came of its end, unless another one has begun
    /// (0x142a180e0 and 0x14306d5e0).
    pub fn end_time(&mut self) {
        let [rule] = self.flying.timers;
        if self.memory.finish(rule) {
            self.memory.set(self.flying.active, 0.0);
        }
    }

    /// Tells whether its timer belongs to the rule with a number.
    pub(super) fn is_timer(&self, rule: usize) -> bool {
        let [timer] = self.flying.timers;
        timer.number() == rule
    }

    /// Returns what its rules remember, which knows the clock of its timers.
    pub(super) fn memory(&mut self) -> &mut Memory {
        &mut self.memory
    }

    /// Ends what it does with a new direction, once the other axes have answered to that.
    pub fn finish(&mut self, now: f64, dice: &mut Dice) {
        self.run(self.flying.finish, now, dice);
    }

    /// Returns what it still has to do with its new direction once its events have answered to that, so that they can give it another one meanwhile
    /// (`OnDirectionChangedUD`, 1005 and 1038 in `AB_M_BOT`).
    pub(super) fn hold(&mut self) -> f64 {
        let (_, place) = self.flying.answer;
        let rest = self.memory.get(place);
        self.memory.set(place, 0.0);
        rest
    }

    /// Does that then.
    pub(super) fn answer(&mut self, rest: f64, now: f64, dice: &mut Dice) {
        let (rule, place) = self.flying.answer;
        self.memory.set(place, rest);
        self.run(rule, now, dice);
    }

    /// Tells whether what it did last has given it another direction.
    pub fn has_turned(&self) -> bool {
        self.memory.has_told(self.flying.turned)
    }

    /// Tells whether it has found a floor and a ceiling too close when it last looked for them.
    pub(super) fn close(&self) -> [bool; 2] {
        self.flying.close.map(|place| self.memory.get(place) != 0.0)
    }

    /// Tells whether its flight takes a part of its whole speed (`Fly Normalize Movement Speed`).
    pub fn normalizes(&self) -> bool {
        self.memory.get(self.flying.normalizes) != 0.0
    }

    /// Notes by which time a new direction delays the other axes, and how far up a first step has led it.
    fn note(&mut self) {
        let Flying {
            moves: (_, _, moved),
            place,
            height,
            ..
        } = self.flying;
        if self.memory.has_told(*moved) {
            self.begun = Some(self.memory.get(*place) - self.memory.get(*height));
        }
        let [cooldown, told] = self.flying.cooled;
        if self.memory.has_told(told) {
            self.cooled = Some(self.memory.get(cooldown));
        }
    }

    /// Takes a way up or down that an event gives the bot. Tells whether that is another direction.
    pub fn send(&mut self, way: f64, now: f64, dice: &mut Dice) -> bool {
        self.memory.set(self.flying.asked, way);
        self.run(self.flying.send, now, dice);
        self.memory.has_told(self.flying.turned)
    }

    /// Returns the way on which an event has last sent it, or 0 (`NextFlyDistance` in `AB_M_BOT`).
    pub fn sent(&self) -> f64 {
        self.memory.get(self.flying.sent)
    }

    /// Delays its next direction by a time, or takes it at once, if that is soon and its game does so (`Add Movement Dodge Cooldowns`
    /// in `AB_M_BOT`).
    pub fn cool(&mut self, time: f64, now: f64, dice: &mut Dice) {
        self.memory.set(self.flying.delay, time);
        self.run(self.flying.cool, now, dice);
    }

    /// Returns the direction that the bot chose: above 0 for up, below for down, and 0 for a rest.
    pub fn direction(&self) -> f64 {
        self.memory.get(self.flying.direction)
    }

    /// Returns which part of a whole speed the flight leaves for the way to the sides, ahead and back. If it takes any, that comes from the square of the whole one,
    /// so one below 0 counts like the one above (`Update Movement Speed` 118 and 805 in `AB_M_BOT`).
    pub fn level(&self, whole: f64) -> f64 {
        let whole = if self.normalizes() {
            whole.abs()
        } else {
            whole
        };
        level(whole, self.memory.get(self.flying.drain))
    }

    /// Runs a rule.
    pub fn run(&mut self, rule: Rule, now: f64, dice: &mut Dice) {
        let program = &self.flying.program;
        program.run(rule, &mut self.memory, now, &mut || dice.roll());
        self.note();
    }
}

/// Returns the height of the first thing up or down from a place, which is that of the place itself if something is around that.
fn seen(obstacles: &Obstacles, start: Point, way: f64) -> f64 {
    let far = if obstacles.contains(start) {
        0.0
    } else {
        let far = obstacles.way(start, Point::new(0.0, 0.0, way));
        far.unwrap_or(SIMULATION.zones.endless)
    };
    start.z + way * far
}

/// Returns how fast a bot is on the level if its whole speed is limited and it flies up or down this fast, in numbers of 32 bits (`Update Movement Speed` 118 to 689 in
/// `AB_M_BOT`).
pub fn level(whole: f64, flown: f64) -> f64 {
    if flown == 0.0 {
        return whole;
    }
    let [whole, flown] = [whole, flown].map(|speed| speed as f32);
    f64::from((whole * whole - flown * flown).max(0.0).sqrt())
}

#[cfg(test)]
mod tests;
