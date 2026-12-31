//! Bots that walk to a place beside them, which they only choose again after some frames, and that stop, crouch and jump by looping timers
//! (docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

#[cfg(test)]
mod tests;

use super::takes::Takes;
use super::tries::Tries;
use contracts::scenario::profiles::Range;
use geometry::maths::Maths;
use geometry::space::Point;
use logic::beats::{Timer, Watch, lasting};
use physics::easing::Following;
use physics::heights::dice::Dice;
use physics::walking::moved;
use serde::Deserialize;
use std::array::from_fn;
use std::mem;

/// How a bot moves with one of its patterns in a game that lets it walk to places.
#[derive(Clone, Debug)]
pub struct Gait {
    /// Where the places are.
    pub markers: Markers,
    /// How it falls fast, if something brakes that.
    pub brake: Option<FallBrake>,
    /// Its looping timers.
    pub tries: Tries,
    /// How it crouches.
    pub squat: Low,
    /// Speed up of its jumps in the air.
    pub jump: f64,
    /// Room above its body that these need.
    pub room: f64,
    /// How many jumps it has until it lands, also if it has no key for them.
    pub jumps: u32,
    /// How its size depends on its health or on the time, if it does.
    pub shrinking: Option<Shrinking>,
    /// How large its body is.
    pub build: Build,
    /// How fast its time goes. Its timers do not follow that (`CustomTimeDilation`).
    pub haste: f64,
    /// Whether it stands on floors with a flat base instead of its round end (`bUseFlatBaseForFloorChecks`).
    pub is_flat: bool,
    /// The recorded movement that it repeats, if it does that.
    pub takes: Option<Takes>,
    /// Which of its patterns it takes.
    pub profiles: Profiles,
    /// Whether it has no movement of its own, so that timers go on that have begun since its last death if it had one then.
    pub is_still: bool,
    /// Whether its directions come from recordings, so that those timers do not decide about them any more (`MovType`).
    pub is_led: bool,
    /// How such a timer decides with the file of this bot.
    pub leftover: Leftover,
    /// The radius of the body of the player and half of its height.
    pub guest: [f64; 2],
    /// The body that the bot has before its first life.
    pub blank: Blank,
}

/// What the file of a bot without a movement of its own says about the timers that have begun since its last death.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Leftover {
    /// Whether it chooses after a rest with the chance of one side first, and not of each in turns (2566 in `AB_M_BOT`).
    pub draws_from_rest: bool,
    /// Whether a new direction on one axis delays the others (`Load Bot Config`, `Enable Movement/ Fly Dodge Cooldown`).
    pub cools: bool,
    /// By which time it does.
    pub cooldown: Range,
    /// Whether an axis whose time ends before that joins at once.
    pub joins: bool,
}

/// The body with which a game makes all bots at the origin, long before it needs them (`Add Bots To Pool` 34 to 38 in `AI_Spawner_Manager`, and the capsule
/// in the template of `AB_M_BOT`).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blank {
    /// The radius of its capsule.
    pub radius: f64,
    /// Half of its height.
    pub half: f64,
    /// How high it steps (0x1429ef5bf).
    pub step: f64,
    /// The least part up of the floors that carry it (0x1429ef5ab).
    pub least: f64,
}

/// Where the places are to which a bot walks, and how often it chooses one (`UpdateNextMovementPosition` in `AB_M_BOT`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Markers {
    /// How far they are from its middle to the sides, ahead and back.
    pub way: f64,
    /// The same ahead and back as parts of that, if it also walks to a side.
    pub parts: [f64; 2],
    /// How long a new bot stands.
    pub first: f64,
    /// After how many frames it chooses again.
    pub frames: f64,
    /// Whether it only takes other directions on the ground.
    pub keeps_direction: bool,
    /// How far behind the place to which it walks it looks, if there is no player any more.
    pub beyond: f64,
    /// The tangent of the largest angle by which its controller does not turn it.
    pub still: f64,
    /// How far its eyes are above its middle for its controller.
    pub eyes: f64,
    /// How near on the level the place has to be so that the bot is there and gets no input any more (`Goal::follow`).
    pub near: f64,
    /// How far above or below its feet the place can be then, as a part of half of its height.
    pub tall: f64,
    /// The square of a way, or of the level part of a direction, below which that counts as none.
    pub nothing: f64,
}

