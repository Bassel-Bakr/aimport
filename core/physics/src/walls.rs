//! How bots turn around in their room, and how to compare two of them.
//!
//! A bot may turn around at walls, or each time that it is slow, which also happens without a wall. Walls may
//! also throw it back while it is in the air, and other bots may push it away.
//! Runs are played frame by frame between the outlines of what is solid around the bot. Its places are
//! written down at fixed times and compared like heights. All chance comes from fixed seeds, so
//! everything here gives the same result each time and on each computer.

use std::f64::consts::{PI, TAU};
use std::ops;

use crate::distances::{FRAME, FRAMES, SAMPLE, SPREAD, draw};
use crate::heights::LENGTH;
use crate::heights::dice::Dice;
use crate::heights::look::{Counts, Look, Scales};
use crate::model::map::{GRAVITY, Map};
use crate::model::profiles::{Bot, Jumps, Movement, Pattern, Range, Start, Swing, WallTurn};
use crate::model::space::Point;
use crate::obstacles::{Obstacles, Outline};
use crate::pushing::Pushers;
use crate::walking::{
    Body, Climb, LEVEL, Own, STRIDE, Walls, directions, distance, dot, facing, moved, way_to,
};

/// Height of a room without a ceiling.
const OPEN: f64 = 100_000.0;

/// Smallest sizes of the places in one direction that is compared. The second one is for a bot that only
/// wobbles, which does not get as far as the first one in any direction.
const SMALLEST: [f64; 2] = [100.0, 1.0];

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

/// Seconds after which it does not matter any more in which direction a bot began.
const BEGIN: f64 = 2.0;

/// Number of runs that show on which side a bot begins.
const BEGINS: u64 = 16;

/// Number of ways to one side from which their usual time is known.
const ENOUGH: usize = 6;

/// How long a bot does not turn around because it is slow after it has turned around.
const GRACE: f64 = 0.35;

/// Shortest time until a bot turns around at a wall.
const SOONEST: f64 = 0.001;

/// How much a whole speed can be off by rounding, as a share.
const ROUNDING: f64 = 1e-7;

/// Smallest step in radians between two places that counts as a way to a side. It is half a degree per
/// second.
const TINY: f64 = 0.0087 * FRAME * SAMPLE as f64;

/// Weight of how often a bot turns around beside its places, speeds and ways, which all count 1 together.
const TURNS: f64 = 0.4;

/// Number of frames between two looks at how others push a bot.
const PUSH: usize = 3;

/// How often a bot at its whole speed counts as slower than that by rounding. It is between 0.1 and 0.8
/// for different speeds.
const ROUNDED: f64 = 0.45;

/// A side of the bot, or an end of its way ahead and back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Its left, or ahead.
    Left,
    /// Its right, or back.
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

    /// Returns the side to which a bot moves by its keys, or will after a pause.
    pub fn of(own: &Own) -> Self {
        if own.is_back { Self::Right } else { Self::Left }
    }

    /// Returns how far a way to this side leads to the right, or back.
    fn sign(self) -> f64 {
        match self {
            Self::Left => -1.0,
            Self::Right => 1.0,
        }
    }
}

/// What is solid around a bot at some heights.
#[derive(Debug, Clone, PartialEq)]
struct Layer {
    /// How high above its start they end.
    top: f64,
    /// The outlines of what is there.
    outlines: Vec<Outline>,
}

/// A room with bots.
#[derive(Debug)]
pub struct Room<'a> {
    /// The map.
    pub map: &'a Map,
    /// What stops bots in it.
    pub obstacles: &'a Obstacles,
    /// The bots that push the one that this is about.
    pub pushers: Pushers,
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
    /// The first direction of that, if it is always the same.
    first_forward: Option<Start>,
    /// Its own movement up and down.
    upward: Option<Swing>,
    /// Its jumps.
    jumps: Option<Jumps>,
    /// The distance from the player that it keeps.
    distance: Range,
    /// When it turns around, if it does.
    walls: Option<WallTurn>,
    /// What is solid at the heights that it reaches, from the lowest one on.
    room: Vec<Layer>,
    /// Where the player is.
    player: [f64; 2],
    /// Its directions ahead and to the right, if they do not follow the player.
    view: Option<[[f64; 2]; 2]>,
    /// Where it can start.
    starts: Vec<[f64; 2]>,
    /// How high it starts.
    height: f64,
    /// How far it can move down and up from there.
    heights: [f64; 2],
    /// The bots that push it.
    pushers: Pushers,
}

