//! What the zones of a map do to characters that move by themselves.
//!
//! Some games have zones that hurt, throw or move whoever gets into them, and others can only do a part
//! of that. So each character is played frame by frame in its room until a zone kills it. That tells when
//! it dies, and how fast it is when a zone has thrown it. All chance comes from fixed seeds, so everything
//! here gives the same result each time and on each computer.

pub mod actor;
pub mod crowd;
pub mod growth;
pub mod hero;
pub mod jet;

use std::collections::BTreeMap;

use crate::distances::{FRAME, SPREAD, draw};
use crate::heights::dice::Dice;
use crate::model::Sourced;
use crate::model::map::{Area, Effect, Harm, Map, Passage, Spawn};
use crate::model::profiles::{Bot, Character, Pattern, Range};
use crate::model::space::{Point, bounds};
use crate::obstacles::{Obstacles, Outline, Walkable};
use crate::walking::{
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

    /// Lifts it out of a floor, or lowers it out of a ceiling, if it appears partly in one.
    fn settle(&mut self) {
        let Traveler {
            character,
            obstacles,
            ..
        } = self.traveler;
        self.base = above_floor(character, self.middle(), obstacles).z - self.climb.height;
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
        }
        self.sides.pass(now, &mut self.dice);
        self.ahead.pass(now, &mut self.dice);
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

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::heights::pushed::samples::sphere;
    use crate::model::map::{Spawn, SpawnGroup, Zone};
    use crate::model::profiles::{First, Half, Head, Movement, Start, Swing};
    use crate::model::solid::{Shape, Solid, Surface};
    use crate::model::space::Rotation;

    /// Returns a bot that moves to the player for 10 s, then back.
    pub fn runner() -> Bot {
        let time = Range::new(10.0, 10.0);
        let mut bot = sphere();
        bot.character.invincible = false;
        bot.character.hitbox.radius = 50.0;
        bot.character.hitbox.height = 100.0;
        bot.character.movement = Movement {
            speed: 1000.0,
            acceleration: 100_000.0,
            friction: 8.0,
            air_control: 1.0,
            ..Movement::default()
        };
        bot.patterns = vec![Sourced::unsourced(Pattern {
            weight: 1.0,
            forward: Some(Swing {
                there: time,
                back: time,
                ..Swing::default()
            }),
            first: First {
                forward: Some(Start {
                    half: Half::There,
                    returns: true,
                }),
                ..First::default()
            },
            ..Pattern::default()
        })];
        bot
    }

    /// Returns a map with a floor whose top is at 0, the bot at 50 cm above it, the player 3000 cm before
    /// it, and zones of which each is a cube of 200 cm.
    pub fn map(zones: &[(Point, Effect)]) -> Map {
        let zones = zones.iter().map(|(position, effect)| Zone {
            position: *position,
            rotation: Rotation::default(),
            size: Point::new(200.0, 200.0, 200.0),
            effect: *effect,
        });
        Map {
            solids: vec![Solid {
                shape: Shape::Box,
                position: Point::new(0.0, 0.0, -50.0),
                rotation: Rotation::default(),
                size: Point::new(20_000.0, 20_000.0, 100.0),
                surface: Surface::Wall,
            }],
            player_spawns: vec![Spawn {
                position: Point::new(3000.0, 0.0, 50.0),
                ..Spawn::default()
            }],
            spawn_groups: vec![SpawnGroup {
                path: None,
                bots: vec!["Bot".to_owned()],
                areas: vec![Area {
                    position: Point::new(0.0, 0.0, 50.0),
                    ..Area::default()
                }],
            }],
            zones: zones.collect(),
        }
    }

    /// A tiny body below a floor is on top of it if its head is above, and stays where it is without that.
    #[test]
    fn heads_decide_about_the_floor() {
        let mut character = runner().character;
        character.hitbox.height = 1.0;
        let map = map(&[]);
        let start = Point::new(0.0, 0.0, -120.0);
        let head = Head {
            radius: 60.0,
            offset: 200.0,
        };
        for (head, expected) in [(None, -120.0), (Some(head), 0.5)] {
            character.hitbox.head = head;
            let found = above_floor(&character, start, &Obstacles::of(&map));
            assert_eq!(found.z, expected);
        }
    }

    /// Plays a bot in a map.
    fn play(bot: &Bot, map: &Map) -> Fate {
        Fate::of_bot("Bot", bot, map, &Obstacles::of(&map)).expect("there are zones")
    }

    /// Returns a zone that takes away so much health each second, or kills.
    fn harm(damage: f64) -> Effect {
        Effect::Hurt(Harm {
            damage,
            pause: 1.0,
            spares_player: true,
        })
    }

    /// Returns the life of a bot that should die after the same time in each run.
    fn life(fate: &Fate) -> f64 {
        let life = fate.life().expect("the bot always dies");
        assert!(life.is_fixed);
        life.time
    }

    /// A bot dies when its surface gets to a deadly zone, here after 850 cm.
    #[test]
    fn deadly_zones_kill_at_their_side() {
        let fate = play(
            &runner(),
            &map(&[(Point::new(1000.0, 0.0, 50.0), harm(f64::INFINITY))]),
        );
        assert!((life(&fate) - 0.86).abs() < 0.03, "{fate:?}");
    }

    /// A bot that does not look at the player goes the way of its spawn point, so it misses a zone that is
    /// on the way to the player and gets into one that is at its side.
    #[test]
    fn bots_can_keep_their_view() {
        let zones = [Point::new(1000.0, 0.0, 50.0), Point::new(0.0, 1000.0, 50.0)];
        let mut map = map(&zones.map(|place| (place, harm(f64::INFINITY))));
        map.spawn_groups[0].areas[0].rotation = Rotation::from_degrees(0.0, 0.0, 90.0);
        let mut bot = runner();
        assert!(!play(&bot, &map).touched.contains_key(&1));
        bot.keeps_view = true;
        let fate = play(&bot, &map);
        assert!(
            fate.touched.contains_key(&1) && !fate.touched.contains_key(&0),
            "{fate:?}"
        );
    }

    /// A bot that appears in a zone loses health after a second and then each second.
    #[test]
    fn harm_comes_again_after_each_pause() {
        let mut bot = runner();
        bot.character.movement.speed = 0.0;
        let zones = [(Point::new(0.0, 0.0, 50.0), harm(30.0))];
        assert!((life(&play(&bot, &map(&zones))) - 4.0).abs() < 0.03);
        bot.character.invincible = true;
        assert_eq!(play(&bot, &map(&zones)).life(), None);
        let deadly = [(zones[0].0, harm(f64::INFINITY))];
        assert_eq!(life(&play(&bot, &map(&deadly))), 0.0);
    }

    /// Two zones together take a bot to where it dies.
    #[test]
    fn bots_are_moved_to_deadly_zones() {
        let away = Passage {
            place: Point::new(0.0, 5000.0, 0.0),
            rise: 0.5,
            rotation: Rotation::default(),
            delay: 0.5,
        };
        let fate = play(
            &runner(),
            &map(&[
                (Point::new(1000.0, 0.0, 50.0), Effect::Move(away)),
                (Point::new(0.0, 5000.0, 50.0), harm(f64::INFINITY)),
            ]),
        );
        assert!((life(&fate) - 1.38).abs() < 0.05, "{fate:?}");
        assert_eq!(fate.touched[&0], Point::new(1.0, 0.0, 0.0));
        assert!(fate.touched.contains_key(&1));
    }

    /// A zone throws a bot up to its highest point again and again, whatever its gravity is.
    #[test]
    fn bots_are_thrown_to_a_point() {
        let mut bot = runner();
        bot.character.movement = Movement {
            gravity: 2.0,
            ..Movement::default()
        };
        let peak = Point::new(0.0, 0.0, 540.0);
        let fate = play(
            &bot,
            &map(&[(Point::new(0.0, 0.0, -50.0), Effect::Throw(peak))]),
        );
        let speed = fate.throws[1].speed;
        assert!(fate.throws.len() > 10 && fate.life().is_none() && !fate.is_hurt);
        assert!((1313.0..1330.0).contains(&speed.z), "{speed:?}");
    }

    /// A bot without gravity falls asleep in a zone that should throw it.
    #[test]
    fn nothing_throws_floating_characters() {
        let peak = Effect::Throw(Point::new(100.0, 0.0, 540.0));
        assert_eq!(peak.speed(Point::default(), 0.0), Some(Point::default()));
        assert_eq!(peak.speed(Point::new(0.0, 0.0, 600.0), 1.0), None);
    }

    /// A player without keys falls through a hole, and through the zone in it.
    #[test]
    fn players_fall_into_zones() {
        let mut map = map(&[(Point::new(3000.0, 0.0, -1000.0), harm(f64::INFINITY))]);
        map.solids.clear();
        let mut player = runner().character;
        player.movement.gravity = 1.0;
        let spawn = map.player_spawns[0];
        let play = |map: &Map| {
            let fate = Fate::of_player(&player, &spawn, map, &Obstacles::of(&map));
            fate.expect("there are zones")
        };
        let fate = play(&map);
        assert_eq!(fate.life(), None);
        assert_eq!(
            fate.touched,
            BTreeMap::from([(0, Point::new(0.0, 0.0, -1.0))])
        );
        map.zones[0].effect = Effect::Hurt(Harm {
            damage: f64::INFINITY,
            pause: 0.0,
            spares_player: false,
        });
        let fate = play(&map);
        assert!((life(&fate) - 1.35).abs() < 0.05, "{fate:?}");
        assert!((895.0..915.0).contains(&fate.drop), "{fate:?}");
    }

    /// Lives that take different times have a mean one. Those that last longer than the run make it
    /// longer, and zones that seldom kill give none.
    #[test]
    fn lives_have_a_mean_time() {
        let life = |deaths: &[Option<f64>]| {
            let fate = Fate {
                deaths: deaths.to_vec(),
                is_hurt: true,
                ..Fate::default()
            };
            fate.life().map(|life| (life.time, life.is_fixed))
        };
        assert_eq!(life(&[Some(2.0), Some(2.1)]), Some((2.05, true)));
        assert_eq!(life(&[Some(2.0), Some(4.0)]), Some((3.0, false)));
        assert_eq!(life(&[Some(2.0), None]), Some((62.0, false)));
        assert_eq!(life(&[Some(2.0), None, None]), None);
    }
}

