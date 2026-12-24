//! What the zones of a map do to characters that move by themselves.
//!
//! Some games have zones that hurt, throw or move whoever gets into them, and others can only do a part
//! of that. So each character is played frame by frame in its room until a zone kills it. That tells when
//! it dies, and how fast it is when a zone has thrown it. All chance comes from fixed seeds, so everything
//! here gives the same result each time and on each computer.

pub mod actor;
pub mod crowd;
pub mod growth;
#[cfg(any(test, feature = "samples"))]
pub mod habits;
pub mod hero;
mod tape;

use std::collections::BTreeMap;

use tape::Tape;

use contracts::scenario::Sourced;
use contracts::scenario::map::{Area, Effect, Harm, Map, Passage, Spawn};
use contracts::scenario::profiles::{Bot, Character, Pattern, Range};
use geometry::space::{Point, bounds};
use physics::distances::{FRAME, SPREAD, draw};
use physics::heights::dice::Dice;
use physics::obstacles::{Capsule, Obstacles, Outline, Walkable};
use physics::walking::{
    Body, Climb, LEVEL, Own, STRIDE, Walls, directions, distance, dot, facing, moved,
};

/// Number of runs that are played.
const RUNS: u64 = 16;

/// Longest time in seconds that a run lasts.
pub const LONGEST: f64 = 60.0;

/// Way in centimetres after which a character looks for the floor and the ceiling again.
const PACE: f64 = 10.0;

/// Way down or up to nothing.
const ENDLESS: f64 = 1e6;

/// Number that only differs from 0 because numbers are rounded.
const ROUNDING: f64 = 1e-6;

/// Share of its mean by which a life may differ from others of the same character and still counts as
/// the same.
const SAME: f64 = 0.1;

/// What happens to a character.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fate {
    /// Seconds after which it died in each run, if it did.
    deaths: Vec<Option<f64>>,
    /// Each time that a zone threw it.
    pub throws: Vec<Thrown>,
    /// The numbers of the zones that it got into, with the direction in which it first did.
    pub touched: BTreeMap<usize, Point>,
    /// Whether a zone took away health.
    pub is_hurt: bool,
    /// How far it got below where it started.
    pub drop: f64,
    /// The lowest and the highest corner of the box around all places where the middle of its body was.
    pub way: Option<[Point; 2]>,
}

/// What a zone does to a character that it throws.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thrown {
    /// Number of the zone.
    pub zone: usize,
    /// Where the middle of the body is.
    pub place: Point,
    /// The speed that it gets.
    pub speed: Point,
}

/// For how long a character lives that zones kill.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Life {
    /// The mean time in seconds.
    pub time: f64,
    /// Whether each life takes about as long.
    pub is_fixed: bool,
}

impl Fate {
    /// Plays the runs of a bot, if there are zones and places for it.
    pub fn of_bot(name: &str, bot: &Bot, map: &Map, obstacles: &Obstacles) -> Option<Self> {
        let player = map.player_spawns.first()?.position;
        let traveler = Traveler {
            character: &bot.character,
            patterns: if bot.waits { &[] } else { &bot.patterns },
            pattern_time: bot.pattern_time,
            starts: map.areas(name).to_vec(),
            player: [player.x, player.y],
            is_player: false,
            keeps_view: bot.keeps_view,
            map,
            obstacles,
        };
        traveler.play()
    }

    /// Plays the runs of a player who appears at a point and touches no key, if there are zones.
    pub fn of_player(
        character: &Character,
        spawn: &Spawn,
        map: &Map,
        obstacles: &Obstacles,
    ) -> Option<Self> {
        Traveler::of_player(character, spawn, map, obstacles).play()
    }

    /// Counts a place where the middle of its body is.
    fn visit(&mut self, place: Point) {
        let [low, high] = self.way.unwrap_or([place; 2]);
        self.way = Some(bounds(&[low, high, place]).into());
    }

    /// Returns for how long it lives if zones kill it in at least half of the runs. A run in which it
    /// stays alive counts as a part of a longer life.
    pub fn life(&self) -> Option<Life> {
        let deaths: Vec<_> = self.deaths.iter().flatten().copied().collect();
        if !self.is_hurt || 2 * deaths.len() < self.deaths.len() {
            return None;
        }
        let survived = (self.deaths.len() - deaths.len()) as f64 * LONGEST;
        let time = (deaths.iter().sum::<f64>() + survived) / deaths.len() as f64;
        let is_near = |death: &f64| (death - time).abs() <= SAME * time;
        Some(Life {
            time,
            is_fixed: survived == 0.0 && deaths.iter().all(is_near),
        })
    }
}

