//! What the zones of a map do to characters that move by themselves.
//!
//! Some games have zones that hurt, throw or move whoever gets into them, and others can only do a part
//! of that. So each character is played frame by frame in its room until a zone kills it. That tells when
//! it dies, and how fast it is when a zone has thrown it. All chance comes from fixed seeds, so everything
//! here gives the same result each time and on each computer.

pub mod actor;
pub mod acts;
pub(crate) mod agenda;
pub mod bursts;
pub mod carried;
mod clearing;
pub mod crowd;
pub mod doors;
mod feet;
pub mod figure;
pub mod gait;
mod gaze;
pub mod glide;
pub mod growth;
#[cfg(any(test, feature = "samples"))]
pub mod habits;
pub mod hero;
pub mod hops;
mod keys;
pub(crate) mod lean;
pub mod legs;
pub mod marks;
mod minds;
pub(crate) mod passing;
mod perch;
pub mod pilot;
pub mod rebounds;
pub mod reels;
mod reins;
pub mod rest;
mod rides;
pub mod role;
mod run;
pub mod skills;
mod stance;
pub mod takes;
mod tape;
mod tick;
pub mod tries;
pub mod wings;

use crate::SIMULATION;
use geometry::maths::Maths;
use physics::PHYSICS;
use std::collections::BTreeMap;

use feet::Feet;
use hops::Spring;
use lean::Lean;
use run::State;
use tape::Tape;
use tick::Tick;