/// Compares how the bots of all installed scenarios move before and after a conversion.
#[cfg(test)]
mod movement_check {
    use super::*;
    use crate::contracts::Effort;
    use crate::convert::convert;
    use crate::games::{FileName, find, find_nothing};
    use crate::model::Scenario;
    use crate::model::profiles::Directions;
    use crate::parallel::in_parallel;
    use std::fs;
    use std::path::{Path, PathBuf};

    /// The folders with the scenarios of KovaaKs, and how deep they are.
    const FOLDERS: [&str; 2] = [
        r"C:\Program Files (x86)\Steam\steamapps\common\FPSAimTrainer\FPSAimTrainer\Saved\SaveGames\Scenarios",
        r"C:\Program Files (x86)\Steam\steamapps\workshop\content\824270",
    ];

    /// Number of runs of each version.
    const PLAYED: u64 = 24;

    /// Length of a run in seconds.
    const LENGTH: f64 = 15.0;

    /// Number of places of a habit that are compared.
    const STEPS: usize = 200;

    /// Number of frames between two places that count.
    const EVERY: usize = 12;

    /// How a bot moved in all of its runs.
    #[derive(Debug, Clone)]
    struct Habit {
        /// Its places along both axes and its heights above the start, each sorted.
        places: [Vec<f64>; 3],
        /// Its mean level speed.
        speed: f64,
        /// Share of the runs in which it got more than 1 m below its start.
        falls: f64,
    }