/// A character in its room.
struct Traveler<'a> {
    /// The character.
    character: &'a Character,
    /// How it moves.
    patterns: &'a [Sourced<Pattern>],
    /// Time until it takes another pattern, unless the pattern has its own time.
    pattern_time: Range,
    /// Where it can start.
    starts: Vec<Area>,
    /// Where it looks.
    player: [f64; 2],
    /// Whether it is the player.
    is_player: bool,
    /// Whether it always looks the way of the place where it starts.
    keeps_view: bool,
    /// The map with the zones.
    map: &'a Map,
    /// What is solid in it.
    obstacles: &'a Obstacles,
}

impl<'a> Traveler<'a> {
    /// Returns a player who appears at a point and looks ahead.
    fn of_player(
        character: &'a Character,
        spawn: &Spawn,
        map: &'a Map,
        obstacles: &'a Obstacles,
    ) -> Self {
        let ahead = spawn.position + spawn.rotation.apply(Point::new(STRIDE, 0.0, 0.0));
        Self {
            character,
            patterns: &[],
            pattern_time: Range::default(),
            starts: vec![Area {
                position: spawn.position,
                ..Area::default()
            }],
            player: [ahead.x, ahead.y],
            is_player: true,
            keeps_view: false,
            map,
            obstacles,
        }
    }

    /// Plays all runs.
    fn play(&self) -> Option<Fate> {
        if self.map.zones.is_empty() || self.starts.is_empty() {
            return None;
        }
        let mut fate = Fate::default();
        for run in 0..RUNS {
            let death = Run::new(self, run).play(&mut fate);
            fate.deaths.push(death);
        }
        Some(fate)
    }

    /// Returns a random place in one of the areas where it starts, and the direction in which it always
    /// looks if it does not follow the player.
    fn start(&self, dice: &mut Dice) -> (Point, Option<[[f64; 2]; 2]>) {
        let area = &self.starts[dice.pick(self.starts.len())];
        let mut within =
            |size: Point| Point::from(size.axes().map(|side| dice.span([-0.5, 0.5]) * side));
        let [box_step, own_step] = [area.fixed_size(), area.spread].map(&mut within);
        let place = area.position + area.turn.apply(box_step) + own_step;
        (place, self.keeps_view.then(|| facing(area.rotation)))
    }

    /// Chooses a pattern by chance.
    fn pattern(&self, dice: &mut Dice) -> Option<&Pattern> {
        let total: f64 = self.patterns.iter().map(|it| it.value.weight).sum();
        let mut left = dice.roll() * total;
        let mut patterns = self.patterns.iter().map(|it| &it.value);
        let chosen = patterns.find(|pattern| {
            left -= pattern.weight;
            left < 0.0
        });
        chosen.or(self.patterns.last().map(|it| &it.value))
    }

    /// Returns for how long it keeps a pattern that it takes now.
    fn pattern_end(&self, now: f64, pattern: Option<&Pattern>, dice: &mut Dice) -> f64 {
        if self.patterns.len() < 2 {
            return f64::INFINITY;
        }
        let own = pattern.and_then(|pattern| pattern.time);
        now + draw(own.unwrap_or(self.pattern_time), dice)
    }

    /// Returns the slopes that it can walk up, if it can walk, while its middle is at a height.
    fn walkable(&self, middle: f64) -> Option<Walkable> {
        let Character {
            hitbox, movement, ..
        } = self.character;
        let steepest = movement.steepest_slope.to_radians();
        let reach = (hitbox.radius + PACE) * steepest.tan() + LEVEL;
        (!movement.floats()).then(|| Walkable {
            least: steepest.cos() - ROUNDING,
            height: middle + (reach - self.half()).max(0.0),
        })
    }

    /// Tells whether nobody of its kind can stand on the floor below a point. The direction out of that is known. What
    /// is only as high as a step does not count.
    fn is_steep(&self, middle: Point, out: Point) -> bool {
        let movement = &self.character.movement;
        if out.z >= movement.steepest_slope.to_radians().cos() - ROUNDING {
            return false;
        }
        let reach = self.character.hitbox.radius.max(movement.step_height);
        let side = Point::new(out.x, out.y, 0.0).unit() * reach;
        let floor = |place: Point| {
            let from = place + Point::new(0.0, 0.0, self.half() + reach);
            self.obstacles.way(from, Point::new(0.0, 0.0, -1.0))
        };
        let ends = [floor(middle - side), floor(middle + side)];
        let [above, below] = ends.map(|way| way.unwrap_or(ENDLESS));
        below - above > movement.step_height
    }

