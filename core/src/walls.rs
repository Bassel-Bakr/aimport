//! How bots turn around in their room, and how to compare two of them.
//!
//! A bot may turn around at walls, or each time that it is slow, which also happens without a wall.
//! Runs are played frame by frame between the outlines of what is solid around the bot. Its places are
//! written down at fixed times and compared like heights. All chance comes from fixed seeds, so
//! everything here gives the same result each time and on each computer.

use std::ops;

use crate::distances::{FRAME, FRAMES, SAMPLE, SPREAD, draw};
use crate::heights::dice::Dice;
use crate::heights::look::{Counts, Look, Scales};
use crate::model::map::{Map, Obstacles, Outline};
use crate::model::profiles::{Bot, Held, Jumps, Movement, Pattern, Range, Swing, WallTurn};
use crate::model::space::Point;

/// Acceleration of a fall with the gravity 1.
const GRAVITY: f64 = 980.0;

/// How far the bot moves until what is near it is collected again.
const STRIDE: f64 = 300.0;

/// Height of a room without a ceiling.
const OPEN: f64 = 100_000.0;

/// Smallest size of the places in one direction that is compared.
const SMALLEST: f64 = 100.0;

/// How much room beside the places is looked at, as a share of their size.
const MARGIN: f64 = 0.25;

/// Highest values that a first look at a bot tells apart: its speed and the time of a move.
const FIRST_SCALES: [f64; 2] = [3000.0, 60.0];

/// The same for all others, as multiples of the means in the first one.
const SCALES: [f64; 2] = [4.0, 5.0];

/// Number of differences that a look has.
const PARTS: f64 = 7.0;

/// Seconds at the start of a run in which a bot still gains its speed.
const START: f64 = 1.0;

/// Number of ways to one side from which their usual time is known.
const ENOUGH: usize = 6;

/// How long a bot does not turn around because it is slow after it has turned around.
const GRACE: f64 = 0.35;

/// Shortest time until a bot turns around at a wall.
const SOONEST: f64 = 0.001;

/// How much a whole speed can be off by rounding, as a share.
const ROUNDING: f64 = 1e-7;

/// How often a bot at its whole speed counts as slower than that by rounding. It is between 0.1 and 0.8
/// for different speeds.
const ROUNDED: f64 = 0.45;

/// A side of the bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Its left.
    Left,
    /// Its right.
    Right,
}

impl Side {
    /// Both sides.
    pub const ALL: [Self; 2] = [Self::Left, Self::Right];

    /// Returns the other side.
    pub fn opposite(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }

    /// Returns how far a way to this side leads to the right.
    fn sign(self) -> f64 {
        match self {
            Self::Left => -1.0,
            Self::Right => 1.0,
        }
    }
}

/// A bot in its room. Everything about its runs depends on this.
#[derive(Debug, Clone)]
pub struct Walker {
    /// How it moves.
    movement: Movement,
    /// Its radius.
    radius: f64,
    /// Its own movement to the left and the right.
    sideways: Swing,
    /// Its own movement ahead and back.
    forward: Option<Swing>,
    /// Its own movement up and down.
    upward: Option<Swing>,
    /// Its jumps.
    jumps: Option<Jumps>,
    /// The distance from the player that it keeps.
    distance: Range,
    /// When it turns around.
    walls: WallTurn,
    /// What is solid at its height.
    room: Vec<Outline>,
    /// Where the player is.
    player: [f64; 2],
    /// Where it can start.
    starts: Vec<[f64; 2]>,
    /// How far it can move down and up from there.
    heights: [f64; 2],
}