/// What brakes a bot that falls too fast (`Check & Limit Terminal Velocity` in `AB_M_BOT`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FallBrake {
    /// The speed down above which that is so.
    pub speed: f64,
    /// How the rest goes away. Without a share, it loses all of it at once.
    pub pace: Following,
}

/// How large the body of a bot is, as parts of its usual size (`LoadBotModel` and `Update Bot Size By Multiplier` in `AB_M_BOT`). It has
/// a middle part between two round ends, which are as wide as that.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Build {
    /// How wide it is. That of a box is the way from its front to its back, which its capsule follows too.
    pub wide: Range,
    /// How wide a box is from its left to its right side, which is drawn on its own.
    pub across: Option<Range>,
    /// The part of its height that does not depend on that, which is its middle part.
    pub long: Range,
    /// The part of its height that grows with its width, which is that of its ends.
    pub round: f64,
    /// How large its head is, as a part of its usual size, if chance decides that.
    pub head: Option<Range>,
    /// Whether chance decides how large it is.
    pub is_random: bool,
    /// Whether it is drawn anew with each change of its size, and not only in each life.
    pub is_restless: bool,
    /// Whether its middle part gets shorter while it crouches.
    pub bends: bool,
    /// The radius of the capsule with which it moves and half of the height of that, at its usual size, if these are not those of its body. The feet of both are at the same
    /// place. That is so for a bot with a model, and each change of its size puts that back to where it was at first (`LoadBotModel` 3439 to 3892 and `Update Bot Size By
    /// Multiplier` 3636 to 4089 in `AB_M_BOT`).
    pub capsule: Option<[f64; 2]>,
}

impl Build {
    /// Returns how wide it is and how long its middle part is.
    pub fn draw(&self, dice: &mut Dice) -> [f64; 2] {
        if self.is_random {
            [self.wide, self.long].map(|range| dice.within(range))
        } else {
            [self.wide.min, self.long.min]
        }
    }

    /// Returns how large its head is as a life begins, and from the first change of its size on. The game draws both on their own (`LoadBotModel` 293, 2488 and 6957 and `Update Bot Size By
    /// Multiplier` 1152 in `AB_M_BOT`).
    pub fn heads(&self, dice: &mut Dice) -> [f64; 2] {
        self.head
            .map_or([1.0; 2], |range| from_fn(|_| dice.within(range)))
    }

    /// Returns how wide a body with this width is from its left to its right side, as a multiple of that.
    pub fn aside(&self, wide: f64, dice: &mut Dice) -> f64 {
        let across = self.across.filter(|_| wide > 0.0);
        across.map_or(1.0, |range| if self.is_random { dice.within(range) } else { range.min } / wide)
    }
}

/// What the size of a bot follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leader {
    /// The share of its health that is left.
    Health,
    /// The share of the time of the run that is left. A new bot has the size for that at once.
    Time,
}

/// How the size of a bot follows something (`Health_Based_Size_Shifting_TL__UpdateFunc` and
/// `Session_Time_Size_Shifting_TL__UpdateFunc` in `AB_M_BOT`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shrinking {
    /// What it follows.
    pub leader: Leader,
    /// Its size without anything left, as a part of its own.
    pub smallest: f64,
    /// How it goes to its new size.
    pub pace: Following,
}

impl Shrinking {
    /// Returns the size that belongs to a share that is left (`Lerp`, 51810 and 58311 in `AB_M_BOT`).
    pub fn goal(&self, left: f64) -> f64 {
        let smallest = self.smallest as f32;
        f64::from(left as f32 * (1.0 - smallest) + smallest)
    }

    /// Returns the size after a frame of some length, with the one before it and the share that is left (51861 and 58362 in `AB_M_BOT`).
    pub fn size(&self, size: f64, left: f64, frame: f64) -> f64 {
        self.pace.follow(size, self.goal(left), frame)
    }
}