use contracts::scenario::Sourced;
use contracts::scenario::map::{Area, Map, Passage, Spawn};
use contracts::scenario::profiles::{Bot, Character, Movement, Pattern, Range};
use geometry::mesh::Placement;
use geometry::space::{Point, bounds};
use physics::distances::draw;
use physics::ground::Way;
use physics::heights::dice::Dice;
use physics::obstacles::{Around, Capsule, Footing, Near, Obstacles, Walkable};
use physics::walking::{Body, Climb, Own, facing};
pub(crate) use physics::walking::{begins_back, renew};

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
        Traveler::of_bot(name, bot, map, obstacles)?.play()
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
        let survived = (self.deaths.len() - deaths.len()) as f64 * SIMULATION.zones.longest;
        let time = (deaths.iter().sum::<f64>() + survived) / deaths.len() as f64;
        let is_near = |death: &f64| (death - time).abs() <= SIMULATION.zones.same * time;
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
    /// How likely each of them is the next one among those that are left, if each comes once before any comes again.
    once: &'a [f64],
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
    /// Returns a bot with its places, if there is a player at whom it looks.
    fn of_bot(name: &str, bot: &'a Bot, map: &'a Map, obstacles: &'a Obstacles) -> Option<Self> {
        let player = map.player_spawns.first()?.position;
        Some(Self {
            character: &bot.character,
            patterns: if bot.waits { &[] } else { &bot.patterns },
            once: &bot.patterns_once,
            pattern_time: bot.pattern_time,
            starts: map.areas(name).to_vec(),
            player: [player.x, player.y],
            is_player: false,
            keeps_view: bot.keeps_view,
            map,
            obstacles,
        })
    }

    /// Returns a player who appears at a point and looks ahead.
    fn of_player(
        character: &'a Character,
        spawn: &Spawn,
        map: &'a Map,
        obstacles: &'a Obstacles,
    ) -> Self {
        let ahead = spawn.position
            + spawn
                .rotation
                .apply(Point::new(PHYSICS.walking.stride, 0.0, 0.0));
        Self {
            character,
            patterns: &[],
            once: &[],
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

    /// Plays all runs, without what is left of each once nothing changes any more.
    fn play(&self) -> Option<Fate> {
        self.play_until(|run, last| run.rests(last))
    }

    /// Plays all runs until something is true of them after a frame. That gets their state before the frame.
    fn play_until(&self, is_over: impl Fn(&Run, &State) -> bool) -> Option<Fate> {
        if self.map.zones.is_empty() || self.starts.is_empty() {
            return None;
        }
        let mut fate = Fate::default();
        for run in 0..SIMULATION.zones.runs {
            let death = Run::new(self, run, None).play(&mut fate, &is_over);
            fate.deaths.push(death);
        }
        Some(fate)
    }

    /// Draws one of the areas where it starts by their weights.
    fn area(&self, dice: &mut Dice) -> &Area {
        let total: f64 = self.starts.iter().map(|area| area.weight).sum();
        let mut left = total * dice.roll();
        let mut areas = self.starts.iter();
        let found = areas.find(|area| {
            left -= area.weight;
            left <= 0.0
        });
        found.unwrap_or(&self.starts[self.starts.len() - 1])
    }

    /// Returns a random place in an area where it starts, and the direction in which it always looks if it does not follow
    /// the player.
    fn start(&self, area: &Area, dice: &mut Dice) -> (Point, Option<[[f64; 2]; 2]>) {
        let mut within =
            |size: Point| Point::from(size.axes().map(|side| dice.span([-0.5, 0.5]) * side));
        let [box_step, own_step] = [area.fixed_size(), area.spread].map(&mut within);
        let place = area.position + area.turn.apply(box_step) + own_step;
        (place, self.keeps_view.then(|| facing(area.rotation)))
    }

    /// Chooses a pattern by chance. The bits of a number tell which ones already came.
    fn pattern(&self, came: &mut u64, dice: &mut Dice) -> Option<&Pattern> {
        self.patterns
            .get(self.drawn(came, dice))
            .map(|it| &it.value)
    }

    /// Returns the number of a pattern that it draws. The bits of a number tell which ones already came.
    fn drawn(&self, came: &mut u64, dice: &mut Dice) -> usize {
        if self.once.is_empty() {
            drawn(self.patterns, dice)
        } else {
            drawn_once(self.once, came, dice.roll())
        }
    }

    /// Returns until when it keeps a pattern that it takes now. That never ends if the time for it is 0 or less, because the timers of both
    /// games do not begin with that (0x143071620 in Aimbeast, 0x1430496d0 in KovaaKs).
    fn pattern_end(&self, now: f64, pattern: Option<&Pattern>, dice: &mut Dice) -> f64 {
        let renews = pattern.is_some_and(|pattern| pattern.renewal.is_some());
        if self.patterns.len() < 2 && !renews {
            return f64::INFINITY;
        }
        let own = pattern.and_then(|pattern| pattern.time);
        let time = draw(own.unwrap_or(self.pattern_time), dice);
        if time > 0.0 {
            now + time
        } else {
            f64::INFINITY
        }
    }

    /// Returns the slopes that it can walk up, if it can walk, while its middle is at a height.
    fn walkable(&self, middle: f64) -> Option<Walkable> {
        let Character {
            hitbox, movement, ..
        } = self.character;
        let steepest = movement.steepest_slope.to_radians();
        let reach =
            (hitbox.radius + SIMULATION.zones.pace) * steepest.tangent() + PHYSICS.walking.level;
        (!movement.floats()).then(|| Walkable {
            least: steepest.cosine() - SIMULATION.zones.rounding,
            height: middle + (reach - self.half()).max(0.0),
        })
    }

    /// Tells whether nobody of its kind can stand on the floor below a point. The direction out of that is known. What
    /// is only as high as a step does not count.
    fn is_steep(&self, middle: Point, out: Point) -> bool {
        let movement = &self.character.movement;
        if out.z >= movement.steepest_slope.to_radians().cosine() - SIMULATION.zones.rounding {
            return false;
        }
        let reach = self.character.hitbox.radius.max(movement.step_height);
        let side = Point::new(out.x, out.y, 0.0).unit() * reach;
        let floor = |place: Point| {
            let from = place + Point::new(0.0, 0.0, self.half() + reach);
            self.obstacles.way(from, Point::new(0.0, 0.0, -1.0))
        };
        let ends = [floor(middle - side), floor(middle + side)];
        let [above, below] = ends.map(|way| way.unwrap_or(SIMULATION.zones.endless));
        below - above > movement.step_height
    }

    /// Returns how far below its middle the floor is that carries it, and the direction out of it.
    fn floor(&self, middle: Point) -> Option<(f64, Point)> {
        let body = capsule(self.character, middle);
        self.obstacles.floor(&body, footing(self.character))
    }

    /// Returns the same if it stands with a flat base.
    fn flat_floor(&self, middle: Point) -> Option<(f64, Point)> {
        let body = capsule(self.character, middle);
        self.obstacles.flat_floor(&body, footing(self.character))
    }

    /// Collects the outlines that are near a place, between two heights. It looks as far as it needs to from its surface.
    fn collect(&self, middle: Point, ends: [f64; 2], reach: f64, near: &mut Near) {
        let around = Around {
            place: [middle.x, middle.y],
            span: self.character.hitbox.radius + reach + PHYSICS.walking.stride,
            ends,
            height: middle.z,
            walkable: self.walkable(middle.z),
        };
        self.obstacles.collect_around(&around, near);
        self.obstacles.collect_loose(&around, near);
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
    /// The area in which it started.
    area: &'a Area,
    /// The chance for everything.
    dice: Dice,
    /// How it moves now.
    pattern: Option<&'a Pattern>,
    /// Which of its patterns already came, as bits, if each comes once before any comes again.
    came: u64,
    /// Until when it does that.
    until: f64,
    /// Its directions ahead and to the right, if they never change.
    view: Option<[[f64; 2]; 2]>,
    /// How far it looks up or down, if its game lets it do that.
    lean: Lean,
    /// How it leaned before a teleporter stood it upright in this frame, if one did.
    leaned: Option<Lean>,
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
    /// The direction out of the floor below it, however steep that is.
    out: Point,
    /// How much lower its body is now because it crouches.
    lower: f64,
    /// Whether it stands with a flat base instead of its round end.
    is_flat: bool,
    /// Its capsule, if it moves as one by the rules of its game. Its heights then only tell how much room there is.
    feet: Option<Feet>,
    /// Where it was when it looked for that.
    looked: Option<[f64; 2]>,
    /// The outlines that are near.
    near: Near,
    /// Where it was when they were collected.
    center: Option<Point>,
    /// How far from its surface it looks for walls.
    reach: f64,
    /// The health that it has left.
    health: f64,
    /// Which zones it is in.
    inside: Vec<bool>,
    /// How often each box of the map had ended all of its touches when its body last heard about them.
    shifts: Vec<u32>,
    /// The body with which it last asked what it touches.
    asked: Option<Capsule>,
    /// Whether it has got a size since then, also if that is the same one.
    is_sized: bool,
    /// When each zone can hurt it again.
    ready: Vec<f64>,
    /// When it gets to other places, and to which.
    passages: Vec<(f64, Passage)>,
    /// Time of a frame of its game in seconds.
    beat: f64,
    /// Time of a frame in seconds in which it moves.
    frame: f64,
    /// Its own frames, if it does not move in those of its game.
    tick: Option<Tick>,
    /// Those of its last character that had some, if the one that it is now has none.
    idle: Option<Tick>,
    /// The ways that its body went in its last movement, also while something carried it. Nobody has noticed them yet.
    ways: Vec<Way>,
    /// The number of the thing that carries it since its last movement, and where that was then.
    carrier: Option<(usize, Placement)>,
    /// Its jump key and its jumps since it stood, if it moves as a capsule.
    spring: Spring,
    /// The speed that its next movement takes instead of its own, if something has launched it since the last one. A jump comes before that (`LaunchCharacter`,
    /// 0x1429fd730, 0x1429ffac8).
    pending: Option<Point>,
}

impl<'a> Run<'a> {
    /// Begins the run with a number, a step away from an area that it keeps or else in one that it draws.
    fn new(traveler: &'a Traveler<'a>, run: u64, kept: Option<(&'a Area, Point)>) -> Self {
        let mut dice = Dice(run.wrapping_mul(PHYSICS.distances.spread));
        let drawn = traveler.area(&mut dice);
        let (area, step) = kept.unwrap_or((drawn, Point::default()));
        let (start, view) = traveler.start(area, &mut dice);
        let start = start + step;
        let mut came = 0;
        let pattern = traveler.pattern(&mut came, &mut dice);
        let until = traveler.pattern_end(0.0, pattern, &mut dice);
        let first = pattern.map(|it| it.first).unwrap_or_default();
        let swings = pattern.map_or([None; 3], |it| {
            [it.sideways, it.forward, it.steady_upward()]
        });
        let zones = traveler.map.zones.len();
        Self {
            traveler,
            area,
            pattern,
            came,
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
            out: Point::new(0.0, 0.0, 1.0),
            lower: 0.0,
            is_flat: false,
            feet: None,
            looked: None,
            near: Near::default(),
            center: None,
            reach: 0.0,
            health: traveler.character.health,
            inside: vec![false; zones],
            shifts: Vec::new(),
            asked: None,
            is_sized: false,
            ready: vec![0.0; zones],
            passages: Vec::with_capacity(zones),
            beat: PHYSICS.clock.frame,
            frame: PHYSICS.clock.frame,
            tick: None,
            idle: None,
            ways: Vec::new(),
            carrier: None,
            lean: Lean::default(),
            leaned: None,
            spring: Spring::default(),
            pending: None,
        }
    }
}

/// Returns the number of a pattern that a bot draws by how often it uses each.
pub(crate) fn drawn(patterns: &[Sourced<Pattern>], dice: &mut Dice) -> usize {
    let total: f64 = patterns.iter().map(|it| it.value.weight).sum();
    let mut left = dice.roll() * total;
    let chosen = patterns.iter().position(|pattern| {
        left -= pattern.value.weight;
        left < 0.0
    });
    chosen.unwrap_or(patterns.len().saturating_sub(1))
}

/// Returns the number of a pattern that a bot draws among those that did not come yet, and remembers it as a bit. If all
/// came, it draws among all again.
fn drawn_once(chances: &[f64], came: &mut u64, roll: f64) -> usize {
    let bit = |index: usize| 1_u64.checked_shl(index as u32).unwrap_or_default();
    let sum = |came: u64| -> f64 {
        let left = chances.iter().enumerate();
        left.map(|(index, chance)| if came & bit(index) == 0 { *chance } else { 0.0 })
            .sum()
    };
    if sum(*came) <= 0.0 {
        *came = 0;
    }
    let mut left = roll * sum(*came);
    let mut last = 0;
    for (index, chance) in chances.iter().enumerate() {
        if *chance <= 0.0 || *came & bit(index) != 0 {
            continue;
        }
        last = index;
        left -= chance;
        if left <= 0.0 {
            break;
        }
    }
    *came |= bit(last);
    last
}

/// Does the same as [`renew`] for a movement that is upright, which stands for one on the level.
pub(crate) fn renew_upright(own: &mut Own, pattern: &Pattern, now: f64, dice: &mut Dice) {
    let (Some(swing), Some(renewal)) = (pattern.upright(), pattern.renewal) else {
        return;
    };
    own.swing = Some(swing);
    renew(
        own,
        pattern.first.upward,
        renewal.returns[0],
        true,
        now,
        dice,
    );
}

/// Returns the body of a character with its middle at a point.
pub fn capsule(character: &Character, middle: Point) -> Capsule {
    Capsule::upright(
        middle,
        [character.hitbox.radius, character.hitbox.height / 2.0],
    )
}

/// Returns what a character can stand on. A step ends at its middle, because something higher is above it.
pub fn footing(character: &Character) -> Footing {
    let Movement {
        step_height,
        steepest_slope,
        ..
    } = character.movement;
    Footing {
        step: step_height.clamp(1.0, (character.hitbox.height / 2.0).max(1.0)),
        least: steepest_slope.to_radians().cosine() - SIMULATION.zones.rounding,
    }
}

/// Returns where the middle of a character is that appears at a point. A floor between its body and its head is
/// below it.
pub fn above_floor(character: &Character, point: Point, obstacles: &Obstacles) -> Point {
    let hitbox = &character.hitbox;
    let head = Point::new(point.x, point.y, point.z + hitbox.lift());
    let end = Capsule {
        half: hitbox.radius,
        ..capsule(character, head)
    };
    let step = Footing {
        step: hitbox.radius,
        ..footing(character)
    };
    let floor = obstacles.floor(&end, step).map(|(below, _)| head.z - below);
    let floor = floor.filter(|floor| *floor > point.z);
    Point {
        z: floor.map_or(point.z, |floor| floor + hitbox.height / 2.0),
        ..point
    }
}

/// Returns how far up a character moves to get out of the solid around its middle, or down if that is less than 0. It
/// is 0 if the way to a side is shorter, or if the character never moves.
fn rise(character: &Character, middle: Point, obstacles: &Obstacles) -> f64 {
    if !character.movement.is_mobile() || !obstacles.contains(middle) {
        return 0.0;
    }
    let ways = obstacles.ways_out(&capsule(character, middle));
    let longest = ways
        .into_iter()
        .max_by(|one, other| one.dot(*one).total_cmp(&other.dot(*other)));
    longest
        .filter(|way| way.z.abs() > way.x.hypotenuse(way.y))
        .map_or(0.0, |way| way.z)
}

#[cfg(test)]
mod tests;