impl Walker {
    /// Returns the bot for one of its patterns, if it moves to the sides and turns around at walls.
    pub fn new(
        name: &str,
        bot: &Bot,
        pattern: &Pattern,
        map: &Map,
        obstacles: &Obstacles,
    ) -> Option<Self> {
        let areas = map.areas(name);
        let place = areas.first()?.position;
        let player = map.player_spawns.first()?.position;
        let movement = &bot.character.movement;
        let half = bot.character.hitbox.height / 2.0;
        let free = |up: f64| obstacles.way(place, Point::new(0.0, 0.0, up));
        let below = free(-1.0).unwrap_or(half);
        let above = free(1.0).unwrap_or(OPEN);
        let sideways = pattern.sideways?;
        let walls = pattern.walls?;
        let moves = movement.speed > 0.0 && sideways.there.max + sideways.back.max > 0.0;
        let drop = if movement.floats() { 0.0 } else { half - below };
        let middle = place.z + drop;
        let step = movement.step_height.clamp(1.0, half.max(1.0));
        moves.then(|| Self {
            movement: movement.clone(),
            radius: bot.character.hitbox.radius,
            sideways,
            forward: pattern.forward,
            upward: pattern.upward,
            jumps: pattern.jumps,
            distance: pattern.distance.unwrap_or(Range::new(0.0, f64::INFINITY)),
            walls,
            room: obstacles.outlines([middle - half + step, middle + half - 1.0], middle),
            player: [player.x, player.y],
            starts: areas
                .iter()
                .map(|it| [it.position.x, it.position.y])
                .collect(),
            heights: [(half - below).min(0.0), (above - half).max(0.0)],
        })
    }

    /// Returns its own movement to the sides.
    pub fn sideways(&self) -> &Swing {
        &self.sideways
    }
}

/// What a bot is about to do in a frame.
#[derive(Debug)]
pub struct View<'a> {
    /// The time.
    pub now: f64,
    /// Where it moves by its keys, or will after a pause.
    pub side: Side,
    /// Its whole speed, with that up or down.
    speed: f64,
    /// How much its keys lead it away from the wall that it touches, if it does.
    leads_away: Option<f64>,
    /// Its body.
    body: &'a Body,
    /// Where its right is.
    right: [f64; 2],
    /// Its radius.
    radius: f64,
    /// What is near.
    near: &'a [&'a Outline],
}

impl View<'_> {
    /// Returns how far its surface is from something solid on one side, if that is less than some
    /// distance.
    pub fn gap(&self, side: Side, most: f64) -> Option<f64> {
        if self.body.free >= most {
            return None;
        }
        let way = self.right.map(|part| part * side.sign());
        let edge = moved(self.body.place, way, self.radius);
        let gaps = self.near.iter().map(|outline| way_to(outline, edge, way));
        let gap = gaps.fold(f64::INFINITY, f64::min);
        (gap < most).then_some(gap)
    }
}

/// Decides when a bot turns around between left and right besides its own times.
pub trait Rule {
    /// Whether it can also turn the bot around during a pause, which begins anew then.
    const DURING_PAUSES: bool;

    /// Returns how far from its surface the bot looks for walls.
    fn reach(&self) -> f64;

    /// Hears that the bot turns around by its own time.
    fn turned(&mut self, now: f64);

    /// Tells whether the bot may turn to a side by its own time.
    fn allows(&self, side: Side) -> bool;

    /// Returns the side to which the bot turns now, if it does.
    fn turn(&mut self, view: &View, dice: &mut Dice) -> Option<Side>;
}

/// The rule of a bot that turns around some time after it was slow, or after it touched a wall to which
/// its keys lead.
#[derive(Debug)]
struct Turning {
    /// When it does that.
    walls: WallTurn,
    /// Its highest speed.
    speed: f64,
    /// Until when it does not care about being slow.
    grace: f64,
    /// When it turns around, if it is about to do that.
    pending: f64,
}

impl Turning {
    /// Returns the rule of a bot.
    fn new(walker: &Walker) -> Self {
        Self {
            walls: walker.walls,
            speed: walker.movement.speed,
            grace: 0.0,
            pending: f64::INFINITY,
        }
    }

    /// Tells whether something makes the bot turn around.
    fn is_stopped(&self, view: &View, dice: &mut Dice) -> bool {
        let Some(share) = self.walls.speed else {
            return view.leads_away.is_some_and(|away| away < 0.0);
        };
        let limit = share * self.speed;
        let is_whole = share >= 1.0 && view.speed <= limit * (1.0 + ROUNDING);
        view.now >= self.grace
            && (view.speed < limit * (1.0 - ROUNDING) || (is_whole && dice.roll() < ROUNDED))
    }
}

impl Rule for Turning {
    const DURING_PAUSES: bool = true;

    fn reach(&self) -> f64 {
        0.0
    }

    fn turned(&mut self, now: f64) {
        self.grace = now + GRACE;
        if self.walls.speed.is_some() {
            self.pending = f64::INFINITY;
        }
    }

