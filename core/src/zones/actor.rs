//! Lets a bot live in its room frame by frame, so that somebody can watch it or play against it.
//!
//! This is the run of a bot among the zones of a map with everything else that it does: it turns around at
//! walls by the rule of its game, others push it, and it dashes, stops and pushes itself up.

use super::crowd::Blocker;
use super::growth::Growth;
use super::jet::{Burner, Jet};
use super::{Fate, Run, Traveler};
use crate::distances::crossing::{Crossing, Sweep};
use crate::distances::{self, FRAME, SPREAD, Way, draw};
use crate::heights::dice::Dice;
use crate::model::BotKind;
use crate::model::map::{GRAVITY, Map, Path};
use crate::model::profiles::{
    Approach, Bot, Crouching, Flight, Heading, Held, Movement, Pattern, Range, Swing,
};
use crate::model::space::Point;
use crate::obstacles::{Obstacles, Outline};
use crate::pushing::Pushers;
use crate::walking::{Own, Walls, directions, moved, time_of};
use crate::walls::{Rule, Side, View, end_time, leads_away, obey};

/// Number of frames after which the pushes of others are looked at again.
const PUSH: usize = 3;

/// What a game does with a bot in its own way.
#[derive(Debug)]
pub struct Manner<R> {
    /// The rules by which it turns around at walls: between left and right, and between ahead and back.
    pub turns: [R; 2],
    /// How its height changes besides its jumps.
    pub height: Height,
    /// How it keeps its distance with these times ahead and back, if it moves from one end of it to the other.
    pub sweep: Option<(Sweep, Swing)>,
    /// How it changes its size by itself, if it does.
    pub growth: Option<Growth>,
}

/// How the height of a bot changes.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Height {
    /// By its own times, until a floor or a ceiling stops it.
    #[default]
    Stopped,
    /// By its own times, through every floor and ceiling, but it turns around when they are close.
    Turned(Looks),
    /// It has no times, and nothing takes away a speed that something else gave it.
    Kept,
    /// By a jetpack with its own times.
    Lifted(Jet),
}

/// How a floor and a ceiling turn a flying bot around that they do not stop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Looks {
    /// How close the floor and the ceiling have to be.
    pub ranges: [f64; 2],
    /// What slows it down while it moves down, and while it moves up.
    pub braking: [f64; 2],
}

/// A kind of bot in its room.
pub struct Role<'a> {
    /// The bot.
    pub bot: &'a Bot,
    /// The bot with what it can meet.
    traveler: Traveler<'a>,
    /// The bots that push it.
    pushers: Pushers,
    /// The way that it follows, if it does.
    path: Option<&'a Path>,
}

impl<'a> Role<'a> {
    /// Returns one of the bots of a scenario, if there is a place for it and for a player.
    pub fn new(
        kind: &'a BotKind,
        kinds: &[BotKind],
        map: &'a Map,
        obstacles: &'a Obstacles,
    ) -> Option<Self> {
        let pushers = Pushers::of(&kind.name, kinds, map, obstacles);
        Self::pushed(kind, pushers, map, obstacles)
    }

    /// Returns a bot that some others push, if there is a place for it and for a player.
    pub fn pushed(
        kind: &'a BotKind,
        pushers: Pushers,
        map: &'a Map,
        obstacles: &'a Obstacles,
    ) -> Option<Self> {
        let bot = &kind.profile.as_ref()?.value;
        let player = map.player_spawns.first()?.position;
        let starts = map.areas(&kind.name).to_vec();
        let mut groups = map.spawn_groups.iter();
        let group = groups.find(|group| {
            let mut names = group.bots.iter();
            names.any(|name| name.eq_ignore_ascii_case(&kind.name))
        });
        let path = group.and_then(|group| group.path.as_ref());
        (!starts.is_empty()).then(|| Self {
            bot,
            traveler: Traveler {
                character: &bot.character,
                patterns: &bot.patterns,
                pattern_time: bot.pattern_time,
                starts,
                player: [player.x, player.y],
                is_player: false,
                keeps_view: bot.keeps_view,
                map,
                obstacles,
            },
            pushers,
            path: path.map(|path| &path.value).filter(|path| path.speed > 0.0),
        })
    }
}

/// The chance for each thing that a bot decides. They are apart, so that one more decision about something does
/// not change all others.
#[derive(Debug)]
struct Chances {
    /// For the sides.
    sides: Dice,
    /// For ahead and back.
    ahead: Dice,
    /// For up and down, and for jumps.
    height: Dice,
    /// For its patterns.
    patterns: Dice,
    /// For dashes, stops and pushes of itself.
    moves: Dice,
    /// For when it crouches.
    stoops: Dice,
}

/// Whether a bot crouches.
#[derive(Debug, Default)]
struct Stoop {
    /// How many times and pauses are over, if it crouches in turns.
    count: usize,
    /// Whether it crouches now.
    is_down: bool,
    /// Until when that stays.
    until: f64,
}

impl Stoop {
    /// Decides again if it is time for that. A bot that crouches in turns holds the other key first.
    fn step(&mut self, crouching: &Crouching, now: f64, dice: &mut Dice) {
        while now >= self.until {
            let time = match crouching.held {
                Held::ByChance(chance) => {
                    self.is_down = dice.roll() < chance;
                    draw(crouching.interval, dice).max(FRAME)
                }
                Held::InTurns { pause } if self.count % 2 == 1 => {
                    self.is_down = false;
                    draw(pause, dice)
                }
                Held::InTurns { .. } => {
                    self.is_down = self.count % 4 == 2;
                    draw(crouching.interval, dice).max(FRAME)
                }
            };
            self.count += 1;
            self.until += time;
        }
    }
}

impl Chances {
    /// Returns those of the bot with a number.
    fn new(seed: u64) -> Self {
        let mut all = Dice(seed.wrapping_mul(SPREAD));
        let mut next = || Dice(all.roll().to_bits());
        Self {
            sides: next(),
            ahead: next(),
            height: next(),
            patterns: next(),
            moves: next(),
            stoops: next(),
        }
    }
}

/// Something that a bot does again and again.
#[derive(Debug, Clone, Copy)]
struct Clock {
    /// When it is time for it.
    next: f64,
    /// Until when it lasts.
    until: f64,
}