impl Walker {
    /// Returns the bot for one of its patterns, if it moves to the sides and walls or other bots do
    /// something with it.
    pub fn new(name: &str, bot: &Bot, pattern: &Pattern, room: &Room) -> Option<Self> {
        let Room {
            map,
            obstacles,
            pushers,
        } = room;
        let areas = map.areas(name);
        let place = areas.first()?.position;
        let player = map.player_spawns.first()?.position;
        let movement = &bot.character.movement;
        let half = bot.character.hitbox.height / 2.0;
        let free = |up: f64| obstacles.way(place, Point::new(0.0, 0.0, up));
        let below = free(-1.0).unwrap_or(half);
        let above = free(1.0).unwrap_or(OPEN);
        let sideways = pattern.sideways?;
        let walls = pattern.walls;
        let moves = movement.speed > 0.0 && sideways.there.max + sideways.back.max > 0.0;
        let rise = if movement.floats() {
            0.0
        } else {
            (half - below).max(0.0)
        };
        let heights = [(half - below).min(0.0), (above - half).max(0.0)];
        let step = movement.step_height.clamp(1.0, half.max(1.0));
        let ends = match pattern.slope {
            Some(_) => [0.0; 2],
            None => reached(movement, pattern.jumps, !pushers.is_empty(), heights),
        };
        let at = |height: f64| {
            let middle = place.z + rise + height;
            obstacles.outlines([middle - half + step, middle + half - 1.0], middle)
        };
        let is_changed = walls.is_some() || movement.bounces || pushers.push_aside();
        (moves && is_changed).then(|| Self {
            movement: movement.clone(),
            radius: bot.character.hitbox.radius,
            sideways,
            forward: pattern.forward,
            first_forward: pattern.first.forward,
            upward: pattern.upward,
            jumps: pattern.jumps,
            distance: pattern.distance.unwrap_or(Range::new(0.0, f64::INFINITY)),
            walls,
            room: layers(ends, at),
            player: [player.x, player.y],
            view: bot.keeps_view.then(|| facing(areas[0].rotation)),
            starts: areas
                .iter()
                .map(|it| [it.position.x, it.position.y])
                .collect(),
            height: place.z,
            heights,
            pushers: pushers.clone(),
        })
    }

    /// Returns its own movement to the sides.
    pub fn sideways(&self) -> &Swing {
        &self.sideways
    }

    /// Tells whether a bot that begins in some direction to the sides is soon on the other side, because it
    /// turns around while it is slow (docs/porting-followup.md, C-079).
    pub fn begins_opposite(&self, start: Start) -> bool {
        let with = self.begin(start, || Turning::both(self));
        let without = self.begin(start, || Turning::pair(None, self.movement.speed));
        let products = with.iter().zip(&without).map(|(one, other)| one * other);
        products.sum::<f64>() < 0.0
    }

    /// Returns how far to its right it is on average at each frame of its start.
    fn begin<R: Rule>(&self, start: Start, rules: impl Fn() -> [R; 2]) -> Vec<f64> {
        let mut all = vec![0.0; (BEGIN / FRAME) as usize];
        for run in 0..BEGINS {
            let run = Run::new(self, &self.movement, &self.sideways, run, rules());
            for (all, way) in all.iter_mut().zip(run.begin(start)) {
                *all += way / BEGINS as f64;
            }
        }
        all
    }

    /// Returns the number of the layer at a height above its start.
    fn layer(&self, height: f64) -> usize {
        let below = self.room.partition_point(|layer| layer.top < height);
        below.min(self.room.len().saturating_sub(1))
    }