    fn allows(&self, _: Side) -> bool {
        true
    }

    fn turn(&mut self, view: &View, dice: &mut Dice) -> Option<Side> {
        if view.now >= self.pending {
            self.pending = f64::INFINITY;
            self.grace = view.now + GRACE;
            return Some(view.side.opposite());
        }
        if self.pending == f64::INFINITY && self.is_stopped(view, dice) {
            self.pending = view.now + draw(self.walls.delay, dice).max(SOONEST);
        }
        None
    }
}

/// A movement to and fro with its times.
#[derive(Debug)]
struct Own {
    /// The times, if it moves there.
    swing: Option<Swing>,
    /// Whether it moves back.
    is_back: bool,
    /// When its pause is over.
    rests: f64,
    /// When the time for its way is over.
    until: f64,
}

impl Own {
    /// Begins a run in one of the two directions.
    fn new(swing: Option<Swing>, dice: &mut Dice) -> Self {
        let is_back = dice.roll() >= 0.5;
        let until = swing.map_or(f64::INFINITY, |swing| draw(time_of(&swing, is_back), dice));
        Self {
            swing,
            is_back,
            rests: 0.0,
            until,
        }
    }

    /// Takes a direction, after a pause if one is wanted.
    fn go(&mut self, now: f64, is_back: bool, with_pause: bool, dice: &mut Dice) {
        let Some(swing) = self.swing else { return };
        self.is_back = is_back;
        self.rests = now;
        if with_pause {
            self.rests += draw(swing.pause, dice);
        }
        self.until = self.rests + draw(time_of(&swing, is_back), dice);
    }

    /// Turns around if it is time for that.
    fn pass(&mut self, now: f64, dice: &mut Dice) {
        if now >= self.until {
            self.go(now, !self.is_back, true, dice);
        }
    }

    /// Returns where it moves: 1 there, -1 back, and 0 during a pause.
    fn way(&self, now: f64) -> f64 {
        match self.is_back {
            _ if self.swing.is_none() || now < self.rests => 0.0,
            false => 1.0,
            true => -1.0,
        }
    }
}

/// Returns how long a bot moves there or back.
fn time_of(swing: &Swing, is_back: bool) -> Range {
    if is_back { swing.back } else { swing.there }
}

/// How high a bot is, and how it moves up and down.
#[derive(Debug)]
struct Climb {
    /// Its height above its start.
    height: f64,
    /// Its speed upwards.
    speed: f64,
    /// Whether it stands.
    stands: bool,
    /// How many jumps it has left in the air. It has none before it first lands.
    left: u32,
    /// Whether it holds its jump key.
    is_held: bool,
    /// When it decides about the key again.
    until: f64,
    /// Its own movement up and down.
    upward: Own,
}

impl Climb {
    /// Begins a run.
    fn new(walker: &Walker, dice: &mut Dice) -> Self {
        Self {
            height: 0.0,
            speed: 0.0,
            stands: false,
            left: 0,
            is_held: false,
            until: 0.0,
            upward: Own::new(walker.upward, dice),
        }
    }

    /// Moves it for a frame.
    fn step(&mut self, walker: &Walker, now: f64, dice: &mut Dice) {
        let movement = &walker.movement;
        if movement.flight.is_some() {
            self.fly(movement, now, dice);
        } else if movement.gravity != 0.0 {
            let is_pressed = self.press(walker.jumps, now, dice);
            self.jump(movement, is_pressed);
        }
        let [low, high] = walker.heights;
        let height = self.height + self.speed * FRAME;
        self.height = height.clamp(low, high);
        if height <= low {
            self.speed = 0.0;
            self.stands = !movement.floats();
            self.left = movement.air_jumps.map_or(0, |jumps| jumps.count);
        } else if height >= high {
            self.speed = self.speed.min(0.0);
        }
    }

    /// Changes its speed while it flies.
    fn fly(&mut self, movement: &Movement, now: f64, dice: &mut Dice) {
        let Some(flight) = movement.flight else {
            return;
        };
        self.upward.pass(now, dice);
        let way = self.upward.way(now);
        let [most, gain] = if way >= 0.0 {
            [flight.up_speed, flight.up_acceleration]
        } else {
            [flight.down_speed, flight.down_acceleration]
        };
        let step = gain.abs() * FRAME;
        self.speed += (way * most - self.speed).clamp(-step, step);
    }