/// A fast move of a bot.
#[derive(Debug, Clone, Copy)]
struct Rush {
    /// Until when it lasts.
    until: f64,
    /// Its speed.
    speed: [f64; 2],
    /// The speed of the bot before it.
    before: [f64; 2],
}

/// Gives a bot the manner of its game for one of its patterns.
pub type Manners<'a, R> = &'a dyn Fn(&Bot, Option<&Pattern>) -> Manner<R>;

/// A bot during one of its lives.
pub struct Actor<'a, R> {
    /// Which bot it is.
    role: &'a Role<'a>,
    /// Its run.
    run: Run<'a>,
    /// Gives it the manner of its game for a pattern.
    manners: Manners<'a, R>,
    /// Its manner now.
    manner: Manner<R>,
    /// How it moves with its pattern.
    movement: Movement,
    /// Its chance.
    chances: Chances,
    /// Where the middle of the player is.
    player: Point,
    /// Whether it waits for the first hit.
    sleeps: bool,
    /// What zones have done to it.
    fate: Fate,
    /// The number of its pattern if they follow each other.
    turn: usize,
    /// The number of the frame.
    frame: usize,
    /// The mean acceleration by the pushes of other bots.
    push: Point,
    /// Whether it has turned away from a floor or a ceiling that is still close.
    is_locked: bool,
    /// When it pushes itself up.
    boosts: Clock,
    /// When it dashes.
    dashes: Clock,
    /// When it stops.
    stops: Clock,
    /// Its dash, if it makes one.
    rush: Option<Rush>,
    /// Whether it crouches.
    stoop: Stoop,
    /// How wide and how high it is, as multiples of what it is at first.
    size: [f64; 2],
    /// Its jetpack with its own times, once it uses one.
    burner: Option<Burner>,
    /// Its way from one end of its distance to the other, if it moves like that.
    crossing: Option<Crossing>,
    /// Other bots that are in its way now.
    crowd: Vec<Outline>,
}

impl<'a, R: Rule> Actor<'a, R> {
    /// Begins the life with a number. The bot may have to wait for the first hit until it moves.
    pub fn new(role: &'a Role<'a>, seed: u64, manners: Manners<'a, R>, can_wait: bool) -> Self {
        let mut run = Run::new(&role.traveler, seed);
        let sleeps = can_wait && role.bot.waits;
        if sleeps {
            run.pattern = None;
        } else if role.bot.patterns_in_order {
            run.pattern = role.traveler.patterns.first().map(|it| &it.value);
        }
        let mut chances = Chances::new(seed);
        let mut first = |time: Option<(Range, bool)>| {
            let wait = time.map(|(pause, waits)| (draw(pause, &mut chances.moves), waits));
            Clock {
                next: wait.map_or(
                    f64::INFINITY,
                    |(wait, waits)| if waits { wait } else { 0.0 },
                ),
                until: 0.0,
            }
        };
        let bot = role.bot;
        let boosts = first(
            bot.boost
                .as_ref()
                .map(|it| (it.value.pause, it.value.waits)),
        );
        let dash = bot.dash.as_ref().map(|it| &it.value);
        let dash = dash.filter(|dash| dash.hits.is_none() && dash.time > 0.0);
        let dashes = first(dash.map(|dash| (dash.pause, dash.waits)));
        let stops = first(
            bot.freeze
                .as_ref()
                .map(|it| (it.value.pause, it.value.waits)),
        );
        let mut actor = Self {
            role,
            manner: manners(bot, run.pattern),
            movement: bot.character.movement.clone(),
            run,
            manners,
            chances,
            player: role.traveler.map.player_spawns[0].position,
            sleeps,
            fate: Fate::default(),
            turn: 0,
            frame: 0,
            push: Point::default(),
            is_locked: false,
            boosts,
            dashes,
            stops,
            rush: None,
            stoop: Stoop::default(),
            size: [1.0; 2],
            burner: None,
            crossing: None,
            crowd: Vec::new(),
        };
        actor.begin(0.0);
        actor.run.settle();
        actor.resize(0.0);
        actor
    }

    /// Returns where the middle of its body is.
    pub fn middle(&self) -> Point {
        self.run.middle()
    }

    /// Returns where the middle of its body is with its size now, and that size: how wide and how high it is, as
    /// multiples of what it is at first. The feet of a bot that crouches on the ground stay where they are.
    pub fn seen(&self) -> (Point, [f64; 2]) {
        let [wide, tall] = self.size;
        let half = self.role.bot.character.hitbox.height / 2.0;
        let stands = self.run.climb.stands;
        let drop = if stands { half * (wide - tall) } else { 0.0 };
        (self.middle() - Point::new(0.0, 0.0, drop), self.size)
    }

    /// Returns the health that it has left.
    pub fn health(&self) -> f64 {
        self.run.health
    }

    /// Tells it where the middle of the player is.
    pub fn face(&mut self, player: Point) {
        self.player = player;
    }

    /// Returns its body if others cannot move through it.
    pub fn blocker(&self) -> Option<Blocker> {
        let bot = self.role.bot;
        let body = || Blocker::new(&bot.character.hitbox, self.middle());
        bot.blocks.then(body)
    }

    /// Tells it about the others that it cannot move through.
    pub fn meet(&mut self, others: impl Iterator<Item = Blocker>) {
        let own = self.blocker();
        let walls = own.map(|own| others.filter_map(move |other| other.wall_for(&own)));
        self.crowd = walls.into_iter().flatten().collect();
        if !self.crowd.is_empty() {
            self.run.body.free = 0.0;
        }
    }

    /// Lets a shot hit it, and tells whether that kills it. The first hit wakes it.
    pub fn hit(&mut self, damage: f64, now: f64) -> bool {
        if self.sleeps {
            self.sleeps = false;
            self.run.pattern = if self.role.bot.patterns_in_order {
                self.role.traveler.patterns.first().map(|it| &it.value)
            } else {
                self.role.traveler.pattern(&mut self.chances.patterns)
            };
            self.begin(now);
        }
        if self.role.bot.character.invincible {
            return false;
        }
        self.run.health -= damage;
        self.run.health <= 0.0
    }