    /// Returns its directions ahead and to the right at a place.
    fn front(&self, place: [f64; 2]) -> [[f64; 2]; 2] {
        self.view.unwrap_or_else(|| directions(self.player, place))
    }
}

/// Returns how low and how high a bot gets between the floor and the ceiling. One that others push can get
/// everywhere.
fn reached(
    movement: &Movement,
    jumps: Option<Jumps>,
    is_pushed: bool,
    [low, high]: [f64; 2],
) -> [f64; 2] {
    let is_free = is_pushed || movement.flight.is_some() || movement.jetpack.is_some();
    if is_free {
        return [low, high];
    }
    if movement.gravity <= 0.0 {
        return [0.0; 2];
    }
    let rise = |speed: f64| speed.powi(2) / (2.0 * GRAVITY * movement.gravity);
    let in_air = movement
        .air_jumps
        .map_or(0.0, |jumps| f64::from(jumps.count) * rise(jumps.speed));
    let jump = jumps.map_or(0.0, |_| rise(movement.jump_speed) + in_air);
    [low, (low + jump).clamp(0.0, high)]
}

/// Returns the layers between two heights from the outlines at each height. The last one has no end.
fn layers([low, high]: [f64; 2], at: impl Fn(f64) -> Vec<Outline>) -> Vec<Layer> {
    let count = ((high - low) / LEVEL).ceil().max(1.0) as usize;
    let mut layers: Vec<Layer> = Vec::new();
    for index in 0..count {
        let bottom = low + index as f64 * LEVEL;
        let top = bottom + LEVEL;
        let outlines = at(if index == 0 {
            low
        } else {
            bottom.midpoint(top.min(high))
        });
        match layers.last_mut() {
            Some(last) if last.outlines == outlines => last.top = top,
            _ => layers.push(Layer { top, outlines }),
        }
    }
    layers
}

/// What a bot is about to do in a frame.
#[derive(Debug)]
pub struct View<'a> {
    /// The time.
    pub now: f64,
    /// Where it moves by its keys, or will after a pause.
    pub side: Side,
    /// Its whole speed, with that up or down.
    pub speed: f64,
    /// How much its keys lead it away from the wall that it touches, if it does.
    pub leads_away: Option<f64>,
    /// Its body.
    pub body: &'a Body,
    /// Where its right is, or its back.
    pub right: [f64; 2],
    /// Its radius.
    pub radius: f64,
    /// What is near.
    pub near: &'a [&'a Outline],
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

/// Decides when a bot turns around between left and right besides its own times, or between ahead and back.
pub trait Rule {
    /// Whether other bots push it to the side. They push it up and down with every rule.
    const IS_PUSHED: bool;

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
pub struct Turning {
    /// When it does that, if it does.
    walls: Option<WallTurn>,
    /// Its highest speed.
    speed: f64,
    /// Until when it does not care about being slow.
    grace: f64,
    /// When it turns around, if it is about to do that.
    pending: f64,
}

impl Turning {
    /// Returns the rules of a bot.
    fn both(walker: &Walker) -> [Self; 2] {
        Self::pair(walker.walls, walker.movement.speed)
    }

    /// Returns the rules of a bot with a highest speed. It only turns around by its own times ahead and
    /// back.
    pub fn pair(walls: Option<WallTurn>, speed: f64) -> [Self; 2] {
        [walls, None].map(|walls| Self {
            walls,
            speed,
            grace: 0.0,
            pending: f64::INFINITY,
        })
    }

    /// Tells whether something makes the bot turn around.
    fn is_stopped(&self, view: &View, dice: &mut Dice) -> bool {
        let Some(walls) = self.walls else {
            return false;
        };
        let Some(share) = walls.speed else {
            return view.leads_away.is_some_and(|away| away < 0.0);
        };
        let limit = share * self.speed;
        let is_whole = share >= 1.0 && view.speed <= limit * (1.0 + ROUNDING);
        view.now >= self.grace
            && (view.speed < limit * (1.0 - ROUNDING) || (is_whole && dice.roll() < ROUNDED))
    }
}

impl Rule for Turning {
    const IS_PUSHED: bool = true;