    /// Lets it decide about its jump key, and tells whether it presses the key now.
    fn press(&mut self, jumps: Option<Jumps>, now: f64, dice: &mut Dice) -> bool {
        let Some(jumps) = jumps.filter(|_| now >= self.until) else {
            return false;
        };
        let was_held = self.is_held;
        let (is_held, time) = match jumps.held {
            Held::ByChance(share) => (dice.roll() < share, jumps.interval),
            Held::InTurns { pause } if was_held => (false, pause),
            Held::InTurns { .. } => (true, jumps.interval),
        };
        self.is_held = is_held;
        self.until = now + draw(time, dice);
        is_held && !was_held
    }

    /// Lets it jump or fall.
    fn jump(&mut self, movement: &Movement, is_pressed: bool) {
        if self.stands && (is_pressed || (self.is_held && movement.keeps_jumping)) {
            self.speed = movement.jump_speed;
            self.stands = false;
        } else if let Some(jumps) = movement.air_jumps
            && is_pressed
            && self.left > 0
        {
            self.speed = jumps.speed;
            self.left -= 1;
        }
        if !self.stands {
            self.speed -= movement.gravity * GRAVITY * FRAME;
        }
    }
}

/// The body of a bot in its room.
#[derive(Debug)]
struct Body {
    /// Where it is.
    place: [f64; 2],
    /// Its speed.
    speed: [f64; 2],
    /// The direction away from the wall that it has just moved against, if any.
    touches: Option<[f64; 2]>,
    /// Shortest way that its surface can have to anything solid. It is never longer than what is known
    /// about what is near.
    free: f64,
}

impl Body {
    /// Changes its speed by its keys, which are parts of the directions ahead and to the right.
    fn drive(&mut self, walker: &Walker, [ahead, right]: [f64; 2], directions: [[f64; 2]; 2]) {
        let movement = &walker.movement;
        let speed = self.speed[0].hypot(self.speed[1]);
        let factors = movement.directions;
        let (part, most) = if ahead > 0.0 {
            (factors.ahead_part, 1.0)
        } else if ahead < 0.0 && right != 0.0 {
            (factors.back_part, factors.back_sideways)
        } else if ahead < 0.0 {
            (1.0, factors.back)
        } else {
            (1.0, factors.sideways)
        };
        let ahead = if right == 0.0 { ahead } else { ahead * part };
        let length = ahead.hypot(right);
        if length == 0.0 {
            let braking = movement.friction * movement.braking_friction * FRAME;
            let left = speed * (1.0 - braking) - movement.braking_deceleration * FRAME;
            let factor = if speed > 0.0 {
                left.max(0.0) / speed
            } else {
                0.0
            };
            self.speed = self.speed.map(|part| part * factor);
            return;
        }
        let turned = (movement.friction * FRAME).min(1.0);
        let gain = movement.acceleration * FRAME;
        for (axis, own) in self.speed.iter_mut().enumerate() {
            let way = (directions[0][axis] * ahead + directions[1][axis] * right) / length;
            *own += (way * speed - *own) * turned + way * gain;
        }
        let total = self.speed[0].hypot(self.speed[1]);
        let most = most * movement.speed;
        if total > most {
            self.speed = self.speed.map(|part| part * most / total);
        }
    }

    /// Moves it for a frame. What is solid stops the part of its speed that leads there.
    fn step(&mut self, near: &[&Outline], radius: f64, reach: f64) {
        let way = self.speed[0].hypot(self.speed[1]) * FRAME;
        self.place = moved(self.place, self.speed, FRAME);
        self.free -= way;
        self.touches = None;
        if self.free > reach {
            return;
        }
        self.free = STRIDE / 2.0;
        for outline in near.iter().chain(near) {
            let (far, normal) = distance(outline, self.place);
            self.free = self.free.min((far - radius).max(0.0));
            let into = dot(self.speed, normal);
            if far < radius {
                self.place = moved(self.place, normal, radius - far);
                if into < 0.0 {
                    self.speed = moved(self.speed, normal, -into);
                    self.touches = Some(normal);
                }
            }
        }
    }
}