    /// Takes its first directions.
    fn begin(&mut self, now: f64) {
        let Self { run, chances, .. } = self;
        let first = run.pattern.map(|it| it.first).unwrap_or_default();
        let swings = run
            .pattern
            .map_or([None; 3], |it| [it.sideways, it.forward, it.upward]);
        run.until = self
            .role
            .traveler
            .pattern_end(now, run.pattern, &mut chances.patterns);
        run.sides = Own::new(swings[0], first.sideways, &mut chances.sides);
        run.ahead = Own::new(swings[1], first.forward, &mut chances.ahead);
        run.climb.upward = Own::new(swings[2], first.upward, &mut chances.height);
        for own in [&mut run.sides, &mut run.ahead, &mut run.climb.upward] {
            own.rests += now;
            own.until += now;
        }
        if self.sleeps {
            run.until = f64::INFINITY;
        }
        self.adapt(now);
    }

    /// Moves like its pattern wants.
    fn adapt(&mut self, now: f64) {
        self.manner = (self.manners)(self.role.bot, self.run.pattern);
        let reach = self.manner.turns.iter().map(Rule::reach);
        self.run.reach = reach.fold(0.0, f64::max);
        self.run.center = None;
        if matches!(self.manner.height, Height::Lifted(_)) {
            self.movement.jetpack = None;
            self.movement.air_jumps = None;
        }
        self.crossing = self.manner.sweep.map(|sweep| self.crossing(sweep, now));
        self.stoop = Stoop {
            until: now,
            ..Stoop::default()
        };
        self.stoop(now);
    }

    /// Returns its way through its distance from now on, in the direction in which it moves.
    fn crossing(&mut self, (sweep, swing): (Sweep, Swing), now: f64) -> Crossing {
        let dice = Dice(self.chances.ahead.roll().to_bits());
        let mut crossing = Crossing::new(sweep, swing, dice);
        crossing.returns = self.crossing.as_ref().and_then(|before| before.returns);
        crossing.go(now, side_of(&self.run.ahead));
        crossing
    }

    /// Lets it move from one end of its distance to the other, if it does that. A wall may have turned it around.
    fn cross(&mut self, now: f64) {
        let away = self.away();
        let Some(crossing) = &mut self.crossing else {
            return;
        };
        let own = &mut self.run.ahead;
        if own.rests <= now && own.until < f64::INFINITY {
            crossing.go(now, side_of(own));
        }
        let way = distances::Rule::way(crossing, self.frame, now, away);
        own.is_back = match way {
            Way::Level => own.is_back,
            _ => way == Way::Back,
        };
        own.rests = if way == Way::Level {
            f64::INFINITY
        } else {
            now
        };
        own.until = f64::INFINITY;
    }

    /// Returns how far the middle of its body is from that of the player.
    fn away(&self) -> f64 {
        (self.player - self.middle()).length()
    }

    /// Takes the size that it has after a time.
    fn resize(&mut self, now: f64) {
        let wide = self.manner.growth.map_or(1.0, |growth| growth.size(now));
        let crouching = self.run.pattern.and_then(|pattern| pattern.crouching);
        let share = crouching.filter(|_| self.stoop.is_down);
        self.size = [wide, wide * share.map_or(1.0, |crouching| crouching.height)];
    }

    /// Crouches or stands up if it is time for that, and changes its speed.
    fn stoop(&mut self, now: f64) {
        let own = &self.role.bot.character.movement;
        let crouching = self.run.pattern.and_then(|pattern| pattern.crouching);
        let share = crouching.map_or(1.0, |crouching| {
            self.stoop.step(&crouching, now, &mut self.chances.stoops);
            if self.stoop.is_down {
                crouching.speed
            } else {
                1.0
            }
        });
        self.movement.speed = own.speed * share;
    }

    /// Lives for a frame, and tells whether it is dead then.
    pub fn step(&mut self, now: f64) -> bool {
        if let Some(path) = self.role.path {
            self.follow(path, now);
            return false;
        }
        if let Some(approach) = &self.role.bot.approach {
            return self.approach(approach, now);
        }
        self.run.look();
        let is_mortal = self.role.bot.character.health > 0.0;
        let is_dead = self.run.suffer(now, &mut self.fate) && is_mortal;
        self.choose(now);
        self.stoop(now);
        self.cross(now);
        self.turn(now);
        self.rise(now);
        self.go(now);
        self.resize(now + FRAME);
        self.frame += 1;
        is_dead
    }

    /// Follows a closed way.
    fn follow(&mut self, path: &Path, now: f64) {
        let ends = path.points.iter().skip(1).chain(path.points.first());
        let legs: Vec<_> = path.points.iter().copied().zip(ends.copied()).collect();
        let round: f64 = legs.iter().map(|(from, to)| (*to - *from).length()).sum();
        let mut left = (now * path.speed) % round.max(f64::EPSILON);
        let leg = legs.iter().find(|(from, to)| {
            let way = (*to - *from).length();
            let is_here = left <= way;
            left -= if is_here { 0.0 } else { way };
            is_here
        });
        if let Some((from, to)) = leg {
            self.put(*from + (*to - *from).unit() * left);
        }
    }

    /// Flies at the player until it dies.
    fn approach(&mut self, approach: &Approach, now: f64) -> bool {
        let mut left = now;
        let leg = approach.legs.iter().find(|leg| {
            left -= leg.time;
            left < 0.0
        });
        if let Some(leg) = leg {
            let middle = self.middle();
            let way = self.player - middle;
            self.put(middle + way.unit() * (leg.speed * FRAME));
        }
        leg.is_none()
    }

    /// Puts it somewhere.
    fn put(&mut self, place: Point) {
        self.run.body.place = [place.x, place.y];
        self.run.base = place.z;
        self.run.climb.height = 0.0;
    }