impl FallBrake {
    /// Returns the speed up after a frame. Only a fall brakes, also towards a limit below 0, which leads up (`Check & Limit Terminal Velocity` 82 to 392).
    pub fn slow(self, speed: f64, frame: f64) -> f64 {
        let (now, most) = (speed as f32, self.speed as f32);
        if now >= 0.0 || now.abs() <= most {
            speed
        } else {
            self.pace.follow(speed, -self.speed, frame)
        }
    }
}

/// A place with its height, to which a bot walks.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Place {
    /// Where it is on the map.
    level: [f64; 2],
    /// How high it is.
    height: f64,
}

impl Place {
    /// Returns that of a point.
    fn at(Point { x, y, z }: Point) -> Self {
        Self {
            level: [x, y],
            height: z,
        }
    }

    /// Returns that of the feet of a bot with half of a height.
    fn below(Point { x, y, z }: Point, half: f64) -> Self {
        Self {
            level: [x, y],
            height: z - half,
        }
    }

    /// Tells whether a bot with half of a height is there: near enough on the level, and with its feet not too far above or below. How wide it is does not
    /// matter: it has a tenth of the radius that the capsule of `AB_M_BOT` had at first (0x1433d0647, 0x142b9bae0, 0x1433c1a00).
    fn is_reached(&self, markers: &Markers, middle: Point, half: f64) -> bool {
        let way = moved(self.level, [middle.x, middle.y], -1.0);
        let is_level = (self.height - (middle.z - half)).abs() <= markers.tall * half;
        way[0].hypotenuse(way[1]) <= markers.near && is_level
    }

    /// Returns the direction there from the feet of a bot with half of a height, without its part up. There is none if it is right above or below them
    /// (`FollowPathSegment` 0x1433b4120, and 0x142a05b90).
    fn direction(&self, markers: &Markers, middle: Point, half: f64) -> Option<[f64; 2]> {
        let way = moved(self.level, [middle.x, middle.y], -1.0);
        let level = way[0].hypotenuse(way[1]);
        let whole = level.hypotenuse(self.height - (middle.z - half));
        let is_any =
            whole * whole >= markers.nothing && (level / whole).whole_power(2) >= markers.nothing;
        is_any.then(|| way.map(|part| part / level))
    }
}

/// What makes a bot walk to its place: the behavior tree of its controller, which asks for a way there in every other frame, and the path follower, which leads
/// it along the way (docs/app.md).
#[derive(Debug, Clone, Copy)]
struct Follower {
    /// The place as the controller knew it when the frame began.
    known: Place,
    /// Where the way begins that the bot follows, which is at its feet, and the place at its end.
    path: Option<[Place; 2]>,
    /// Whether the tree asks for a way in this frame.
    asks: bool,
    /// Where the path follower has led in the last frame, which is where the next movement goes.
    input: Option<[f64; 2]>,
}

/// The place to which a bot walks.
#[derive(Debug, Clone, Copy)]
pub struct Goal {
    /// The place (`NextMovementPosition`).
    place: Place,
    /// What leads the bot there.
    follower: Follower,
    /// Where it leads from the bot: ahead and to the right.
    pub ways: [f64; 2],
    /// The clock of its game.
    watch: Watch,
    /// The timer after which the bot chooses again.
    timer: Timer,
    /// Whether the timers of the frame run now.
    is_late: bool,
    /// The same in the time of the bot, by which its timers have an order.
    due: f64,
    /// Whether it has not changed its direction yet, which is not told for the first time.
    is_new: bool,
    /// Where the same bot wanted to go when its last life ended, or the origin if it has never lived.
    last: Point,
}

impl Goal {
    /// Begins a life at a place, where the bot stands at first, in a game with frames of some seconds. In its last life, it wanted to go to another one.
    pub fn new(markers: Option<&Markers>, beat: f64, middle: Point, last: Point) -> Self {
        let (watch, mut timer) = (Watch::default(), Timer::new());
        timer.set(&watch, markers.map_or(0.0, |markers| markers.first));
        let place = Place::at(middle);
        Self {
            place,
            follower: Follower {
                known: place,
                path: None,
                asks: true,
                input: None,
            },
            ways: [0.0; 2],
            watch,
            timer,
            is_late: false,
            due: markers.map_or(f64::INFINITY, |markers| lasting(markers.first, beat)),
            is_new: true,
            last,
        }
    }