/// Returns a point after a way in a direction.
fn moved(point: [f64; 2], direction: [f64; 2], way: f64) -> [f64; 2] {
    [0, 1].map(|axis| point[axis] + direction[axis] * way)
}

/// Returns how far a point is at least from an outline, and the side of it that says so. It is less
/// than 0 inside.
fn distance(outline: &Outline, point: [f64; 2]) -> (f64, [f64; 2]) {
    let sides = outline.iter();
    let far = sides.map(|(normal, distance)| (dot(point, *normal) - distance, *normal));
    let farthest = |one: (f64, _), other: (f64, _)| if other.0 > one.0 { other } else { one };
    far.fold((f64::NEG_INFINITY, [0.0; 2]), farthest)
}

/// Returns how far an outline is from a point in a direction. It is infinite if the way misses it.
fn way_to(outline: &Outline, from: [f64; 2], way: [f64; 2]) -> f64 {
    let (mut start, mut end) = (0.0_f64, f64::INFINITY);
    for (normal, distance) in outline {
        let left = distance - dot(from, *normal);
        let speed = dot(way, *normal);
        if speed == 0.0 {
            end = if left < 0.0 { f64::NEG_INFINITY } else { end };
        } else if speed < 0.0 {
            start = start.max(left / speed);
        } else {
            end = end.min(left / speed);
        }
    }
    if start <= end { start } else { f64::INFINITY }
}

/// What is written down of some runs.
#[derive(Debug, Default)]
pub struct Tape {
    /// The places of each run in the depth of the room and across it, seen from the player.
    places: [Vec<f32>; 2],
    /// How long the bot moved to the left and to the right each time.
    ways: [Vec<f64>; 2],
    /// How long each pause between them was.
    rests: Vec<f64>,
}

/// Where a bot last began to move to a side or to rest.
#[derive(Debug)]
struct Leg {
    /// Where it moves.
    way: f64,
    /// Since when.
    since: f64,
}

impl Tape {
    /// Writes down how long the last leg of a bot was when the next one begins. The first ones do not
    /// count.
    fn pass(&mut self, leg: &mut Leg, now: f64, way: f64) {
        if way == leg.way {
            return;
        }
        let time = now - leg.since;
        if leg.since >= START {
            match leg.way {
                0.0 => self.rests.push(time),
                way => self.ways[usize::from(way < 0.0)].push(time),
            }
            if leg.way * way != 0.0 {
                self.rests.push(0.0);
            }
        }
        *leg = Leg { way, since: now };
    }
}

/// The places of a bot in one direction, to which others are compared.
#[derive(Debug)]
struct Line {
    /// The place from which they are counted.
    offset: f32,
    /// The ends of the places.
    bounds: [f64; 2],
    /// The highest values that are told apart.
    scales: Scales,
    /// What they look like.
    goal: Look,
}

impl Line {
    /// Returns the line for some places, if the bot moves there.
    fn new(places: &[f32]) -> Option<Self> {
        let low = places.iter().copied().fold(f32::INFINITY, f32::min);
        let high = places.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let size = f64::from(high - low);
        if size < SMALLEST {
            return None;
        }
        let margin = MARGIN * size;
        let offset = low - margin as f32;
        let bounds = [margin, margin + size];
        let [speed, time] = FIRST_SCALES;
        let room = size + 2.0 * margin;
        let first = look(places, offset, bounds, &Scales { room, speed, time });
        let [speed, way, time] = first.means;
        let scales = Scales {
            room,
            speed: SCALES[0] * speed,
            time: SCALES[1] * time,
        };
        (speed > 0.0 && way > 0.0).then(|| Self {
            offset,
            bounds,
            goal: look(places, offset, bounds, &scales),
            scales,
        })
    }

    /// Returns how far some places are from the goal, as a share.
    fn gap(&self, places: &[f32]) -> f64 {
        let look = look(places, self.offset, self.bounds, &self.scales);
        look.gap(&self.goal, &self.scales) / PARTS
    }
}

/// Returns what some places look like that are counted from an offset.
fn look(places: &[f32], offset: f32, bounds: [f64; 2], scales: &Scales) -> Look {
    let places: Vec<_> = places.iter().map(|place| place - offset).collect();
    let mut counts = Counts::new();
    counts.add(&places, bounds, scales);
    counts.look()
}