    /// Takes another pattern when it is time for that.
    fn choose(&mut self, now: f64) {
        if now < self.run.until {
            return;
        }
        let Self { run, chances, .. } = self;
        let traveler = &self.role.traveler;
        run.pattern = if self.role.bot.patterns_in_order {
            self.turn = (self.turn + 1) % traveler.patterns.len().max(1);
            traveler.patterns.get(self.turn).map(|it| &it.value)
        } else {
            traveler.pattern(&mut chances.patterns)
        };
        let pattern = run.pattern;
        run.until = traveler.pattern_end(now, pattern, &mut chances.patterns);
        run.sides.swing = pattern.and_then(|it| it.sideways);
        run.ahead.swing = pattern.and_then(|it| it.forward);
        if pattern.is_some_and(|it| it.turns) {
            let both = [
                (&mut run.sides, &mut chances.sides),
                (&mut run.ahead, &mut chances.ahead),
            ];
            for (own, dice) in both {
                let is_back = dice.roll() < 0.5;
                own.go(now, is_back, false, dice);
            }
        }
        self.adapt(now);
    }

    /// Returns its directions ahead and to the right.
    fn front(&self) -> [[f64; 2]; 2] {
        let player = [self.player.x, self.player.y];
        let place = self.run.body.place;
        self.run.view.unwrap_or_else(|| directions(player, place))
    }

    /// Turns around by its own times and at walls.
    fn turn(&mut self, now: f64) {
        let front = self.front();
        let Run {
            sides,
            ahead,
            body,
            climb,
            near,
            pattern,
            heights,
            ..
        } = &mut self.run;
        let chances = &mut self.chances;
        let [at_sides, at_ends] = &mut self.manner.turns;
        let slope = pattern.and_then(|it| it.slope);
        let is_stopped = slope.is_some() && climb.is_stopped(*heights, now);
        let is_upright = slope.is_some() && sides.swing.is_none() && ahead.swing.is_none();
        end_time(sides, at_sides, now, &mut chances.sides);
        end_time(ahead, at_ends, now, &mut chances.ahead);
        let near: Vec<&Outline> = near.iter().collect();
        let away = leads_away(body, [sides, ahead], front);
        let away = if is_stopped { Some(-1.0) } else { away };
        let speed = body.speed[0].hypot(body.speed[1]).hypot(climb.speed);
        let view = |own: &Own, right, leads_away| View {
            now,
            side: Side::of(own),
            speed,
            leads_away,
            body,
            right,
            radius: self.role.bot.character.hitbox.radius,
            near: &near,
        };
        if sides.swing.is_some() {
            obey(
                sides,
                at_sides,
                &view(sides, front[1], away),
                &mut chances.sides,
            );
        }
        if ahead.swing.is_some() {
            let back = front[0].map(|part| -part);
            obey(ahead, at_ends, &view(ahead, back, None), &mut chances.ahead);
        }
        if is_upright {
            end_time(&mut climb.upward, at_sides, now, &mut chances.sides);
            let seen = view(&climb.upward, front[1], away);
            obey(&mut climb.upward, at_sides, &seen, &mut chances.sides);
        } else if let Some(half) = slope {
            let level = if sides.swing.is_some() { sides } else { ahead };
            climb.upward.join(level, half);
        }
    }

    /// Moves up or down.
    fn rise(&mut self, now: f64) {
        self.boost(now);
        if self.frame.is_multiple_of(PUSH) && !self.role.pushers.is_empty() {
            let radius = self.role.bot.character.hitbox.radius;
            let place = self.middle();
            self.push = self.role.pushers.push(place, radius, R::IS_PUSHED);
        }
        match (self.manner.height, self.movement.flight) {
            (Height::Turned(looks), Some(flight)) => return self.fly(looks, flight, now),
            (Height::Kept, Some(_)) => {
                let climb = &mut self.run.climb;
                climb.height += climb.speed * FRAME;
                return;
            }
            _ => {}
        }
        let mut jumps = self.run.pattern.and_then(|it| it.jumps);
        if let Height::Lifted(jet) = self.manner.height
            && self.run.pattern.is_some()
        {
            self.burn(&jet, now);
            jumps = jumps.filter(|_| jet.jump.is_none());
        }
        let run = &mut self.run;
        let lift = (!self.role.pushers.is_empty()).then_some(self.push.z);
        let fall = run.climb.speed - self.movement.gravity * GRAVITY * FRAME;
        run.climb.step(
            &self.movement,
            jumps,
            lift,
            run.heights,
            now,
            &mut self.chances.height,
        );
        run.slip(fall);
    }

    /// Lets its jetpack change its speed.
    fn burn(&mut self, jet: &Jet, now: f64) {
        let Run { climb, heights, .. } = &mut self.run;
        let dice = &mut self.chances.height;
        let burner = self
            .burner
            .get_or_insert_with(|| Burner::new(jet, now, dice));
        let room = [climb.height - heights[0], heights[1] - climb.height];
        let speed = burner.step(jet, room, climb.speed, now, dice);
        climb.lift(&self.movement, speed);
    }

    /// Pushes itself up when it is time for that.
    fn boost(&mut self, now: f64) {
        let Some(boost) = self.role.bot.boost.as_ref().map(|boost| boost.value) else {
            return;
        };
        let front = self.front();
        let along = boost
            .along
            .map(|it| (self.heading(it.heading, front, now), it.speed));
        let run = &mut self.run;
        if !run.climb.stands {
            self.boosts.until = f64::INFINITY;
        } else if self.boosts.until == f64::INFINITY {
            self.boosts.until = now + draw(boost.delay, &mut self.chances.moves);
        }
        let is_ready = boost.in_air || (run.climb.stands && now >= self.boosts.until);
        if now >= self.boosts.next && is_ready {
            self.boosts.next = now + draw(boost.pause, &mut self.chances.moves).max(FRAME);
            run.climb.speed = boost.speed;
            run.climb.stands = false;
            if let Some((way, speed)) = along {
                run.body.speed = moved(run.body.speed, way, speed);
            }
        }
    }