    /// Returns the place to which the bot wants to go.
    pub fn place(&self) -> Point {
        let Place {
            level: [x, y],
            height,
        } = self.place;
        Point::new(x, y, height)
    }

    /// Lets the behavior tree take its first step in the frame in which the bot appears, after all timers. The controller has learned in the begin of that
    /// frame where the bot wanted to go, which is still the place of its last life (docs/app.md).
    pub fn appear(&mut self, markers: &Markers, middle: Point, half: f64) {
        let last = Place::at(self.last);
        let path =
            (!last.is_reached(markers, middle, half)).then_some([Place::below(middle, half), last]);
        self.follower = Follower {
            path,
            asks: false,
            ..self.follower
        };
    }

    /// Begins a frame of the game with a length. What is set in it counts from its end. The controller learns now where the place is (`AB_Bot_Controller` 264).
    pub fn begin_frame(&mut self, frame: f64) {
        self.watch.pass(frame);
        self.is_late = false;
        self.follower.known = self.place;
    }

    /// Leads the bot along its way, after its movement and everything else that comes before the timers. That counts for the next movement. The bot has some half of
    /// its height, and may fall, in which it does not notice that it is there. Only after that does the tree ask for a way to the place that the
    /// controller knows, but only in every other frame: in the ones between, it has come to its end and begins anew (docs/app.md).
    pub fn follow(&mut self, markers: &Markers, middle: Point, half: f64, falls: bool) {
        let Follower {
            known,
            path,
            asks,
            input,
        } = &mut self.follower;
        *path = path.filter(|[_, place]| falls || !place.is_reached(markers, middle, half));
        *input = path.and_then(|[_, place]| place.direction(markers, middle, half));
        if *asks {
            *path = (!known.is_reached(markers, middle, half))
                .then_some([Place::below(middle, half), *known]);
        }
        *asks = !*asks;
    }

    /// Returns the direction in which the next movement of the bot leads, if it has any input.
    pub fn input(&self) -> Option<[f64; 2]> {
        self.follower.input
    }

    /// Notes that the timers of the frame run now.
    pub fn end_frame(&mut self) {
        self.is_late = true;
    }

    /// Ends the time until it chooses again, because the bot dies.
    pub fn stop(&mut self) {
        self.timer.clear();
        self.due = f64::INFINITY;
    }

    /// Returns when it is time to choose again, in the time of the bot.
    pub fn due(&self) -> f64 {
        self.due
    }

    /// Tells whether it is time to choose again. The clock has to be beyond the end of the time, not at it (0x143079108).
    pub fn is_over(&self) -> bool {
        self.is_late && self.timer.due(&self.watch).is_some()
    }

    /// Begins the time until it chooses again after the end of a frame of some seconds (0x143079612), which is some frames of the bot long. These are shorter or longer than those of the game if
    /// the bot is slower or faster (0x142a37da1). The time has 32 bits (65556 in `AB_M_BOT`).
    pub fn renew(&mut self, markers: &Markers, [beat, haste]: [f64; 2], now: f64) {
        let time = f64::from(beat as f32 * haste as f32 * markers.frames as f32);
        self.due = now + lasting(time, beat);
        self.timer.set(&self.watch, time);
    }

    /// Tells which directions change with some ways ahead and to the right: those to the sides, and those ahead and back.
    pub fn turned(&mut self, wanted: [f64; 2]) -> [bool; 2] {
        if wanted == self.ways || mem::take(&mut self.is_new) {
            return [false; 2];
        }
        [1, 0].map(|axis| wanted[axis] != self.ways[axis])
    }

    /// Takes the place where the bot is, because something else moves it.
    pub fn stay(&mut self, middle: Point) {
        self.place = Place::at(middle);
    }