    /// Returns half the height of its body.
    fn half(&self) -> f64 {
        self.character.hitbox.height / 2.0
    }
}

/// A run of a character.
struct Run<'a> {
    /// The character.
    traveler: &'a Traveler<'a>,
    /// The chance for everything.
    dice: Dice,
    /// How it moves now.
    pattern: Option<&'a Pattern>,
    /// Until when it does that.
    until: f64,
    /// Its directions ahead and to the right, if they never change.
    view: Option<[[f64; 2]; 2]>,
    /// Its movement to the sides.
    sides: Own,
    /// Its movement ahead and back.
    ahead: Own,
    /// The recorded movement that it repeats, if it does.
    tape: Option<Tape<'a>>,
    /// Where it is, seen from above.
    body: Body,
    /// How high it is above its base.
    climb: Climb,
    /// The height from which that counts.
    base: f64,
    /// How low and how high it can get here, seen from its base.
    heights: [f64; 2],
    /// The direction out of the floor below it, if that is too steep to stand on.
    tilt: Option<Point>,
    /// Where it was when it looked for that.
    looked: Option<[f64; 2]>,
    /// The outlines that are near.
    near: Vec<Outline>,
    /// Where it was when they were collected.
    center: Option<Point>,
    /// How far from its surface it looks for walls.
    reach: f64,
    /// The health that it has left.
    health: f64,
    /// Which zones it is in.
    inside: Vec<bool>,
    /// When each zone can hurt it again.
    ready: Vec<f64>,
    /// When it gets to other places, and to which.
    passages: Vec<(f64, Passage)>,
}

impl<'a> Run<'a> {
    /// Begins the run with a number.
    fn new(traveler: &'a Traveler<'a>, run: u64) -> Self {
        let mut dice = Dice(run.wrapping_mul(SPREAD));
        let (start, view) = traveler.start(&mut dice);
        let pattern = traveler.pattern(&mut dice);
        let until = traveler.pattern_end(0.0, pattern, &mut dice);
        let first = pattern.map(|it| it.first).unwrap_or_default();
        let swings = pattern.map_or([None; 3], |it| [it.sideways, it.forward, it.upward]);
        let zones = traveler.map.zones.len();
        Self {
            traveler,
            pattern,
            until,
            view,
            sides: Own::new(swings[0], first.sideways, &mut dice),
            ahead: Own::new(swings[1], first.forward, &mut dice),
            tape: Tape::of(pattern, 0.0),
            climb: Climb::new(swings[2], &mut dice),
            dice,
            body: Body::new([start.x, start.y]),
            base: start.z,
            heights: [0.0; 2],
            tilt: None,
            looked: None,
            near: Vec::new(),
            center: None,
            reach: 0.0,
            health: traveler.character.health,
            inside: vec![false; zones],
            ready: vec![0.0; zones],
            passages: Vec::new(),
        }
    }

    /// Plays it, and returns when the character died.
    fn play(&mut self, fate: &mut Fate) -> Option<f64> {
        self.settle();
        let frames = (LONGEST / FRAME) as usize;
        let start = self.base;
        (0..frames).map(|frame| frame as f64 * FRAME).find(|now| {
            self.look();
            fate.drop = fate.drop.max(start - self.middle().z);
            fate.visit(self.middle());
            let is_dead = self.suffer(*now, fate);
            self.decide(*now);
            self.step(*now);
            is_dead
        })
    }

    /// Returns where the middle of its body is.
    fn middle(&self) -> Point {
        let [x, y] = self.body.place;
        Point::new(x, y, self.base + self.climb.height)
    }

    /// Lifts it out of a floor, or lowers it out of a ceiling, if it appears in one.
    fn settle(&mut self) {
        let Traveler {
            character,
            obstacles,
            ..
        } = self.traveler;
        let place = above_floor(character, self.middle(), obstacles);
        self.base = place.z + rise(character, place, obstacles) - self.climb.height;
        self.look();
        let [low, high] = self.heights;
        self.base += self.climb.height.clamp(low, high) - self.climb.height;
        self.looked = None;
        self.center = None;
    }