    /// Flies up and down through everything, and turns away from a floor and a ceiling that are close.
    fn fly(&mut self, looks: Looks, flight: Flight, now: f64) {
        let Run {
            climb,
            heights: [low, high],
            ..
        } = &mut self.run;
        let dice = &mut self.chances.height;
        let own = &mut climb.upward;
        let Some(swing) = own.swing else {
            return;
        };
        let floor = climb.height - *low < looks.ranges[0];
        let ceiling = *high - climb.height < looks.ranges[1];
        let is_close = floor || ceiling;
        if self.is_locked && !is_close {
            self.is_locked = false;
            own.until = now + draw(time_of(&swing, own.is_back), dice);
        } else if !self.is_locked && is_close {
            self.is_locked = true;
            own.is_back = if own.is_back { !floor } else { ceiling };
            own.until = f64::INFINITY;
            own.rests = now;
        }
        own.pass(now, dice);
        let way = own.way(now);
        let most = if way > 0.0 {
            flight.up_speed
        } else {
            flight.down_speed
        };
        let goal = way * most;
        let speed = climb.speed;
        let is_braking = speed * (speed - goal) > 0.0;
        let gain = match (is_braking, speed > 0.0, way > 0.0) {
            (true, false, _) => looks.braking[0],
            (true, true, _) => looks.braking[1],
            (false, _, true) => flight.up_acceleration,
            (false, _, false) => flight.down_acceleration,
        };
        let step = gain.abs() * FRAME;
        climb.speed += (goal - speed).clamp(-step, step);
        climb.height += climb.speed * FRAME;
    }

    /// Returns the direction of a dash or a push.
    fn heading(&self, heading: Heading, [front, right]: [[f64; 2]; 2], now: f64) -> [f64; 2] {
        let opposite = |way: [f64; 2]| way.map(|part| -part);
        match heading {
            Heading::Moving => {
                let [ahead, aside] = self.keys(now);
                let way = moved(front.map(|part| part * ahead), right, aside);
                let length = way[0].hypot(way[1]);
                if length > 0.0 {
                    way.map(|part| part / length)
                } else {
                    front
                }
            }
            Heading::Ahead => front,
            Heading::Back => opposite(front),
            Heading::Left => opposite(right),
            Heading::Right => right,
        }
    }

    /// Returns where its keys lead: ahead and to the right.
    fn keys(&self, now: f64) -> [f64; 2] {
        if now < self.stops.until {
            return [0.0; 2];
        }
        let run = &self.run;
        let far = self.away();
        let kept = run.pattern.and_then(|it| it.distance);
        let ahead = match kept.filter(|_| self.crossing.is_none()) {
            Some(kept) if far > kept.max => 1.0,
            Some(kept) if far < kept.min => -1.0,
            _ => run.ahead.way(now),
        };
        [ahead, -run.sides.way(now)]
    }

    /// Moves level.
    fn go(&mut self, now: f64) {
        self.stop(now);
        self.dash(now);
        let (keys, front) = (self.keys(now), self.front());
        let run = &mut self.run;
        let near: Vec<&Outline> = run.near.iter().chain(&self.crowd).collect();
        let walls = Walls {
            near: &near,
            radius: self.role.bot.character.hitbox.radius,
            reach: run.reach,
        };
        let body = &mut run.body;
        if self.rush.is_some() || (self.movement.keeps_direction && !run.climb.stands) {
            body.slide(walls);
            return;
        }
        body.push([self.push.x, self.push.y]);
        body.go(&self.movement, keys, front, run.climb.stands, walls);
    }

    /// Stops moving by itself for a while when it is time for that.
    fn stop(&mut self, now: f64) {
        let freeze = self.role.bot.freeze.as_ref().map(|freeze| freeze.value);
        if let Some(freeze) = freeze.filter(|_| now >= self.stops.next) {
            let dice = &mut self.chances.moves;
            self.stops.until = now + draw(freeze.time, dice);
            self.stops.next = now + draw(freeze.pause, dice).max(FRAME);
        }
    }

    /// Begins and ends its dashes.
    fn dash(&mut self, now: f64) {
        if let Some(rush) = self.rush.filter(|rush| now >= rush.until) {
            self.run.body.speed = rush.before;
            self.rush = None;
        }
        let dash = self.role.bot.dash.as_ref().map(|dash| dash.value);
        if let Some(dash) = dash.filter(|_| now >= self.dashes.next) {
            self.dashes.next = now + draw(dash.pause, &mut self.chances.moves).max(dash.time);
            let way = self.heading(dash.heading, self.front(), now);
            let speed = way.map(|part| part * dash.way / dash.time);
            self.rush = Some(Rush {
                until: now + dash.time,
                speed,
                before: self.run.body.speed,
            });
        }
        if let Some(rush) = self.rush {
            self.run.body.speed = rush.speed;
        }
    }
}

/// Returns where a movement ahead and back leads.
fn side_of(own: &Own) -> Way {
    if own.is_back { Way::Back } else { Way::Ahead }
}