/// Some runs of a bot, for which only its times to the sides and the rule differ between those that are
/// compared.
#[derive(Debug)]
pub struct Course<'a> {
    /// The bot.
    walker: &'a Walker,
    /// The numbers of the runs.
    runs: ops::Range<u64>,
    /// What they look like in the depth of the room and across it, where the bot moves.
    lines: [Option<Line>; 2],
    /// The times to the sides that the bot has in them.
    times: Swing,
}

impl<'a> Course<'a> {
    /// Plays some runs of a bot with its own rule. There is nothing to compare if it does not move.
    pub fn new(walker: &'a Walker, runs: ops::Range<u64>) -> Option<Self> {
        let tape = play(walker, &walker.sideways, runs.clone(), || {
            Turning::new(walker)
        });
        let lines = [0, 1].map(|axis| Line::new(&tape.places[axis]));
        let own = walker.sideways;
        let [there, back] = [(0, own.there), (1, own.back)].map(|(side, own)| {
            let ways = &tape.ways[side];
            if ways.len() < ENOUGH {
                own
            } else {
                spread(ways)
            }
        });
        let pause = if tape.rests.len() < ENOUGH {
            own.pause
        } else {
            spread(&tape.rests)
        };
        lines.iter().any(Option::is_some).then_some(Self {
            walker,
            runs,
            lines,
            times: Swing { there, back, pause },
        })
    }

    /// Returns the times to the sides that the bot really has, with every time that it turned around.
    pub fn times(&self) -> Swing {
        self.times
    }

    /// Returns how far the bot is from its own runs with other times and another rule, as a share.
    pub fn gap<R: Rule>(&self, sideways: &Swing, rule: impl Fn() -> R) -> f64 {
        let tape = play(self.walker, sideways, self.runs.clone(), rule);
        let lines = self.lines.iter().zip(&tape.places);
        let gaps = lines.filter_map(|(line, places)| Some(line.as_ref()?.gap(places)));
        let gaps: Vec<_> = gaps.collect();
        gaps.iter().sum::<f64>() / gaps.len() as f64
    }
}

/// Returns the range that has the same mean and spread as some times, as long as it has no times below 0.
fn spread(times: &[f64]) -> Range {
    let count = times.len() as f64;
    let mean = times.iter().sum::<f64>() / count;
    let squares = times.iter().map(|time| (time - mean).powi(2));
    let reach = (3.0 * squares.sum::<f64>() / count).sqrt().min(mean);
    Range::new(mean - reach, mean + reach)
}

/// Plays some runs of a bot, each with a new rule.
fn play<R: Rule>(
    walker: &Walker,
    sideways: &Swing,
    runs: ops::Range<u64>,
    rule: impl Fn() -> R,
) -> Tape {
    let mut tape = Tape::default();
    for run in runs {
        Run::new(walker, sideways, run, rule()).play(&mut tape);
    }
    tape
}

/// A run of a bot.
struct Run<'a, R> {
    /// The bot in its room.
    walker: &'a Walker,
    /// The rule by which it turns around besides its own times.
    rule: R,
    /// The chance for everything.
    dice: Dice,
    /// The directions ahead and to the right at its start.
    view: [[f64; 2]; 2],
    /// Its body.
    body: Body,
    /// Its own movement to the sides.
    sides: Own,
    /// Its own movement ahead and back.
    ahead: Own,
    /// Its movement up and down.
    climb: Climb,
    /// Where it last began to move to a side or to rest.
    leg: Leg,
    /// The outlines that are near.
    near: Vec<&'a Outline>,
    /// Where the bot was when they were collected.
    center: [f64; 2],
}

impl<'a, R: Rule> Run<'a, R> {
    /// Begins the run with a number.
    fn new(walker: &'a Walker, sideways: &Swing, run: u64, rule: R) -> Self {
        let mut dice = Dice(run.wrapping_mul(SPREAD));
        let place = walker.starts[dice.pick(walker.starts.len())];
        let sides = Own::new(Some(*sideways), &mut dice);
        let ahead = Own::new(walker.forward, &mut dice);
        let climb = Climb::new(walker, &mut dice);
        let leg = Leg {
            way: sides.way(0.0),
            since: 0.0,
        };
        Self {
            walker,
            rule,
            dice,
            view: directions(walker.player, place),
            body: Body {
                place,
                speed: [0.0; 2],
                touches: None,
                free: 0.0,
            },
            sides,
            ahead,
            climb,
            leg,
            near: Vec::new(),
            center: [f64::INFINITY; 2],
        }
    }