    /// Looks for the floor, the ceiling and the walls if it has moved far enough.
    fn look(&mut self) {
        let middle = self.middle();
        let paced = self.looked.map(|place| {
            let [x, y] = moved(self.body.place, place, -1.0);
            x.hypot(y)
        });
        if paced.is_none_or(|way| way >= PACE) {
            self.looked = Some(self.body.place);
            self.find_heights(middle);
        }
        let way = self.center.map(|center| middle - center);
        if way.is_none_or(|way| way.x.hypot(way.y) >= STRIDE / 2.0 || way.z.abs() >= LEVEL) {
            self.center = Some(middle);
            self.collect(middle);
        }
    }

    /// Finds how low and how high it can get. It stands on a floor that is a small step higher, and
    /// begins to fall if there is none any more.
    fn find_heights(&mut self, middle: Point) {
        let Traveler { obstacles, .. } = self.traveler;
        let half = self.traveler.half();
        let above = obstacles.way(middle, Point::new(0.0, 0.0, 1.0));
        let below = obstacles.meet(middle, Point::new(0.0, 0.0, -1.0));
        let height = self.climb.height;
        let low = height + half - below.map_or(ENDLESS, |(way, _)| way);
        let high = height - half + above.unwrap_or(ENDLESS);
        self.tilt = below
            .map(|(_, out)| out)
            .filter(|out| self.traveler.is_steep(middle, *out));
        self.heights = [low, high.max(low)];
        let step = self.traveler.character.movement.step_height.max(1.0);
        if self.climb.stands && height - low <= step {
            self.climb.height = low;
        } else {
            self.climb.stands = false;
        }
    }

    /// Lets it slide down if it stands on a floor that is too steep. It had a speed up when it met that. Its own
    /// way cannot lead it up there.
    fn slip(&mut self, speed: f64) {
        let Some(out) = self.tilt.filter(|_| self.climb.stands) else {
            return;
        };
        let level = out.x.hypot(out.y);
        let down = [out.x / level, out.y / level];
        let along = dot(self.body.speed, down);
        let into = (along.max(0.0) * level + speed * out.z).min(0.0);
        let gain = (-along).max(0.0) - into * level;
        self.body.speed = moved(self.body.speed, down, gain);
        self.climb.speed = speed - into * out.z;
        self.climb.stands = false;
    }

    /// Collects the outlines that are near.
    fn collect(&mut self, middle: Point) {
        let Traveler {
            character,
            obstacles,
            ..
        } = self.traveler;
        let half = self.traveler.half();
        let step = character.movement.step_height.clamp(1.0, half.max(1.0));
        let ends = [middle.z - half + step, middle.z + half - 1.0];
        let span = character.hitbox.radius + self.reach + STRIDE;
        let slopes = self.traveler.walkable(middle.z);
        self.near = obstacles.outlines_for(ends, middle.z, slopes);
        let place = self.body.place;
        self.near
            .retain(|outline| distance(outline, place).0 < span);
        self.body.free = 0.0;
    }

    /// Lets the zones do what they do, and tells whether one of them kills the character.
    fn suffer(&mut self, now: f64, fate: &mut Fate) -> bool {
        let Traveler { character, map, .. } = self.traveler;
        let gain = character.regeneration * FRAME;
        self.health = (self.health + gain).min(character.health);
        let middle = self.middle();
        for (index, zone) in map.zones.iter().enumerate() {
            let was_inside = self.inside[index];
            let side = zone.side(middle, character.hitbox.radius, self.traveler.half());
            self.inside[index] = side.is_some();
            let Some(side) = side else {
                continue;
            };
            fate.touched.entry(index).or_insert(side);
            match zone.effect {
                Effect::Hurt(harm) => fate.is_hurt |= self.hurt(index, harm, now),
                Effect::Move(passage) if !was_inside => {
                    self.passages.push((now + passage.delay, passage));
                }
                effect if !was_inside => {
                    if let Some(speed) = effect.speed(middle, character.movement.gravity) {
                        fate.throws.push(Thrown {
                            zone: index,
                            place: middle,
                            speed,
                        });
                        self.throw(speed);
                    }
                }
                _ => {}
            }
        }
        self.pass(now);
        self.health <= 0.0
    }

    /// Lets a zone take away health, if it can by now, and tells whether it does. One around a character
    /// that appears does so after its pause, because it hurt the character before the life began.
    fn hurt(&mut self, index: usize, harm: Harm, now: f64) -> bool {
        let Traveler {
            character,
            is_player,
            ..
        } = self.traveler;
        let is_safe = character.invincible && harm.damage.is_finite();
        if now == 0.0 && harm.damage.is_finite() {
            self.ready[index] = harm.pause;
        }
        if now < self.ready[index] || is_safe || (*is_player && harm.spares_player) {
            return false;
        }
        self.ready[index] = now + harm.pause;
        self.health -= harm.damage;
        true
    }