/// Tests for bots in their rooms.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Sourced;
    use crate::model::profiles::{Boost, Dash, Freeze, Half, Jumps, Leg, Start, Swing, WallTurn};
    use crate::model::solid::{Shape, Solid, Surface};
    use crate::model::space::Rotation;
    use crate::walls::Turning;
    use crate::zones::growth::End;
    use crate::zones::tests::{map, runner};

    /// Lets a bot live for some seconds in a map, and returns where it is after each frame, until it dies.
    fn live(bot: Bot, map: &Map, height: Height, time: f64) -> Vec<Point> {
        watch(bot, map, (height, None), time, |actor| actor.middle())
    }

    /// Lets a bot live for some seconds in a map with its height and growth, and returns what is to see of it after
    /// each frame, until it dies.
    fn watch<T>(
        bot: Bot,
        map: &Map,
        (height, growth): (Height, Option<Growth>),
        time: f64,
        look: impl Fn(&Actor<Turning>) -> T,
    ) -> Vec<T> {
        let kind = BotKind {
            name: "Bot".to_owned(),
            weight: 1.0,
            profile: Some(Sourced::unsourced(bot)),
        };
        let obstacles = Obstacles::of(&map);
        let kinds = std::slice::from_ref(&kind);
        let role = Role::new(&kind, kinds, map, &obstacles).expect("there is a place for it");
        let manners = |bot: &Bot, pattern: Option<&Pattern>| Manner {
            turns: Turning::pair(
                pattern.and_then(|it| it.walls),
                bot.character.movement.speed,
            ),
            height,
            sweep: None,
            growth,
        };
        let mut actor = Actor::new(&role, 1, &manners, true);
        let mut places = Vec::new();
        for frame in 0..(time / FRAME).round() as usize {
            if actor.step(frame as f64 * FRAME) {
                break;
            }
            places.push(look(&actor));
        }
        places
    }

    /// Returns a bot that flies down for 100 s, then up.
    fn flier() -> Bot {
        let mut bot = runner();
        let time = Range::new(100.0, 100.0);
        let pattern = &mut bot.patterns[0].value;
        pattern.upward = pattern.forward.take().map(|_| Swing {
            there: time,
            back: time,
            ..Swing::default()
        });
        pattern.first.upward = pattern.first.forward.take();
        bot.character.movement.flight = Some(Flight {
            up_speed: 500.0,
            down_speed: 500.0,
            up_acceleration: 5000.0,
            down_acceleration: 5000.0,
        });
        bot
    }

    /// Returns the longest time in seconds that a bot stays at one of the side walls of its room. It turns around when it
    /// is slower than 95% of its speed of 1000 cm/s, and jumps with a speed under a gravity. The player is so far away
    /// that it meets the walls head-on.
    fn longest_ride(jump_speed: f64, gravity: f64) -> f64 {
        let mut bot = runner();
        bot.character.hitbox.radius = 50.0;
        let movement = &mut bot.character.movement;
        movement.speed = 1000.0;
        movement.acceleration = 15000.0;
        movement.jump_speed = jump_speed;
        movement.gravity = gravity;
        movement.air_control = 1.0;
        movement.keeps_jumping = true;
        let pattern = &mut bot.patterns[0].value;
        let always = Range::new(1000.0, 1000.0);
        pattern.sideways = pattern.forward.take().map(|_| Swing {
            there: always,
            back: always,
            ..Swing::default()
        });
        pattern.first.sideways = pattern.first.forward.take();
        pattern.walls = Some(WallTurn {
            delay: Range::new(0.01, 0.02),
            speed: Some(0.95),
            gap: 0.0,
            ahead: false,
        });
        pattern.jumps = Some(Jumps {
            held: Held::ByChance(1.0),
            interval: Range::new(0.3, 0.7),
        });
        let mut room = map(&[]);
        room.player_spawns[0].position.x = -100_000.0;
        room.solids.extend([-1000.0, 1000.0].map(|side| Solid {
            shape: Shape::Box,
            position: Point::new(0.0, side, 0.0),
            rotation: Rotation::default(),
            size: Point::new(20000.0, 100.0, 20000.0),
            surface: Surface::Wall,
        }));
        let places = live(bot, &room, Height::default(), 60.0);
        let ends = places.iter().map(|place| place.y.abs());
        let end = ends.clone().fold(0.0, f64::max);
        let mut rides = vec![0_usize];
        for place in ends {
            if end - place < 3.0 {
                *rides.last_mut().expect("there is one") += 1;
            } else {
                rides.push(0);
            }
        }
        rides.into_iter().max().unwrap_or_default() as f64 * FRAME
    }

    /// The speed up or down counts for whether a bot is blocked. So a bot like the one of Pasu Track Extrasmooth TE rides
    /// along a wall while its jump is faster than that share of its speed, and one with a slower jump never does.
    #[test]
    fn fast_jumps_ride_walls() {
        let ride = longest_ride(1200.0, 0.35);
        assert!((0.3..0.85).contains(&ride), "{ride}");
        let ride = longest_ride(900.0, 0.197);
        assert!(ride < 0.12, "{ride}");
    }

    /// A bot moves with its speed to the player, and comes back after its time.
    #[test]
    fn bots_move_by_their_times() {
        let mut bot = runner();
        bot.character.movement.speed = 200.0;
        let places = live(bot, &map(&[]), Height::Stopped, 20.0);
        let after = |time: f64| places[(time / FRAME).round() as usize - 1].x;
        assert!((after(5.0) - 1000.0).abs() < 20.0, "{}", after(5.0));
        assert!((after(10.0) - 2000.0).abs() < 20.0, "{}", after(10.0));
        assert!((after(15.0) - 1000.0).abs() < 40.0, "{}", after(15.0));
    }

    /// A bot that crouches in turns has its own speed first and then the other one, after each time.
    #[test]
    fn crouching_bots_change_their_speed() {
        let mut bot = runner();
        bot.character.movement.speed = 200.0;
        bot.character.movement.braking_friction = 1.0;
        bot.character.movement.gravity = 1.0;
        bot.patterns[0].value.crouching = Some(Crouching {
            interval: Range::new(1.0, 1.0),
            held: Held::InTurns {
                pause: Range::default(),
            },
            speed: 2.0,
            height: 1.0,
        });
        let places = live(bot, &map(&[]), Height::Stopped, 4.0);
        let at = |time: f64| places[((time / FRAME).round() as usize).max(1) - 1].x;
        let ways = [0.0, 1.0, 2.0, 3.0].map(|time| at(time + 1.0) - at(time));
        for (way, expected) in ways.into_iter().zip([200.0, 400.0, 200.0, 400.0]) {
            assert!((way - expected).abs() < 15.0, "{ways:?}");
        }
    }

    /// A bot that crouches on the ground gets lower with its feet in place, and one that grows does so around its
    /// middle.
    #[test]
    fn bots_change_their_size() {
        let mut bot = runner();
        bot.character.movement.gravity = 1.0;
        let grown = Growth {
            sizes: [2.0, 3.0, 3.0],
            times: [1.0, 100.0, 1.0],
            end: End::Stays,
        };
        let manner = (Height::Stopped, Some(grown));
        let look = |bot: &Bot| watch(bot.clone(), &map(&[]), manner, 2.0, |actor| actor.seen());
        let sizes = look(&bot);
        let (middle, size) = sizes[(0.5 / FRAME) as usize];
        assert!(
            (size[0] - 2.5).abs() < 0.03 && size[0] == size[1],
            "{size:?}"
        );
        assert!((middle.z - 50.0).abs() < 1.0, "{middle:?}");
        bot.patterns[0].value.crouching = Some(Crouching {
            interval: Range::new(9.0, 9.0),
            held: Held::ByChance(1.0),
            speed: 1.0,
            height: 0.5,
        });
        let sizes = watch(bot, &map(&[]), (Height::Stopped, None), 2.0, |actor| {
            actor.seen()
        });
        let (middle, size) = sizes[60];
        assert_eq!(size, [1.0, 0.5]);
        assert!((middle.z - 25.0).abs() < 1.0, "{middle:?}");
    }

    /// A floor stops a flying bot in one game, and turns it around in the other one.
    #[test]
    fn floors_stop_or_turn_flying_bots() {
        let mut room = map(&[]);
        room.spawn_groups[0].areas[0].position.z = 1000.0;
        let lowest = |places: &[Point]| places.iter().map(|it| it.z).fold(f64::INFINITY, f64::min);
        let mut bots = [flier(), flier()];
        for bot in &mut bots {
            let first = &mut bot.patterns[0].value.first.upward;
            first.as_mut().expect("it has one").half = Half::Back;
        }
        let [stopped, turned] = bots;
        let stopped = live(stopped, &room, Height::Stopped, 6.0);
        let end = stopped.last().expect("it lives").z;
        assert!((end - 50.0).abs() < 5.0, "{end}");
        let looks = Looks {
            ranges: [200.0, 200.0],
            braking: [5000.0, 5000.0],
        };
        let turned = live(turned, &room, Height::Turned(looks), 6.0);
        let low = lowest(&turned);
        assert!((200.0..260.0).contains(&low), "{low}");
        assert!(turned.last().expect("it lives").z > low + 500.0);
    }

    /// Returns the room with a slope of some degrees that begins 1000 cm before the bot, and a bot that runs there.
    fn hill(angle: f64) -> (Bot, Map) {
        let mut room = map(&[]);
        let mut slope = room.solids[0].clone();
        slope.rotation = Rotation::from_degrees(0.0, angle, 0.0);
        let (sin, cos) = angle.to_radians().sin_cos();
        slope.position = Point::new(1000.0 + 50.0 * sin, 0.0, -50.0 * cos);
        room.solids.push(slope);
        room.player_spawns[0].position = Point::new(4000.0, 0.0, 50.0);
        let mut bot = runner();
        let movement = &mut bot.character.movement;
        movement.speed = 500.0;
        movement.gravity = 1.0;
        movement.step_height = 45.0;
        movement.steepest_slope = 44.765;
        (bot, room)
    }

    /// Bots walk up slopes until an angle, and none that are steeper.
    #[test]
    fn bots_walk_up_some_slopes() {
        for (angle, climbs) in [(40.0, true), (50.0, false)] {
            let (bot, room) = hill(angle);
            let places = live(bot, &room, Height::Stopped, 4.0);
            let highest = places.iter().map(|it| it.z).fold(0.0, f64::max);
            assert_eq!(highest > 400.0, climbs, "{angle}: {highest}");
            assert!(climbs || highest < 120.0, "{highest}");
        }
    }

    /// A bot that lands on a steep slope slides down faster and faster.
    #[test]
    fn bots_slide_down_steep_slopes() {
        let (mut bot, mut room) = hill(60.0);
        room.spawn_groups[0].areas[0].position = Point::new(1500.0, 0.0, 950.0);
        bot.patterns.clear();
        let places = live(bot, &room, Height::Stopped, 3.0);
        let end = places.last().expect("it lives");
        assert!((end.z - 50.0).abs() < 5.0 && end.x < 1000.0, "{end:?}");
        let after = |time: f64| places[(time / FRAME) as usize].x;
        let ways = [0.3, 0.6].map(|time| after(time) - after(time + 0.3));
        assert!(ways[1] > 1.2 * ways[0] && ways[0] > 5.0, "{ways:?}");
    }

    /// A bot that flies down along a slope turns around as a whole at the floor, and also without a level part.
    #[test]
    fn floors_turn_bots_on_a_slope() {
        let mut room = map(&[]);
        room.spawn_groups[0].areas[0].position.z = 1000.0;
        for is_level in [false, true] {
            let mut bot = flier();
            let pattern = &mut bot.patterns[0].value;
            let first = pattern.first.upward.as_mut().expect("it has one");
            first.half = Half::Back;
            pattern.slope = Some(Half::Back);
            pattern.walls = Some(WallTurn {
                delay: Range::default(),
                speed: None,
                gap: 0.0,
                ahead: false,
            });
            if is_level {
                pattern.sideways = pattern.upward;
                pattern.first.sideways = Some(Start {
                    half: Half::There,
                    returns: true,
                });
            }
            let places = live(bot, &room, Height::Stopped, 3.0);
            let side = |place: &Point| place.y.abs();
            let far = places.iter().map(side).fold(0.0, f64::max);
            let end = places.last().expect("it lives");
            assert!(end.z > 400.0, "{is_level}: {end:?}");
            assert_eq!(far > 500.0, is_level, "{far}");
            assert!(!is_level || side(end) < far - 300.0, "{far} {end:?}");
        }
    }

    /// A flying bot without times brakes in one game and keeps its speed in the other one.
    #[test]
    fn thrown_bots_brake_or_go_on() {
        let up = Point::new(0.0, 0.0, 1.0);
        let launch = crate::model::map::Effect::Launch(crate::model::map::Launch {
            way: up,
            speed: Range::new(500.0, 500.0),
        });
        let room = map(&[(Point::new(0.0, 0.0, 50.0), launch)]);
        let mut bot = flier();
        bot.patterns.clear();
        let end = |height| {
            live(bot.clone(), &room, height, 2.0)
                .last()
                .expect("it lives")
                .z
        };
        assert!(
            (end(Height::Kept) - 1050.0).abs() < 20.0,
            "{}",
            end(Height::Kept)
        );
        assert!(end(Height::Stopped) < 100.0, "{}", end(Height::Stopped));
    }

    /// A jetpack that starts close to the floor holds a bot above it, which falls without one.
    #[test]
    fn jetpacks_hold_bots_above_the_floor() {
        let mut room = map(&[]);
        room.spawn_groups[0].areas[0].position.z = 1000.0;
        let mut bot = runner();
        bot.character.movement.gravity = 1.0;
        let never = Range::new(100.0, 100.0);
        let jet = Jet {
            interval: never,
            duration: Range::new(0.5, 0.5),
            starts: 1.0,
            stops: 1.0,
            force: Range::new(6000.0, 6000.0),
            ramp: 0.0,
            speed: 1000.0,
            braking: 0.0,
            clearances: [600.0, 0.0],
            jump: None,
        };
        let lowest = |height| {
            let places = live(bot.clone(), &room, height, 6.0);
            places.iter().map(|it| it.z).fold(f64::INFINITY, f64::min)
        };
        assert!((lowest(Height::Stopped) - 50.0).abs() < 1.0);
        assert!(lowest(Height::Lifted(jet)) > 400.0);
    }

    /// A bot that appears partly in the floor or in a ceiling gets out of it and stays in the room.
    #[test]
    fn bots_get_out_of_floors_and_ceilings() {
        for height in [40.0, 60.0] {
            let mut room = map(&[]);
            let mut roof = room.solids[0].clone();
            roof.position.z = 155.0;
            room.solids.push(roof);
            room.spawn_groups[0].areas[0].position.z = height;
            let mut bot = runner();
            bot.patterns.clear();
            let end = *live(bot, &room, Height::Stopped, 0.5)
                .last()
                .expect("it lives");
            assert!(end.x.hypot(end.y) < 1.0, "{end:?}");
            assert!((50.0..=55.0).contains(&end.z), "{end:?}");
        }
    }

    /// A bot on a path comes back to its start after a round.
    #[test]
    fn paths_are_closed() {
        let mut room = map(&[]);
        let corners = [[0.0, 0.0], [300.0, 0.0], [300.0, 400.0]];
        room.spawn_groups[0].path = Some(Sourced::unsourced(Path {
            points: corners.map(|[x, y]| Point::new(x, y, 100.0)).to_vec(),
            speed: 600.0,
        }));
        let places = live(runner(), &room, Height::Stopped, 3.0);
        let after = |time: f64| places[(time / FRAME).round() as usize];
        assert!((after(0.5) - Point::new(300.0, 0.0, 100.0)).length() < 1.0);
        assert!((after(2.0) - Point::new(0.0, 0.0, 100.0)).length() < 1.0);
    }

    /// A bot that flies at the player dies at the end of its last leg.
    #[test]
    fn approaches_end() {
        let mut bot = runner();
        bot.approach = Some(Approach {
            start: 0.0,
            legs: vec![
                Leg {
                    time: 1.0,
                    speed: 300.0,
                },
                Leg {
                    time: 0.5,
                    speed: 600.0,
                },
            ],
        });
        let places = live(bot, &map(&[]), Height::Stopped, 5.0);
        assert!((places.len() as f64 * FRAME - 1.5).abs() < 0.05);
        let end = places.last().expect("it lives").x;
        assert!((end - 600.0).abs() < 20.0, "{end}");
    }

    /// A dash leads a bot as far as it says, a stop holds it, and a push lifts it.
    #[test]
    fn bots_dash_stop_and_rise() {
        let often = Range::new(100.0, 100.0);
        let mut calm = runner();
        calm.patterns.clear();
        let mut dashes = calm.clone();
        dashes.dash = Some(Sourced::unsourced(Dash {
            heading: Heading::Ahead,
            way: 500.0,
            time: 0.25,
            pause: often,
            waits: false,
            hits: None,
        }));
        let end = |bot| {
            *live(bot, &map(&[]), Height::Stopped, 1.0)
                .last()
                .expect("it lives")
        };
        assert!((end(dashes).x - 500.0).abs() < 20.0);
        let mut stops = runner();
        stops.freeze = Some(Sourced::unsourced(Freeze {
            time: Range::new(0.5, 0.5),
            pause: often,
            waits: false,
        }));
        assert!((end(runner()).x - end(stops).x - 500.0).abs() < 20.0);
        let mut boosts = calm;
        boosts.character.movement.gravity = 1.0;
        boosts.boost = Some(Sourced::unsourced(Boost {
            speed: 600.0,
            along: None,
            in_air: true,
            health: 0.0,
            pause: often,
            delay: Range::default(),
            waits: false,
        }));
        let places = live(boosts, &map(&[]), Height::Stopped, 1.0);
        let top = places.iter().map(|it| it.z).fold(0.0, f64::max);
        assert!(top > 150.0, "{top}");
    }

    /// Returns how far from the player a bot is in each frame of 20 s that sweeps through its distance.
    fn sweeping(chance: f64) -> Vec<f64> {
        let mut bot = runner();
        let movement = &mut bot.character.movement;
        (movement.gravity, movement.braking_friction) = (1.0, 10.0);
        let ends = Range::new(1500.0, 2000.0);
        let pattern = &mut bot.patterns[0].value;
        pattern.distance = Some(ends);
        let sweep = Sweep {
            ends,
            chance,
            pause: Range::new(1.0, 1.0),
        };
        let sweep = pattern.forward.map(|swing| (sweep, swing));
        let kind = BotKind {
            name: "Bot".to_owned(),
            weight: 1.0,
            profile: Some(Sourced::unsourced(bot)),
        };
        let map = map(&[]);
        let obstacles = Obstacles::of(&map);
        let role = Role::new(&kind, &[], &map, &obstacles).expect("there is a place for it");
        let manners = |_: &Bot, _: Option<&Pattern>| Manner {
            growth: None,
            turns: Turning::pair(None, 1000.0),
            height: Height::Stopped,
            sweep,
        };
        let mut actor = Actor::new(&role, 1, &manners, false);
        let frames = 0..(20.0 / FRAME) as usize;
        let away = frames.map(|frame| {
            actor.step(frame as f64 * FRAME);
            actor.away()
        });
        away.collect()
    }

    /// A bot that sweeps moves from one end of its distance to the other, although its own times are much longer.
    /// It may pause before it turns around.
    #[test]
    fn bots_sweep_through_their_distance() {
        let is_still = |away: &[f64]| (away[0] - away[1]).abs() < 0.1;
        let [free, paused] = [0.0, 1.0].map(sweeping);
        for away in [&free, &paused] {
            let after = &away[(2.0 / FRAME) as usize..];
            let nearest = after.iter().copied().fold(f64::INFINITY, f64::min);
            let farthest = after.iter().copied().fold(0.0, f64::max);
            assert!((1350.0..1500.0).contains(&nearest), "{nearest}");
            assert!((2000.0..2150.0).contains(&farthest), "{farthest}");
        }
        let still = |away: &[f64]| away.windows(2).filter(|pair| is_still(pair)).count();
        assert!(still(&free) < 60, "{}", still(&free));
        assert!(still(&paused) as f64 * FRAME > 8.0, "{}", still(&paused));
    }
}