    /// Plays all of it.
    fn play(&mut self, tape: &mut Tape) {
        for frame in 0..FRAMES {
            let now = frame as f64 * FRAME;
            if frame.is_multiple_of(SAMPLE) {
                let seen = self.seen();
                for (places, way) in tape.places.iter_mut().zip(self.view) {
                    places.push(dot(seen, way) as f32);
                }
            }
            self.collect();
            self.pass(now);
            tape.pass(&mut self.leg, now, self.sides.way(now));
            self.step(now);
        }
    }

    /// Returns the way from the player to the bot.
    fn seen(&self) -> [f64; 2] {
        moved(self.body.place, self.walker.player, -1.0)
    }

    /// Returns the side to which the bot moves by its keys, or will after a pause.
    fn side(&self) -> Side {
        if self.sides.is_back {
            Side::Right
        } else {
            Side::Left
        }
    }

    /// Collects the outlines that are near, if the bot has moved far enough for that.
    fn collect(&mut self) {
        let [x, y] = moved(self.body.place, self.center, -1.0);
        if x.hypot(y) < STRIDE / 2.0 {
            return;
        }
        self.center = self.body.place;
        self.near.clear();
        let span = self.walker.radius + self.rule.reach() + STRIDE;
        let outlines = self.walker.room.iter();
        let near = outlines.filter(|outline| distance(outline, self.center).0 < span);
        self.near.extend(near);
    }

    /// Lets it decide about its keys.
    fn pass(&mut self, now: f64) {
        if now >= self.sides.until {
            let turns = self.rule.allows(self.side().opposite());
            let is_back = self.sides.is_back != turns;
            self.sides.go(now, is_back, turns, &mut self.dice);
            self.rule.turned(now);
        }
        self.ahead.pass(now, &mut self.dice);
        self.climb.step(self.walker, now, &mut self.dice);
        let [x, y] = self.body.speed;
        let front = directions(self.walker.player, self.body.place);
        let view = View {
            now,
            side: self.side(),
            speed: x.hypot(y).hypot(self.climb.speed),
            leads_away: self.leads_away(front),
            body: &self.body,
            right: front[1],
            radius: self.walker.radius,
            near: &self.near,
        };
        let turn = self.rule.turn(&view, &mut self.dice);
        if let Some(side) = turn.filter(|_| R::DURING_PAUSES || now >= self.sides.rests) {
            let is_back = side == Side::Right;
            let turns = is_back != self.sides.is_back;
            self.sides.go(now, is_back, turns, &mut self.dice);
        }
    }

    /// Returns how much its keys lead it away from the wall that it touches, if it does. Those for ahead
    /// and back only count if it moves there by itself.
    fn leads_away(&self, [front, right]: [[f64; 2]; 2]) -> Option<f64> {
        let normal = self.body.touches?;
        let ahead = match self.ahead.is_back {
            _ if self.ahead.swing.is_none() => 0.0,
            false => 1.0,
            true => -1.0,
        };
        Some(self.side().sign() * dot(right, normal) + ahead * dot(front, normal))
    }

    /// Moves it for a frame.
    fn step(&mut self, now: f64) {
        let [x, y] = self.seen();
        let far = x.hypot(y);
        let Range { min, max } = self.walker.distance;
        let ahead = if far > max {
            1.0
        } else if far < min {
            -1.0
        } else {
            self.ahead.way(now)
        };
        let keys = [ahead, -self.sides.way(now)];
        let front = directions(self.walker.player, self.body.place);
        self.body.drive(self.walker, keys, front);
        let reach = self.rule.reach();
        self.body.step(&self.near, self.walker.radius, reach);
    }
}

/// Returns how far a way leads in a direction of length 1.
fn dot(way: [f64; 2], direction: [f64; 2]) -> f64 {
    way[0] * direction[0] + way[1] * direction[1]
}