    /// Gives it a speed.
    fn throw(&mut self, speed: Point) {
        self.body.speed = [speed.x, speed.y];
        self.climb.speed = speed.z;
        self.climb.stands = false;
    }

    /// Moves it to another place when it is time for that.
    fn pass(&mut self, now: f64) {
        let due = self.passages.iter().position(|(time, _)| now >= *time);
        let Some((_, passage)) = due.map(|index| self.passages.remove(index)) else {
            return;
        };
        self.body = Body::new([passage.place.x, passage.place.y]);
        self.base = passage.place.z + passage.rise * self.traveler.character.hitbox.height;
        self.climb.height = 0.0;
        self.throw(Point::default());
        self.looked = None;
        self.center = None;
        self.look();
    }

    /// Lets it take another pattern, and decide about its keys.
    fn decide(&mut self, now: f64) {
        if now >= self.until {
            self.pattern = self.traveler.pattern(&mut self.dice);
            let pattern = self.pattern;
            self.until = self.traveler.pattern_end(now, pattern, &mut self.dice);
            self.sides.swing = pattern.and_then(|it| it.sideways);
            self.ahead.swing = pattern.and_then(|it| it.forward);
            self.rewind(now);
        }
        if let Some(tape) = &mut self.tape {
            tape.steer(now, [&mut self.sides, &mut self.ahead], &mut self.dice);
        }
        self.sides.pass(now, &mut self.dice);
        self.ahead.pass(now, &mut self.dice);
    }

    /// Begins the recording of its pattern, if it has one.
    fn rewind(&mut self, now: f64) {
        let was_playing = self.tape.is_some();
        self.tape = Tape::of(self.pattern, now);
        if was_playing && self.tape.is_none() {
            self.sides.release(now);
            self.ahead.release(now);
        }
    }

    /// Moves it for a frame.
    fn step(&mut self, now: f64) {
        let Traveler {
            character, player, ..
        } = self.traveler;
        let movement = &character.movement;
        let jumps = self.pattern.and_then(|it| it.jumps);
        self.climb
            .step(movement, jumps, None, self.heights, now, &mut self.dice);
        let [x, y] = moved(self.body.place, *player, -1.0);
        let kept = self.pattern.and_then(|it| it.distance);
        let ahead = match kept {
            Some(kept) if x.hypot(y) > kept.max => 1.0,
            Some(kept) if x.hypot(y) < kept.min => -1.0,
            _ => self.ahead.way(now),
        };
        let keys = [ahead, -self.sides.way(now)];
        let front = self
            .view
            .unwrap_or_else(|| directions(*player, self.body.place));
        let walls = Walls {
            near: &self.near,
            radius: character.hitbox.radius,
            reach: 0.0,
        };
        self.body
            .go(movement, keys, front, self.climb.stands, walls);
    }
}

/// Returns where the middle of a character is that appears at a point. A floor between its body and its head is
/// below it.
pub fn above_floor(character: &Character, point: Point, obstacles: &Obstacles) -> Point {
    let hitbox = &character.hitbox;
    let head = Point::new(point.x, point.y, point.z + hitbox.lift());
    let below = obstacles.way(head, Point::new(0.0, 0.0, -1.0));
    let floor = below.map(|below| head.z - below);
    let floor = floor.filter(|floor| *floor > point.z);
    Point {
        z: floor.map_or(point.z, |floor| floor + hitbox.height / 2.0),
        ..point
    }
}

/// Returns how far up a character moves to get out of the solid around its middle, or down if that is less than 0. It
/// is 0 if the way to a side is shorter, or if the character never moves.
fn rise(character: &Character, middle: Point, obstacles: &Obstacles) -> f64 {
    let Character {
        hitbox, movement, ..
    } = character;
    let moves = movement.speed > 0.0 || movement.gravity != 0.0 || movement.flight.is_some();
    if !moves || !obstacles.contains(middle) {
        return 0.0;
    }
    let ways = obstacles.ways_out(&Capsule {
        middle,
        radius: hitbox.radius,
        half: hitbox.height / 2.0,
    });
    let longest = ways
        .into_iter()
        .max_by(|one, other| one.dot(*one).total_cmp(&other.dot(*other)));
    longest
        .filter(|way| way.z.abs() > way.x.hypot(way.y))
        .map_or(0.0, |way| way.z)
}

#[cfg(test)]
mod tests;