    /// Takes the place to which its ways lead from the middle of the bot, which looks ahead and has its right side somewhere.
    pub fn lead(&mut self, markers: &Markers, middle: Point, [front, right]: [[f64; 2]; 2]) {
        let [ahead, aside] = self.ways;
        let part = if aside == 0.0 {
            1.0
        } else {
            markers.parts[usize::from(ahead < 0.0)]
        };
        let place = moved([middle.x, middle.y], front, ahead * part * markers.way);
        self.place = Place {
            level: moved(place, right, aside * markers.way),
            height: middle.z,
        };
    }

    /// Returns where the point is on the map that is some way behind the end of the way that the bot follows, in the direction in space in which that leads
    /// (0x1433bfa70, 0x1433d03da and 0x1433d3030).
    pub fn beyond(&self, markers: &Markers) -> Option<[f64; 2]> {
        self.follower.path.map(|[from, Place { level, height }]| {
            let way = moved(level, from.level, -1.0);
            let whole = way[0].hypotenuse(way[1]).hypotenuse(height - from.height);
            if whole * whole < markers.nothing {
                level
            } else {
                moved(level, way, markers.beyond / whole)
            }
        })
    }
}

/// Which pattern a bot takes (`SwapMovProfileATimer` and `Respawn Bot At Location & Initiate` in `AB_M_BOT`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Profiles {
    /// The chances of all patterns, as parts of their sum.
    pub weights: Box<[f64]>,
    /// Whether they follow each other.
    pub in_order: bool,
    /// Whether chance decides with which one a life begins. It is the first one otherwise.
    pub draws_first: bool,
    /// How long a bot keeps its only pattern before it takes that anew, if it comes back as the same one and its settings say that it swaps
    /// them. Its first life does not do so, because only that looks how many there are (6189, but not 5516).
    pub again: Option<Range>,
}

impl Profiles {
    /// Returns the number of the pattern with which a life begins.
    pub fn first(&self, dice: &mut Dice) -> usize {
        if self.draws_first {
            self.drawn(0, dice)
        } else {
            0
        }
    }

    /// Returns the number of the pattern that follows another one, and keeps the one that chance last found.
    pub fn next(&self, last: usize, found: &mut usize, dice: &mut Dice) -> usize {
        if self.in_order {
            return if last + 1 < self.weights.len() {
                last + 1
            } else {
                0
            };
        }
        *found = self.drawn(*found, dice);
        *found
    }

    /// Draws a pattern. The game looks its end up by its start, so one after a weight of 0 has the end of that and is hardly ever
    /// found, and then the last one stays. The same holds for each one that begins where another one before it does, because some weights are below 0.
    fn drawn(&self, last: usize, dice: &mut Dice) -> usize {
        if self.weights.len() < 2 {
            return 0;
        }
        let start = |number: usize| self.weights[..number].iter().sum::<f64>();
        let drawn = dice.roll() * start(self.weights.len());
        let first = |begin: f64| (0..self.weights.len()).find(|other| start(*other) == begin);
        let is_found = |number: &usize| {
            let begin = start(*number);
            let end = first(begin).map_or(begin, |first| start(first + 1));
            begin <= drawn && drawn <= end
        };
        let found = (0..self.weights.len()).rfind(is_found);
        found.unwrap_or(last)
    }
}

/// How a bot crouches, with the parts of the middle of its body and of its speed that it keeps (`CrouchTL__UpdateFunc` 102305).
#[derive(Debug, Clone, Copy)]
pub struct Low {
    /// Those of its pattern. A recording and a bot that does not move have none, so those of the last pattern of the same body stay, whatever kind of bot that was.
    pub parts: Option<[f64; 2]>,
    /// Those of its own, which count instead.
    pub own: [Option<f64>; 2],
    /// How long its way down takes.
    pub time: f64,
}

impl Low {
    /// Returns the parts that count, with those that the last pattern left.
    pub fn counting(&self, left: [f64; 2]) -> [f64; 2] {
        [0, 1].map(|part| self.own[part].unwrap_or(left[part]))
    }
}