    const DURING_PAUSES: bool = true;

    fn reach(&self) -> f64 {
        0.0
    }

    fn turned(&mut self, now: f64) {
        self.grace = now + GRACE;
        if self.walls.is_some_and(|walls| walls.speed.is_some()) {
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
            let delay = self.walls.map_or(Range::default(), |walls| walls.delay);
            self.pending = view.now + draw(delay, dice).max(SOONEST);
        }
        None
    }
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

    /// Returns how often the player sees the bot turn around between left and right in all runs.
    fn turns(&self) -> f64 {
        let [depths, sides] = &self.places;
        let runs = depths.chunks(LENGTH).zip(sides.chunks(LENGTH));
        let turns = runs.map(|(depths, sides)| {
            let places = depths.iter().zip(sides);
            let angles = places.map(|(depth, side)| f64::from(*side).atan2(f64::from(*depth)));
            turns_of(&angles.collect::<Vec<_>>())
        });
        turns.sum::<usize>() as f64
    }
}

/// Returns how often a direction that is written down at fixed times turns around. Tiny steps do not count.
fn turns_of(angles: &[f64]) -> usize {
    let steps = angles
        .windows(2)
        .map(|pair| (pair[1] - pair[0] + PI).rem_euclid(TAU) - PI);
    let moves = steps.filter(|step| step.abs() > TINY);
    let signs: Vec<_> = moves.map(f64::is_sign_positive).collect();
    signs.windows(2).filter(|pair| pair[0] != pair[1]).count()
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
    /// Returns the line for some places, if they have some size.
    fn new(places: &[f32], smallest: f64) -> Option<Self> {
        let low = places.iter().copied().fold(f32::INFINITY, f32::min);
        let high = places.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let size = f64::from(high - low);
        if size < smallest {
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
    /// How often the player sees the bot turn around in them.
    turns: f64,
}

impl<'a> Course<'a> {
    /// Plays some runs of a bot with its own rule. There is nothing to compare if it does not move.
    pub fn new(walker: &'a Walker, runs: ops::Range<u64>) -> Option<Self> {
        let rule = || Turning::both(walker);
        let tape = play(
            walker,
            &walker.movement,
            &walker.sideways,
            runs.clone(),
            rule,
        );
        let lines = |smallest| [0, 1].map(|axis| Line::new(&tape.places[axis], smallest));
        let mut lines = SMALLEST.into_iter().map(lines);
        let lines = lines.find(|lines| lines.iter().any(Option::is_some))?;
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
        Some(Self {
            walker,
            runs,
            lines,
            times: Swing { there, back, pause },
            turns: tape.turns(),
        })
    }

    /// Returns the times to the sides that the bot really has, with every time that it turned around.
    pub fn times(&self) -> Swing {
        self.times
    }

    /// Returns how far the bot is from its own runs if it moves in another way, with other times and
    /// other rules, as a share.
    pub fn gap<R: Rule>(
        &self,
        movement: &Movement,
        sideways: &Swing,
        rules: impl Fn() -> [R; 2],
    ) -> f64 {
        let tape = play(self.walker, movement, sideways, self.runs.clone(), rules);
        let lines = self.lines.iter().zip(&tape.places);
        let gaps = lines.filter_map(|(line, places)| Some(line.as_ref()?.gap(places)));
        let gaps: Vec<_> = gaps.collect();
        gaps.iter().sum::<f64>() / gaps.len() as f64 + self.missed_turns(&tape)
    }

    /// Returns how much the turns in other runs differ from the own ones, as a share with its weight. The
    /// pushes of others matter more than the own turns, so those of a bot that is pushed do not count.
    fn missed_turns(&self, tape: &Tape) -> f64 {
        if self.walker.pushers.push_aside() {
            return 0.0;
        }
        let turns = tape.turns();
        TURNS * (turns - self.turns).abs() / turns.max(self.turns).max(1.0)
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

/// Plays some runs of a bot, each with new rules.
fn play<R: Rule>(
    walker: &Walker,
    movement: &Movement,
    sideways: &Swing,
    runs: ops::Range<u64>,
    rules: impl Fn() -> [R; 2],
) -> Tape {
    let mut tape = Tape::default();
    for run in runs {
        Run::new(walker, movement, sideways, run, rules()).play(&mut tape);
    }
    tape
}

/// A run of a bot.
struct Run<'a, R> {
    /// The bot in its room.
    walker: &'a Walker,
    /// How it moves in this run.
    movement: &'a Movement,
    /// The rules by which it turns around besides its own times: between left and right, and between ahead
    /// and back.
    rules: [R; 2],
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
    /// The number of the layer from which they are.
    layer: usize,
    /// The mean acceleration by the pushes of other bots.
    push: Point,
}

impl<'a, R: Rule> Run<'a, R> {
    /// Begins the run with a number.
    fn new(
        walker: &'a Walker,
        movement: &'a Movement,
        sideways: &Swing,
        run: u64,
        rules: [R; 2],
    ) -> Self {
        let mut dice = Dice(run.wrapping_mul(SPREAD));
        let place = walker.starts[dice.pick(walker.starts.len())];
        let sides = Own::new(Some(*sideways), None, &mut dice);
        let ahead = Own::new(walker.forward, walker.first_forward, &mut dice);
        let climb = Climb::new(walker.upward, &mut dice);
        let leg = Leg {
            way: sides.way(0.0),
            since: 0.0,
        };
        Self {
            walker,
            movement,
            rules,
            dice,
            view: walker.front(place),
            body: Body::new(place),
            sides,
            ahead,
            climb,
            leg,
            near: Vec::new(),
            center: [f64::INFINITY; 2],
            layer: 0,
            push: Point::default(),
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
            self.advance(frame);
            tape.pass(&mut self.leg, now, self.sides.way(now));
        }
    }

    /// Plays its start with a first direction to the sides. Returns how far to its right it is after each
    /// frame, without an end.
    fn begin(mut self, start: Start) -> impl Iterator<Item = f64> {
        self.sides = Own::new(self.sides.swing, Some(start), &mut self.dice);
        let from = self.body.place;
        (0..).map(move |frame| {
            self.advance(frame);
            dot(moved(self.body.place, from, -1.0), self.view[1])
        })
    }

    /// Plays the frame with a number.
    fn advance(&mut self, frame: usize) {
        let now = frame as f64 * FRAME;
        self.collect();
        if frame.is_multiple_of(PUSH) && !self.walker.pushers.is_empty() {
            self.push = self.pushes();
        }
        self.pass(now);
        self.step(now);
    }

    /// Returns the way from the player to the bot.
    fn seen(&self) -> [f64; 2] {
        moved(self.body.place, self.walker.player, -1.0)
    }

    /// Returns the mean acceleration by the pushes of other bots where it is.
    fn pushes(&self) -> Point {
        let [x, y] = self.body.place;
        let place = Point::new(x, y, self.walker.height + self.climb.height);
        let Walker {
            pushers, radius, ..
        } = self.walker;
        pushers.push(place, *radius, R::IS_PUSHED)
    }

    /// Collects the outlines that are near, if the bot has moved far enough for that.
    fn collect(&mut self) {
        let [x, y] = moved(self.body.place, self.center, -1.0);
        let layer = self.walker.layer(self.climb.height);
        if x.hypot(y) < STRIDE / 2.0 && layer == self.layer {
            return;
        }
        self.center = self.body.place;
        self.layer = layer;
        self.body.free = 0.0;
        self.near.clear();
        let span = self.walker.radius + self.reach() + STRIDE;
        let room = &self.walker.room;
        let outlines = room.get(layer).into_iter().flat_map(|it| &it.outlines);
        let near = outlines.filter(|outline| distance(outline, self.center).0 < span);
        self.near.extend(near);
    }

    /// Returns how far from its surface it looks for walls.
    fn reach(&self) -> f64 {
        self.rules.iter().map(Rule::reach).fold(0.0, f64::max)
    }

    /// Lets it decide about its keys.
    fn pass(&mut self, now: f64) {
        let [at_sides, at_ends] = &mut self.rules;
        end_time(&mut self.sides, at_sides, now, &mut self.dice);
        end_time(&mut self.ahead, at_ends, now, &mut self.dice);
        let Walker { jumps, heights, .. } = self.walker;
        let lift = (!self.walker.pushers.is_empty()).then_some(self.push.z);
        let rise = self.climb.speed;
        self.climb
            .step(self.movement, *jumps, lift, *heights, now, &mut self.dice);
        let [x, y] = self.body.speed;
        let front = self.walker.front(self.body.place);
        let leads_away = self.leads_away(front);
        let view = |own: &Own, right, leads_away| View {
            now,
            side: Side::of(own),
            speed: x.hypot(y).hypot(rise),
            leads_away,
            body: &self.body,
            right,
            radius: self.walker.radius,
            near: &self.near,
        };
        let [at_sides, at_ends] = &mut self.rules;
        let seen = view(&self.sides, front[1], leads_away);
        obey(&mut self.sides, at_sides, &seen, &mut self.dice);
        if self.ahead.swing.is_some() {
            let seen = view(&self.ahead, front[0].map(|part| -part), None);
            obey(&mut self.ahead, at_ends, &seen, &mut self.dice);
        }
    }

    /// Returns how much its keys lead it away from the wall that it touches, if it does. Those for ahead
    /// and back only count if it moves there by itself.
    fn leads_away(&self, front: [[f64; 2]; 2]) -> Option<f64> {
        leads_away(&self.body, [&self.sides, &self.ahead], front)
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
        let front = self.walker.front(self.body.place);
        let walls = Walls {
            near: &self.near,
            radius: self.walker.radius,
            reach: self.reach(),
        };
        if R::IS_PUSHED {
            self.body.push([self.push.x, self.push.y]);
        }
        self.body
            .go(self.movement, keys, front, self.climb.stands, walls);
    }
}

/// Returns how much the keys of a body for the sides and for ahead and back lead it away from the wall that
/// it touches, if it does.
pub fn leads_away(
    body: &Body,
    [sides, ends]: [&Own; 2],
    [front, right]: [[f64; 2]; 2],
) -> Option<f64> {
    let normal = body.touches?;
    let ahead = match ends.is_back {
        _ if ends.swing.is_none() => 0.0,
        false => 1.0,
        true => -1.0,
    };
    Some(Side::of(sides).sign() * dot(right, normal) + ahead * dot(front, normal))
}

/// Turns a bot around if its own time is over, as far as its rule allows that.
pub fn end_time<R: Rule>(own: &mut Own, rule: &mut R, now: f64, dice: &mut Dice) {
    if now < own.until {
        return;
    }
    let turns = rule.allows(Side::of(own).opposite());
    own.go(now, own.is_back != turns, turns, dice);
    rule.turned(now);
}

/// Turns a bot around if its rule wants that for what it sees.
pub fn obey<R: Rule>(own: &mut Own, rule: &mut R, view: &View, dice: &mut Dice) {
    let turn = rule.turn(view, dice);
    if let Some(side) = turn.filter(|_| R::DURING_PAUSES || view.now >= own.rests) {
        let is_back = side == Side::Right;
        own.go(view.now, is_back, is_back != own.is_back, dice);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::profiles::{Half, Held};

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
            first_forward: None,
            upward: None,
            jumps: None,
            distance: Range::new(0.0, f64::INFINITY),
            walls: Some(walls),
            room: vec![Layer {
                top: OPEN,
                outlines: vec![vec![([1.0, 0.0], -1000.0)], vec![([-1.0, 0.0], -1000.0)]],
            }],
            player: [0.0, -100_000.0],
            view: None,
            starts: vec![[0.0; 2]],
            height: 0.0,
            heights: [0.0, 1000.0],
            pushers: Pushers::default(),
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

    /// A bot that is slow for long at its start turns around there. It is on the other side then, unless its
    /// own time brings it back at once.
    #[test]
    fn slow_bots_begin_on_the_other_side() {
        for (acceleration, back, is_opposite) in [
            (4000.0, 50.0, true),
            (4000.0, 0.01, false),
            (100_000.0, 50.0, true),
        ] {
            for half in [Half::There, Half::Back] {
                let start = Start {
                    half,
                    returns: true,
                };
                let mut bot = walker(50.0, at(Some(0.5)));
                bot.movement.acceleration = acceleration;
                match half {
                    Half::There => bot.sideways.back = always(back),
                    Half::Back => bot.sideways.there = always(back),
                }
                assert_eq!(
                    bot.begins_opposite(start),
                    is_opposite,
                    "{acceleration} {back}"
                );
                bot.walls = Some(at(None));
                assert!(!bot.begins_opposite(start));
            }
        }
    }

    /// A falling bot is slow at its start too, although it falls fast soon.
    #[test]
    fn falling_bots_are_slow_at_their_start() {
        let mut bot = walker(50.0, at(Some(0.01)));
        bot.height = 5000.0;
        bot.heights[0] = -5000.0;
        bot.movement.gravity = 3.0;
        bot.movement.air_control = 1.0;
        bot.movement.acceleration = 6000.0;
        let start = Start {
            half: Half::Back,
            returns: true,
        };
        assert!(bot.begins_opposite(start));
    }

    /// A bot that always begins ahead does that in each run, and one without such a rule only in some.
    #[test]
    fn bots_begin_ahead() {
        let mut bot = walker(50.0, at(None));
        bot.forward = Some(bot.sideways);
        let begin_ahead = |bot: &Walker| {
            let rules = || Turning::both(bot);
            let runs = (0..8).map(|run| Run::new(bot, &bot.movement, &bot.sideways, run, rules()));
            runs.filter(|run| !run.ahead.is_back).count()
        };
        assert!((1..8).contains(&begin_ahead(&bot)));
        bot.first_forward = Some(Start {
            half: Half::There,
            returns: true,
        });
        assert_eq!(begin_ahead(&bot), 8);
    }

    /// A bot that counts as slow below its whole speed often turns around in the open.
    #[test]
    fn bots_at_their_whole_speed_turn_around() {
        let time = real_time(&walker(50.0, at(Some(1.0))));
        assert!((0.4..0.6).contains(&time), "{time}");
    }

    /// A bot that falls into a niche has the walls of the niche only at the end.
    #[test]
    fn falling_bots_meet_the_walls_at_their_height() {
        let mut bot = walker(50.0, at(None));
        let wide = bot.room[0].outlines.clone();
        let side = |x: f64| vec![([x, 0.0], -100.0)];
        let niche = [wide.clone(), vec![side(1.0), side(-1.0)]].concat();
        bot.room = layers([-5000.0, 0.0], |height| {
            if height < -4000.0 {
                niche.clone()
            } else {
                wide.clone()
            }
        });
        assert_eq!(bot.room.len(), 2);
        assert_eq!(
            [-5000.0, -4001.0, -3999.0, 0.0, 9.0].map(|height| bot.layer(height)),
            [0, 0, 1, 1, 1]
        );
        bot.heights = [-5000.0, 0.0];
        bot.movement.air_control = 1.0;
        let falls_into_niche = real_time(&bot);
        bot.movement.gravity = 0.0;
        assert!(falls_into_niche < 1.0);
        assert!(real_time(&bot) > 1.9);
    }

    /// Bots only reach what is above them if they jump or fly, or if others push them.
    #[test]
    fn bots_reach_some_heights() {
        let mut movement = Movement {
            gravity: 1.0,
            jump_speed: 980.0,
            ..Movement::default()
        };
        let jumps = Some(Jumps {
            held: Held::ByChance(1.0),
            interval: always(1.0),
        });
        let ends = [-100.0, 1000.0];
        assert_eq!(reached(&movement, None, false, ends), [-100.0, 0.0]);
        assert_eq!(reached(&movement, jumps, false, ends), [-100.0, 390.0]);
        assert_eq!(reached(&movement, None, true, ends), ends);
        movement.gravity = 0.0;
        assert_eq!(reached(&movement, None, false, ends), [0.0; 2]);
    }

    /// A bot that jumps is not slow while it moves up or down fast, so it stays longer at a wall.
    #[test]
    fn jumping_bots_stay_at_walls() {
        let mut bot = walker(50.0, at(Some(0.5)));
        let usual = real_time(&bot);
        bot.movement.jump_speed = 1200.0;
        bot.movement.air_control = 1.0;
        bot.movement.keeps_jumping = true;
        bot.heights[1] = OPEN;
        bot.jumps = Some(Jumps {
            held: Held::ByChance(1.0),
            interval: always(1.0),
        });
        let time = real_time(&bot);
        assert!(time > usual + 0.2, "{time} instead of {usual}");
    }

    /// A direction turns around where it changes its sign, also behind the player. Tiny steps do not count.
    #[test]
    fn turns_are_seen() {
        assert_eq!(turns_of(&[0.0, 0.1, 0.2, 0.1, 0.0, 0.1]), 2);
        assert_eq!(turns_of(&[3.0, 3.1, -3.1, -3.0]), 0);
        assert_eq!(turns_of(&[0.0, 0.1, 0.1 - TINY / 2.0, 0.2]), 0);
    }

    /// A bot that turns around in the open again and again is not like one that only turns around by its own
    /// long times.
    #[test]
    fn turns_count_for_the_gap() {
        let bot = walker(5.0, at(Some(1.0)));
        let course = Course::new(&bot, 0..4).expect("the bot moves");
        let gap = |sideways| course.gap(&bot.movement, sideways, || Turning::pair(None, 1000.0));
        let [real, own] = [gap(&course.times()), gap(bot.sideways())];
        assert!(real < TURNS / 2.0, "{real}");
        assert!(own > TURNS / 2.0, "{own}");
    }

    /// The same bot with the same rule has no gap, and one that does not care about walls has one.
    #[test]
    fn gaps_are_there_only_for_other_bots() {
        let bot = walker(50.0, at(None));
        let course = Course::new(&bot, 0..4).expect("the bot moves");
        assert_eq!(
            course.gap(&bot.movement, bot.sideways(), || Turning::both(&bot)),
            0.0
        );
        let other = walker(50.0, at(Some(0.0)));
        assert!(course.gap(&bot.movement, bot.sideways(), || Turning::both(&other)) > 0.2);
    }

    /// A bot that has little control in the air and turns around again and again only wobbles. It is
    /// compared as well, with the times that it really has.
    #[test]
    fn wobbling_bots_are_compared() {
        let mut bot = walker(50.0, at(Some(1.0)));
        bot.movement.gravity = 0.0;
        bot.movement.air_control = 0.02;
        let time = real_time(&bot);
        assert!((0.3..0.8).contains(&time), "{time}");
    }

    /// A wall throws back a bot in the air that bounces. So it leaves the wall at once, and is farther away
    /// soon afterwards than one that has to gain its speed again.
    #[test]
    fn bouncing_bots_leave_walls_at_once() {
        let mut bot = walker(50.0, at(None));
        bot.movement.gravity = 0.0;
        bot.movement.air_control = 0.01;
        bot.movement.bounces = true;
        let course = Course::new(&bot, 0..4).expect("the bot moves");
        let plain = Movement {
            bounces: false,
            ..bot.movement.clone()
        };
        let gap = |movement| course.gap(movement, bot.sideways(), || Turning::both(&bot));
        assert_eq!(gap(&bot.movement), 0.0);
        assert!(gap(&plain) > 0.05, "{}", gap(&plain));
    }

    /// A bot that does nothing at walls is also played if they throw it back.
    #[test]
    fn bots_without_turns_bounce() {
        let mut bot = walker(5.0, at(None));
        bot.walls = None;
        bot.movement.gravity = 0.0;
        bot.movement.air_control = 1.0;
        let course = Course::new(&bot, 0..4).expect("the bot moves");
        let thrown = Movement {
            bounces: true,
            ..bot.movement.clone()
        };
        let gap = course.gap(&thrown, bot.sideways(), || Turning::both(&bot));
        assert!(gap > 0.0, "{gap}");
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