    /// Lists all scenario files below a folder.
    fn files(folder: &Path, found: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                files(&path, found);
            } else if path.extension().is_some_and(|it| it == "sce") {
                found.push(path);
            }
        }
    }

    /// Plays a bot with other chances for each set.
    fn play(name: &str, bot: &Bot, map: &Map, obstacles: &Obstacles, set: u64) -> Option<Habit> {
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
        if traveler.starts.is_empty() || !bot.moves_level() {
            return None;
        }
        let mut habit = Habit {
            places: Default::default(),
            speed: 0.0,
            falls: 0.0,
        };
        let mut count: f64 = 0.0;
        for seed in 0..PLAYED {
            let mut run = Run::new(&traveler, seed + set * PLAYED);
            let mut fate = Fate::default();
            let start = run.base;
            let mut lowest = start;
            for frame in 0..(LENGTH / FRAME) as usize {
                let now = frame as f64 * FRAME;
                run.look();
                if run.suffer(now, &mut fate) {
                    break;
                }
                run.decide(now);
                run.step(now);
                let middle = run.middle();
                lowest = lowest.min(middle.z);
                if frame % EVERY == 0 {
                    let values = [middle.x, middle.y, middle.z - start];
                    habit
                        .places
                        .iter_mut()
                        .zip(values)
                        .for_each(|(all, it)| all.push(it));
                    habit.speed += run.body.speed[0].hypot(run.body.speed[1]);
                    count += 1.0;
                }
            }
            habit.falls += f64::from(start - lowest > 100.0) / PLAYED as f64;
        }
        habit.speed /= count.max(1.0);
        habit
            .places
            .iter_mut()
            .for_each(|all| all.sort_by(f64::total_cmp));
        Some(habit)
    }

    /// Returns how far the places of two habits are apart on average, along each axis.
    fn gaps(one: &Habit, other: &Habit) -> [f64; 3] {
        let at = |all: &[f64], share: f64| all.get((all.len() as f64 * share) as usize).copied();
        [0, 1, 2].map(|axis| {
            let shares = (0..STEPS).map(|step| (step as f64 + 0.5) / STEPS as f64);
            let pairs = shares.filter_map(|share| {
                at(&one.places[axis], share).zip(at(&other.places[axis], share))
            });
            pairs.map(|(a, b)| (a - b).abs()).sum::<f64>() / STEPS as f64
        })
    }

    /// Names what a bot has that this check does not play, or that a conversion replaces on purpose.
    fn features(name: &str, bot: &Bot, map: &Map) -> String {
        let movement = &bot.character.movement;
        let patterns = || bot.patterns.iter().map(|it| &it.value);
        let has_path = map
            .spawn_groups
            .iter()
            .any(|group| group.path.is_some() && group.bots.iter().any(|it| it == name));
        let known = [
            (has_path, "path"),
            (bot.boost.is_some(), "boost"),
            (bot.dash.is_some(), "dash"),
            (bot.approach.is_some(), "approach"),
            (movement.jetpack.is_some(), "jetpack"),
            (movement.flight.is_some(), "flies"),
            (movement.bounces, "bounces"),
            (!bot.pushes.is_empty(), "pushes"),
            (bot.waits, "waits"),
            (bot.keeps_view, "view"),
            (patterns().any(|it| it.walls.is_some()), "walls"),
            (patterns().any(|it| it.distance.is_some()), "distance"),
            (patterns().any(|it| it.forward.is_some()), "forward"),
            (patterns().any(|it| it.jumps.is_some()), "jumps"),
            (movement.air_friction > 0.0, "air"),
            (movement.directions != Directions::default(), "directions"),
            (bot.patterns.len() > 1, "several"),
        ];
        let known = known.iter().filter(|(is_there, _)| *is_there);
        known.map(|(_, name)| *name).collect::<Vec<_>>().join("+")
    }

    /// Reads a converted scenario back.
    fn converted(file: &[u8], name: &str) -> Option<Scenario> {
        let [source, target] = ["sce", "scen"].map(|it| find(it).expect("the game is known"));
        let new = convert(
            source,
            target,
            file,
            name,
            "New",
            &find_nothing,
            Effort::Quick,
        )
        .ok()?
        .0;
        let part = |wanted: &FileName| {
            let mut parts = new.parts.iter();
            let found =
                parts.find(|part| part.file_name().eq_ignore_ascii_case(&wanted.to_string()));
            found.map(|part| part.content.clone())
        };
        Some(target.read(&new.content, "New", &part).ok()?.0)
    }

    /// Returns what is different for the bots of a file, one line for each bot.
    fn check(path: &Path) -> Vec<String> {
        let name = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let Ok(file) = fs::read(path) else {
            return Vec::new();
        };
        let source = find("sce").expect("the game is known");
        let Ok((before, _)) = source.read(&file, &name, &find_nothing) else {
            return Vec::new();
        };
        let Some(after) = converted(&file, &name) else {
            return vec![format!("FAILED|{name}")];
        };
        let Some((old, new)) = before.geometry.as_ref().zip(after.geometry.as_ref()) else {
            return Vec::new();
        };
        let [solid, new_solid] = [old, new].map(|map| Obstacles::of(&map.value));
        let kinds = before.bots.value.kinds.iter();
        let lines = kinds.filter_map(|kind| {
            let bot = &kind.profile.as_ref()?.value;
            let ending = format!("- {}", kind.name);
            let mut others = after.bots.value.kinds.iter();
            let other = others.find(|it| it.name.ends_with(&ending))?;
            let twin = &other.profile.as_ref()?.value;
            let own = play(&kind.name, bot, &old.value, &solid, 0)?;
            let again = play(&kind.name, bot, &old.value, &solid, 1)?;
            let Some(theirs) = play(&other.name, twin, &new.value, &new_solid, 2) else {
                return Some(format!("STANDS|{name}|{}|{:.0}", kind.name, own.speed));
            };
            let [luck, real] = [gaps(&own, &again), gaps(&own, &theirs)];
            Some(format!(
                "BOT|{name}|{}|{:.0}|{:.0}|{:.2}|{:.2}|{:.0}|{:.0}|{:.0}|{:.0}|{:.0}|{:.0}|{}",
                kind.name,
                own.speed,
                theirs.speed,
                own.falls,
                theirs.falls,
                luck[0],
                real[0],
                luck[1],
                real[1],
                luck[2],
                real[2],
                features(&kind.name, bot, &old.value)
            ))
        });
        lines.collect()
    }

    /// Prints how the bots of all installed scenarios move in both versions.
    #[test]
    #[ignore = "plays all installed scenarios"]
    fn bots_move_the_same() {
        let mut found = Vec::new();
        FOLDERS
            .iter()
            .for_each(|folder| files(Path::new(folder), &mut found));
        for line in in_parallel(&found, |path| check(path)).concat() {
            println!("{line}");
        }
    }
}