/// Returns where the player is, seen from a place, and where the right is then.
fn directions(player: [f64; 2], place: [f64; 2]) -> [[f64; 2]; 2] {
    let way = [player[0] - place[0], player[1] - place[1]];
    let length = way[0].hypot(way[1]).max(1.0);
    let [x, y] = way.map(|part| part / length);
    [[x, y], [-y, x]]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns a time that is always the same.
    fn always(time: f64) -> Range {
        Range::new(time, time)
    }

    /// Returns a bot in the middle between two walls on its sides that are 2000 cm apart. It moves for
    /// some time to each side.
    fn walker(time: f64, walls: WallTurn) -> Walker {
        Walker {
            movement: Movement {
                speed: 1000.0,
                acceleration: 100_000.0,
                friction: 8.0,
                gravity: 1.0,
                ..Movement::default()
            },
            radius: 50.0,
            sideways: Swing {
                there: always(time),
                back: always(time),
                pause: always(0.0),
            },
            forward: None,
            upward: None,
            jumps: None,
            distance: Range::new(0.0, f64::INFINITY),
            walls,
            room: vec![vec![([1.0, 0.0], -1000.0)], vec![([-1.0, 0.0], -1000.0)]],
            player: [0.0, -100_000.0],
            starts: vec![[0.0; 2]],
            heights: [0.0, 1000.0],
        }
    }

    /// Returns when a bot turns around that is slow or touches a wall.
    fn at(speed: Option<f64>) -> WallTurn {
        WallTurn {
            delay: always(0.1),
            speed,
            gap: 0.0,
            ahead: false,
        }
    }

    /// Returns how long a bot really moves to each side on average.
    fn real_time(walker: &Walker) -> f64 {
        let course = Course::new(walker, 0..4).expect("the bot moves");
        let times = course.times();
        times.there.mean().midpoint(times.back.mean())
    }

    /// Bots with long times cross the room, which takes 1.9 s, and turn around 0.1 s after the wall has
    /// stopped them. Before that, a slow one has to look.
    #[test]
    fn bots_turn_around_at_walls() {
        for speed in [None, Some(0.5)] {
            let time = real_time(&walker(50.0, at(speed)));
            assert!((1.98..2.06).contains(&time), "{speed:?}: {time}");
        }
    }

    /// A bot that counts as slow below its whole speed often turns around in the open.
    #[test]
    fn bots_at_their_whole_speed_turn_around() {
        let time = real_time(&walker(50.0, at(Some(1.0))));
        assert!((0.4..0.6).contains(&time), "{time}");
    }

    /// A bot that jumps is not slow while it moves up or down fast, so it stays longer at a wall.
    #[test]
    fn jumping_bots_stay_at_walls() {
        let mut bot = walker(50.0, at(Some(0.5)));
        let usual = real_time(&bot);
        bot.movement.jump_speed = 1200.0;
        bot.movement.keeps_jumping = true;
        bot.heights[1] = OPEN;
        bot.jumps = Some(Jumps {
            held: Held::ByChance(1.0),
            interval: always(1.0),
        });
        let time = real_time(&bot);
        assert!(time > usual + 0.2, "{time} instead of {usual}");
    }

    /// The same bot with the same rule has no gap, and one that does not care about walls has one.
    #[test]
    fn gaps_are_there_only_for_other_bots() {
        let bot = walker(50.0, at(None));
        let course = Course::new(&bot, 0..4).expect("the bot moves");
        assert_eq!(course.gap(bot.sideways(), || Turning::new(&bot)), 0.0);
        let other = walker(50.0, at(Some(0.0)));
        assert!(course.gap(bot.sideways(), || Turning::new(&other)) > 0.2);
    }

    /// Outlines are found in a direction and around a point.
    #[test]
    fn outlines_have_distances() {
        let square = vec![
            ([1.0, 0.0], 10.0),
            ([-1.0, 0.0], 10.0),
            ([0.0, 1.0], 10.0),
            ([0.0, -1.0], 10.0),
        ];
        assert_eq!(distance(&square, [30.0, 5.0]), (20.0, [1.0, 0.0]));
        assert_eq!(distance(&square, [0.0, -4.0]), (-6.0, [0.0, -1.0]));
        assert_eq!(way_to(&square, [30.0, 5.0], [-1.0, 0.0]), 20.0);
        assert_eq!(way_to(&square, [30.0, 5.0], [1.0, 0.0]), f64::INFINITY);
        assert_eq!(way_to(&square, [30.0, 15.0], [-1.0, 0.0]), f64::INFINITY);
    }
}
