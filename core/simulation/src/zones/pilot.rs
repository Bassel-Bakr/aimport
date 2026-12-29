//! Bots that press their keys by rules in files, as the controllers of their game do (docs/logic.md, docs/porting-followup.md,
//! C-107).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

pub mod habits;
pub mod track;

use crate::SIMULATION;
use geometry::maths::Maths;
use geometry::space::Point;
use habits::{Habits, Next, Other, Repertoire};
use logic::{Ledger, Memory, Program, Rule};
use physics::heights::dice::Dice;
use serde::Deserialize;
use std::collections::VecDeque;
use std::sync::Arc;
use track::{Deck, Hold, Moved, Step, Track};

/// What the rules can tell the simulation, in the order of the names in [`TELLS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tell {
    /// The bot takes its next habit.
    Next,
    /// It takes one by which it does not answer the keys of its target.
    NextStrafe,
    /// It takes the same habit again.
    Renew,
    /// It presses its keys, which it does not do in each frame.
    Steer,
    /// It remembers the next waypoint.
    Coming,
    /// It goes to the waypoint that it remembers.
    Head,
    /// It goes to the first waypoint of its path, and still remembers the one for which it waits.
    First,
    /// It goes to no waypoint any more.
    Leave,
    /// It goes to where it appeared.
    Home,
    /// It forgets its path.
    Forget,
    /// It dies.
    Kill,
    /// It aims anew, because it moves in another direction.
    Aim,
    /// It presses its key for crouching, or lets go of it.
    CrouchKey,
    /// It presses its key for jumping, or lets go of it.
    JumpKey,
}

/// The names of what the rules can tell.
const TELLS: [&str; 14] = [
    "next",
    "next_strafe",
    "renew",
    "steer",
    "coming",
    "head",
    "first",
    "leave",
    "home",
    "forget",
    "kill",
    "aim",
    "crouch_key",
    "jump_key",
];

/// The names of what a bot knows in each frame, in the order of [`Sense::values`].
const SENSES: [&str; 15] = [
    "is_alive",
    "stands",
    "speed.square",
    "own_speed",
    "width",
    "jets",
    "climbs_by_key",
    "cannot_turn",
    "has_target",
    "away",
    "their_key",
    "sees",
    "frame",
    "is_lost",
    "is_found",
];

/// The names of what it knows about its waypoint.
const POINTS: [&str; 11] = [
    "has_point",
    "point.away",
    "point.level",
    "point.free",
    "point.yaw",
    "point.pitch",
    "point.rise",
    "point.turn",
    "point.wait.min",
    "point.wait.max",
    "path.count",
];

/// The rules by which bots of a game press their keys, and the names in them that the simulation uses.
#[derive(Debug, Deserialize)]
#[serde(try_from = "Program")]
pub struct Steering {
    /// All rules.
    program: Program,
    /// What begins the life of a new controller, what happens when it gets other habits, and what then begins its keys.
    begins: [Rule; 3],
    /// What happens in each frame.
    frame: Rule,
    /// What happens when it dies, and what begins its keys anew then.
    dies: [Rule; 2],
    /// What happens when it gets the path of a place, when it appears there, when it has also begun the time until it tries its abilities, and after its
    /// habit has begun anew.
    appears: [Rule; 4],
    /// What answers a key of its target, and what learns the one that its target holds.
    answers: [Rule; 2],
    /// What takes the next habit, also after the recording with which it appeared.
    next: [Rule; 2],
    /// What a new habit does, what begins the times of the last one anew, and what turns it after it answered the keys of its target.
    applies: [Rule; 3],
    /// What a hit, something in its way and a shot of its target do.
    hears: [Rule; 3],
    /// Where the places are that these rules need: the damage, how much the keys ahead and to the right lead away from what is in the
    /// way, and the time between two shots.
    events: [usize; 4],
    /// Where the things are that it knows.
    senses: [usize; SENSES.len()],
    /// Where the things are that it knows about its waypoint.
    points: [usize; POINTS.len()],
    /// Where it says whether its path leads back to its start.
    loops: usize,
    /// Where it says whether the recording with which it appeared still plays.
    plays_first: usize,
    /// Where it says whether a recording moves the bot, and whether one turns it.
    plays: [usize; 2],
    /// Where it says whether a new habit comes whatever else is so, whether it is another one, and whether there is one.
    changes: [usize; 3],
    /// Where the keys are: ahead, to the right, for jumping and for crouching.
    keys: [usize; 4],
    /// Where the bot looks: the angle to the right of the x axis, and up.
    view: [usize; 2],
    /// Where it says whether it turns to its waypoint, and whether it aims.
    turns: [usize; 2],
    /// Where it says whether it still has to turn after it answered the keys of its target.
    must_swap: usize,
    /// Where the number of its waypoint is.
    index: usize,
    /// Where it says how it follows waypoints, or 0 if it follows its target instead.
    logic: usize,
    /// Where it says whether the bot waits until something hurts it, and whether that has happened.
    waits: [usize; 2],
    /// The numbers of what the rules tell.
    tells: [usize; TELLS.len()],
}

/// Returns the places with some names.
pub fn places<const N: usize>(program: &Program, names: [&str; N]) -> Result<[usize; N], String> {
    let mut places = [0; N];
    for (place, name) in places.iter_mut().zip(names) {
        *place = program.place(name)?;
    }
    Ok(places)
}

impl TryFrom<Program> for Steering {
    type Error = String;

    /// Finds the names that the simulation uses.
    fn try_from(program: Program) -> Result<Self, String> {
        let rule = |name: &str| program.rule(name);
        let mut tells = [0; TELLS.len()];
        for (tell, name) in tells.iter_mut().zip(TELLS) {
            *tell = program.tell(name)?;
        }
        Ok(Self {
            begins: [rule("begin")?, rule("load")?, rule("load_keys")?],
            frame: rule("frame")?,
            dies: [rule("die")?, rule("start_keys")?],
            appears: [
                rule("take_path")?,
                rule("appear")?,
                rule("again")?,
                rule("settle")?,
            ],
            answers: [rule("answer_keys")?, rule("learn")?],
            next: [rule("next")?, rule("after_first")?],
            applies: [rule("apply")?, rule("start_clocks")?, rule("follow_keys")?],
            hears: [rule("hit")?, rule("collide")?, rule("hear_shot")?],
            events: places(&program, ["damage", "wall.ahead", "wall.aside", "shot.gap"])?,
            senses: places(&program, SENSES)?,
            points: places(&program, POINTS)?,
            loops: program.place("path.loops")?,
            plays_first: program.place("plays_first")?,
            plays: places(&program, ["is_played", "is_turned"])?,
            changes: places(&program, ["is_forced", "is_other", "has_profile"])?,
            keys: places(&program, ["ahead", "aside", "jumps", "crouches"])?,
            view: places(&program, ["yaw", "pitch"])?,
            turns: places(&program, ["turns_to_point", "aims"])?,
            must_swap: program.place("must_swap")?,
            logic: program.place("logic")?,
            index: program.place("index")?,
            waits: places(&program, ["still", "is_hurt"])?,
            tells,
            program,
        })
    }
}

/// For what the time of a bot has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Due {
    /// For one of its timers.
    Timer(usize),
    /// For its answer to a key of its target that it began in an earlier life.
    Answer,
    /// For learning the key of its target since such an answer.
    Learn,
}

/// What a bot knows in a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sense {
    /// Where the middle of its body is.
    pub middle: Point,
    /// Where the camera looks that it uses: to the right, up and to its right side, in degrees (+0x970 of a character of KovaaKs).
    pub camera: [f64; 3],
    /// How far its feet are below that, as its game counts it.
    pub feet: f64,
    /// Whether it lives.
    pub is_alive: bool,
    /// Whether it stands.
    pub stands: bool,
    /// The square of its speed, in 32 bits.
    pub speed_square: f64,
    /// Its highest speed, in 32 bits.
    pub own_speed: f64,
    /// The radius of its body.
    pub width: f64,
    /// Whether it has a jetpack.
    pub jets: bool,
    /// Whether it flies up by its jump key on its path.
    pub climbs_by_key: bool,
    /// Whether an ability or a stun keeps it from turning.
    pub cannot_turn: bool,
    /// Whether one of these keeps its keys as they are.
    pub keeps_keys: bool,
    /// Whether it keeps its keys to the sides while it goes ahead (`+0xd95` of a character of KovaaKs).
    pub keeps_aside: bool,
    /// Its target, if it has one.
    pub target: Option<Prey>,
    /// Whether it sees the player.
    pub sees: bool,
    /// Length of the frame in seconds.
    pub frame: f64,
    /// Whether its target is dead, which it only notices in this frame.
    pub is_lost: bool,
    /// Whether it has only found its target in this frame, so that it does not aim yet.
    pub is_found: bool,
}

/// What a bot knows about its target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Prey {
    /// How far away the middle of its body is.
    pub away: f64,
    /// Its key to the right, or -1 for the one to the left.
    pub aside: f64,
}

/// Returns 1 if something is so, and else 0.
fn is(value: bool) -> f64 {
    f64::from(u8::from(value))
}

impl Sense {
    /// Returns what the rules know, in the order of [`SENSES`].
    fn values(&self) -> [f64; SENSES.len()] {
        [
            is(self.is_alive),
            is(self.stands),
            self.speed_square,
            self.own_speed,
            self.width,
            is(self.jets),
            is(self.climbs_by_key),
            is(self.cannot_turn),
            is(self.target.is_some()),
            self.target.map_or(0.0, |it| it.away),
            self.target.map_or(0.0, |it| it.aside),
            is(self.sees),
            self.frame,
            is(self.is_lost),
            is(self.is_found),
        ]
    }
}

/// A waypoint of a path.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stop {
    /// Where it is.
    pub place: Point,
    /// The least and the most time that a bot waits there.
    pub wait: [f64; 2],
}

/// The path of a place where bots appear.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Route {
    /// Its waypoints in their order.
    pub stops: Vec<Stop>,
    /// Whether it leads back to the first one after the last one.
    pub loops: bool,
    /// Whether the place names any waypoints, whether there are some with these names or not.
    pub is_named: bool,
}

/// How the keys of a bot are held in a frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Held {
    /// The keys ahead and to the right.
    pub ways: [f64; 2],
    /// Whether a recording holds the keys for crouching and for jumping, if that decides.
    pub led: Option<[bool; 2]>,
}

/// What a bot does besides its keys.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Deeds {
    /// Whether it dies.
    pub dies: bool,
    /// Whether it aims anew, because it moves in another direction.
    pub aims_anew: bool,
    /// Whether a player presses his keys for crouching and for jumping or lets go of them, if he does. For a bot, that is in [`Act`].
    pub keys: [Option<bool>; 2],
    /// Whether it presses its key for jumping, even if it lets go of it at once.
    pub jumps: bool,
    /// Whether a recording does that.
    pub is_led_to_jump: bool,
    /// Where a recording puts it.
    pub moved: Option<Moved>,
    /// Whether a recording has turned its body and its camera.
    pub is_turned: bool,
}

/// Something that happens to the keys of a bot for crouching and for jumping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// Its controller presses one of them, with its place in that order, or lets go of it.
    Press(usize, bool),
    /// A recording holds both from now on and lets go of them first, or none holds them any more.
    Lead(bool),
    /// Both are as its controller wants them, because a recording is over (0x1410643f0 and 0x141064420).
    Match,
}

/// The settings of a bot for its controller.
#[derive(Debug, Clone, Default)]
pub struct Nature {
    /// The values of its own settings with their places in the rules.
    pub settings: Vec<(usize, f64)>,
    /// Whether it dodges, for which its controller loads what it can do.
    pub dodges: bool,
    /// What it can do.
    pub repertoire: Arc<Repertoire>,
    /// The recording that it repeats each time that it appears, if there is one.
    pub first: Option<Arc<Track>>,
}

/// The controller of a bot. It lives longer than its bots.
#[derive(Debug, Clone)]
pub struct Pilot {
    /// The rules.
    steering: &'static Steering,
    /// What they know about the bot.
    memory: Memory,
    /// The settings of the bot.
    nature: Arc<Nature>,
    /// What it can do.
    habits: Habits,
    /// The path of each place where it can appear, in the order of the map.
    routes: Arc<[Route]>,
    /// The number of the path that it follows, if it does.
    route: Option<usize>,
    /// The waypoint to which it goes, if there is one.
    point: Option<Stop>,
    /// The waypoint that it remembers for later.
    coming: Option<Stop>,
    /// Where it appeared.
    home: Point,
    /// What plays its recordings.
    deck: Deck,
    /// Whether the recording with which it appears plays.
    plays_first: bool,
    /// Whether that one has gone over to the keys.
    has_first_broken: bool,
    /// The keys ahead and to the right that it holds.
    ways: [f64; 2],
    /// How far a recording or a place has tilted its view to a side, in degrees.
    tilt: f64,
    /// How far the camera in its eyes is turned to the right of its body, in degrees. It only is while its body leans to a side.
    pub aside: f64,
    /// What it still has to do.
    deeds: Deeds,
    /// What still has to happen to its keys for crouching and for jumping, in this order.
    acts: VecDeque<Act>,
}

impl Steering {
    /// Returns the place of a setting with a name.
    pub fn place(&self, name: &str) -> Result<usize, String> {
        self.program.place(name)
    }
}

impl Pilot {
    /// Returns the controller of a bot, which can be the first one of a rotation. Together, all of its bots have some names of habits.
    pub fn new(
        steering: &'static Steering,
        nature: Arc<Nature>,
        routes: Arc<[Route]>,
        (names, rotates): (usize, bool),
    ) -> Self {
        let mut pilot = Self {
            steering,
            memory: steering.program.memory(),
            habits: Habits::new(nature.repertoire.clone(), names, rotates),
            nature,
            routes,
            route: None,
            point: None,
            coming: None,
            home: Point::default(),
            deck: Deck::default(),
            plays_first: false,
            has_first_broken: false,
            ways: [0.0; 2],
            tilt: 0.0,
            aside: 0.0,
            deeds: Deeds::default(),
            acts: VecDeque::new(),
        };
        pilot.take_nature();
        pilot.take_habit(None);
        pilot
    }

    /// Takes the settings of the bot itself.
    fn take_nature(&mut self) {
        for (place, value) in &self.nature.settings {
            self.memory.set(*place, *value);
        }
    }

    /// Takes the settings of one of its habits, or those that it has without one.
    fn take_habit(&mut self, index: Option<usize>) {
        for (place, value) in &self.habits.get(index).settings {
            self.memory.set(*place, *value);
        }
    }

    /// Begins with its first habit and its keys (0x141032c70).
    pub fn begin(&mut self, dice: &mut Dice) {
        let [_, load, load_keys] = self.steering.begins;
        self.force(load, 0.0, dice);
        self.run(load_keys, 0.0, dice);
    }

    /// Begins to look again and again whether something is in its way, after all other times of a new controller (0x1410294b0).
    pub fn begin_to_notice(&mut self, dice: &mut Dice) {
        let [begin, _, _] = self.steering.begins;
        self.run(begin, 0.0, dice);
    }

    /// Writes its timers down in a list from now on.
    pub fn write_to(&mut self, ledger: Ledger) {
        self.memory.write_to(ledger);
    }

    /// Returns what it still has to do, once.
    pub fn deeds(&mut self) -> Deeds {
        std::mem::take(&mut self.deeds)
    }

    /// Hands over the first thing that still has to happen to its keys for crouching and for jumping, once.
    pub fn next_act(&mut self) -> Option<Act> {
        self.acts.pop_front()
    }

    /// Returns where it looks: the angle to the right of the x axis, up, and of its tilt.
    pub fn view(&self) -> [f64; 3] {
        let [yaw, pitch] = self.steering.view.map(|place| self.memory.get(place));
        [yaw, pitch, self.tilt]
    }

    /// Returns where the camera in its eyes looks, in the same way.
    pub fn camera(&self) -> [f64; 3] {
        let [yaw, pitch, tilt] = self.view();
        [yaw + self.aside, pitch, tilt]
    }

    /// Lets the camera in its eyes look somewhere without its body.
    pub fn cast(&mut self, [yaw, pitch, tilt]: [f64; 3]) {
        let [front, _, _] = self.view();
        self.look([front, pitch, tilt]);
        self.aside = yaw - front;
    }

    /// Tells whether it has turned to its waypoint in this frame (0x141028d70).
    pub fn turns_to_point(&self) -> bool {
        let [turns, _] = self.steering.turns;
        self.memory.get(turns) != 0.0
    }

    /// Lets it look somewhere.
    pub fn look(&mut self, [yaw, pitch, tilt]: [f64; 3]) {
        let [right, up] = self.steering.view;
        self.memory.set(right, yaw);
        self.memory.set(up, pitch);
        self.tilt = tilt;
    }

    /// Tells whether it still waits until something hurts it.
    pub fn waits(&self) -> bool {
        let [still, is_hurt] = self
            .steering
            .waits
            .map(|place| self.memory.get(place) != 0.0);
        still && !is_hurt
    }

    /// Tells whether it follows its waypoints whether it has a target or not.
    pub fn leads(&self) -> bool {
        self.memory.get(self.steering.logic) != 0.0 && self.point.is_some()
    }

    /// Tells whether it aims at its target in this frame.
    pub fn aims(&self) -> bool {
        let [_, aims] = self.steering.turns;
        self.memory.get(aims) != 0.0
    }

    /// Returns what plays its recordings.
    pub fn deck(&self) -> &Deck {
        &self.deck
    }

    /// Returns what plays its recordings, to change it.
    pub fn deck_mut(&mut self) -> &mut Deck {
        &mut self.deck
    }

    /// Notices whether it lives, before a frame or a timer lets it notice everything.
    pub fn feel_life(&mut self, is_alive: bool) {
        self.memory.set(self.steering.senses[0], is(is_alive));
    }

    /// Notices whether it stands, before a frame or a timer lets it notice everything.
    pub fn feel_ground(&mut self, stands: bool) {
        self.memory.set(self.steering.senses[1], is(stands));
    }

    /// Returns its keys (0x14106db20 and 0x14106dc80).
    pub fn held(&self) -> Held {
        Held {
            ways: self.ways,
            led: self.deck.held(),
        }
    }

    /// Lives for a frame, in which it may have a target that is alive. It can ask whether the way to a place is free. Tells whether it
    /// uses its keys. Its view begins between -180 and 180 degrees, as far up as its camera looks, so that it also gets to a waypoint behind it, and has no
    /// tilt after it has turned there (0x141028d70).
    pub fn frame(
        &mut self,
        sense: &Sense,
        is_free: impl Fn(Point) -> bool,
        now: f64,
        dice: &mut Dice,
    ) -> bool {
        self.habits.pass(sense.frame);
        let ([yaw, _, tilt], [_, pitch, _]) = (self.view(), sense.camera);
        self.look([yaw, pitch, tilt].map(wrapped));
        self.feel(sense);
        self.see_point(sense, is_free);
        self.run(self.steering.frame, now, dice);
        if self.turns_to_point() && !self.deck.turns() {
            self.tilt = 0.0;
        }
        let uses_keys = self.has(Tell::Steer);
        if uses_keys && !self.deck.moves() && !sense.keeps_keys {
            let [ahead, aside, _, _] = self.steering.keys.map(|place| self.memory.get(place));
            let keeps_aside = sense.keeps_aside && self.ways[0] == 1.0;
            self.ways = [ahead, if keeps_aside { self.ways[1] } else { aside }];
        }
        uses_keys
    }

    /// Takes what the bot knows in a frame.
    fn feel(&mut self, sense: &Sense) {
        for (place, value) in self.steering.senses.into_iter().zip(sense.values()) {
            self.memory.set(place, value);
        }
        self.feel_track();
    }

    /// Takes what its recording does.
    fn feel_track(&mut self) {
        let [moves, turns] = self.steering.plays;
        self.memory.set(moves, is(self.deck.moves()));
        self.memory.set(turns, is(self.deck.turns()));
        self.memory
            .set(self.steering.plays_first, is(self.plays_first));
        if let Some(stands) = self.deck.landing() {
            self.feel_ground(stands);
        }
    }

    /// Looks at its waypoint. The keys lead there from the middle of its body as its camera sees it, and it looks there from its feet (0x141039c40, 0x1410393e0
    /// and 0x141028d70).
    fn see_point(&mut self, sense: &Sense, is_free: impl Fn(Point) -> bool) {
        let mut values = [0.0; POINTS.len()];
        if let Some(stop) = self.point {
            let way = stop.place - sense.middle;
            let low = way + Point::new(0.0, 0.0, sense.feet);
            let [yaw, pitch] = angles(low);
            let [aim, rise] = angles(way);
            let [own, _, _] = sense.camera;
            values = [
                1.0,
                low.length(),
                way.x.hypotenuse(way.y),
                is(!sense.jets || is_free(stop.place)),
                yaw,
                pitch,
                rise,
                wrapped(aim - own),
                stop.wait[0],
                stop.wait[1],
                0.0,
            ];
        }
        for (place, value) in self.steering.points.into_iter().zip(values) {
            self.memory.set(place, value);
        }
        self.see_route();
    }

    /// Looks at the path that it follows.
    fn see_route(&mut self) {
        let route = self.route.map(|route| &self.routes[route]);
        let (count, loops) = route.map_or((0, false), |route| (route.stops.len(), route.loops));
        self.memory
            .set(self.steering.points[POINTS.len() - 1], count as f64);
        self.memory.set(self.steering.loops, is(loops));
    }

    /// Lets something hit it.
    pub fn hit(&mut self, damage: f64, now: f64, dice: &mut Dice) {
        let [hit, _, _] = self.steering.hears;
        self.memory.set(self.steering.events[0], damage);
        self.run(hit, now, dice);
    }

    /// Notices something in its way with this direction out of it, and its directions ahead and to the right.
    pub fn collide(&mut self, out: Point, [ahead, right]: [Point; 2], now: f64, dice: &mut Dice) {
        let [_, collide, _] = self.steering.hears;
        let [_, along, aside, _] = self.steering.events;
        self.memory.set(along, out.dot(ahead));
        self.memory.set(aside, out.dot(right));
        self.run(collide, now, dice);
    }

    /// Hears a shot of its target, which can shoot again after a time.
    pub fn hear(&mut self, gap: f64, now: f64, dice: &mut Dice) {
        let [_, _, hear] = self.steering.hears;
        self.memory.set(self.steering.events[3], gap);
        self.run(hear, now, dice);
    }

    /// Runs one of its timers. It knows what is so then, also about its waypoint.
    pub fn wake(
        &mut self,
        due: Due,
        sense: &Sense,
        is_free: impl Fn(Point) -> bool,
        now: f64,
        dice: &mut Dice,
    ) {
        self.feel(sense);
        self.see_point(sense, is_free);
        let [answer, learn] = self.steering.answers;
        match due {
            Due::Timer(timer) => {
                let program = &self.steering.program;
                program.wake_up(timer, &mut self.memory, now, &mut || dice.roll());
                self.settle(now, dice);
            }
            Due::Answer => self.run(answer, now, dice),
            Due::Learn => self.run(learn, now, dice),
        }
    }

    /// Dies: It forgets what it did and lets go of its keys (0x141065350 and 0x14102a1f0). Then it goes on with [`Pilot::start_anew`].
    pub fn die(&mut self, now: f64, dice: &mut Dice) {
        self.memory.set(self.steering.senses[0], 0.0);
        self.end_track(now, dice);
        let [die, _] = self.steering.dies;
        self.run(die, now, dice);
    }

    /// Begins its keys anew after its death, or turns into another bot (0x14102a1f0 and 0x141032c70).
    pub fn start_anew(&mut self, other: Option<Arc<Nature>>, now: f64, dice: &mut Dice) {
        let [_, start_keys] = self.steering.dies;
        let Some(other) = other else {
            self.run(start_keys, now, dice);
            return;
        };
        self.habits
            .turn_into(other.repertoire.clone(), other.dodges);
        self.nature = other;
        self.has_first_broken = false;
        self.take_nature();
        let [_, load, load_keys] = self.steering.begins;
        self.force(load, now, dice);
        self.run(load_keys, now, dice);
    }

    /// Gets the path of one of its places before it is there, and begins to look whether it has reached a waypoint (0x1410367b0). A place that names none
    /// leaves it the path that it has got since its last death, as from a place that was not free any more.
    pub fn take_path(&mut self, area: usize, now: f64, dice: &mut Dice) {
        let Some(route) = self.routes.get(area).filter(|route| route.is_named) else {
            return;
        };
        self.route = (!route.stops.is_empty()).then_some(area);
        self.point = None;
        let [take_path, ..] = self.steering.appears;
        self.run(take_path, now, dice);
    }

    /// Begins its life at its place, until it begins the time after which it tries its abilities (the first part of 0x14102f7a0).
    pub fn appear(&mut self, sense: &Sense, now: f64, dice: &mut Dice) {
        self.end_track(now, dice);
        self.ways = [0.0; 2];
        self.home = sense.middle;
        self.feel(sense);
        self.see_route();
        let [_, _, has_profile] = self.steering.changes;
        self.memory
            .set(has_profile, is(self.habits.again().is_some()));
        let [_, appear, ..] = self.steering.appears;
        self.run(appear, now, dice);
    }

    /// Goes on with that afterwards (0x14102f7a0). It forgets its times for answering and for learning the key of its target, but nobody stops them. This
    /// returns when they end.
    pub fn have_appeared(&mut self, now: f64, dice: &mut Dice) -> [f64; 2] {
        let [.., again, settle] = self.steering.appears;
        self.run(again, now, dice);
        let past = self
            .steering
            .answers
            .map(|answer| self.memory.give_up(answer));
        self.run(settle, now, dice);
        past
    }

    /// Begins the recording that comes each time that it appears. Without one, a habit that names a recording gives way to the next one
    /// (0x14106d320).
    pub fn play_first(&mut self, now: f64, dice: &mut Dice) {
        if self.plays_first && self.deck.plays() {
            return;
        }
        self.end_track(now, dice);
        if let Some(track) = self.nature.first.clone() {
            let [yaw, _, _] = self.view();
            self.plays_first = !track.frames.is_empty();
            let step = self.deck.play(track, self.has_first_broken, yaw);
            self.be_led();
            self.take_step(&step);
            self.feel_track();
        } else if self.habits.names_track() {
            let [next, _] = self.steering.next;
            self.run(next, now, dice);
        }
    }

    /// Runs a rule after which a new habit comes whatever else is so.
    fn force(&mut self, rule: Rule, now: f64, dice: &mut Dice) {
        let [is_forced, _, _] = self.steering.changes;
        self.memory.set(is_forced, 1.0);
        let program = &self.steering.program;
        program.run(rule, &mut self.memory, now, &mut || dice.roll());
        self.memory.set(is_forced, 0.0);
        self.settle(now, dice);
    }

    /// Runs a rule and does what it tells.
    fn run(&mut self, rule: Rule, now: f64, dice: &mut Dice) {
        let program = &self.steering.program;
        program.run(rule, &mut self.memory, now, &mut || dice.roll());
        self.settle(now, dice);
    }

    /// Tells whether the last run of the rules told something.
    fn has(&self, tell: Tell) -> bool {
        self.memory.has_told(self.steering.tells[tell as usize])
    }

    /// Does what the last run of the rules told. New habits run rules again, which may want others at once.
    fn settle(&mut self, now: f64, dice: &mut Dice) {
        for _ in 0..SIMULATION.zones_pilot.most {
            self.deeds.dies |= self.has(Tell::Kill);
            self.deeds.aims_anew |= self.has(Tell::Aim);
            self.press();
            self.walk();
            let Some(rule) = self.follows(now, dice) else {
                return;
            };
            let program = &self.steering.program;
            program.run(rule, &mut self.memory, now, &mut || dice.roll());
        }
    }

    /// Presses its keys for crouching and for jumping or lets go of them, as the last run of the rules told.
    fn press(&mut self) {
        let [_, _, jumps, crouches] = self
            .steering
            .keys
            .map(|place| self.memory.get(place) != 0.0);
        for (key, (tell, is_held)) in [(Tell::CrouchKey, crouches), (Tell::JumpKey, jumps)]
            .into_iter()
            .enumerate()
        {
            if self.has(tell) {
                self.acts.extend([Act::Press(key, is_held)]);
            }
        }
    }

    /// Lets a recording that begins hold its keys for crouching and for jumping, if it moves the bot (0x141048c90).
    fn be_led(&mut self) {
        if self.deck.moves() {
            self.acts.extend([Act::Lead(true)]);
        }
    }

    /// Takes the habit that the last run of the rules wants, and returns the rule that has to run then, if there is one.
    fn follows(&mut self, now: f64, dice: &mut Dice) -> Option<Rule> {
        let ([next, _], [apply, clocks, follow]) = (self.steering.next, self.steering.applies);
        let mut found = None;
        let mut rule = None;
        if self.has(Tell::NextStrafe) {
            match self.habits.other(&mut || dice.roll()) {
                Other::Habit(index) => found = Some(index),
                Other::Any => rule = Some(next),
                Other::Nothing => {}
            }
        } else if self.has(Tell::Renew) {
            self.habits.rest();
            found = self.habits.again();
        } else if self.has(Tell::Next) {
            match self.habits.next(&mut || dice.roll()) {
                Next::Habit(index) => found = Some(index),
                Next::Same => rule = Some(clocks),
                Next::Nothing => {}
            }
        }
        if let Some(index) = found {
            self.change(index, now, dice);
            return Some(apply);
        }
        let must_swap = self.memory.get(self.steering.must_swap) != 0.0;
        rule.or_else(|| must_swap.then_some(follow))
    }

    /// Takes another habit, and begins its recording if it has one (0x141035600). If the recording with which it appeared ends by that,
    /// yet another habit may come first.
    fn change(&mut self, index: usize, now: f64, dice: &mut Dice) {
        let is_other = self.habits.change(index);
        if let Some(at) = self.habits.at() {
            self.take_habit(Some(at));
            self.end_track(now, dice);
            if let Some((track, has_broken)) = self.habits.track().filter(|_| !self.deck.plays()) {
                let [yaw, _, _] = self.view();
                let step = self.deck.play(track, has_broken, yaw);
                self.be_led();
                self.take_step(&step);
            }
            self.feel_track();
        }
        let [_, other, _] = self.steering.changes;
        self.memory.set(other, is(is_other));
    }

    /// Returns the waypoint of its path with the number that the rules know.
    fn stop(&self) -> Option<Stop> {
        let index = self.memory.get(self.steering.index) as usize;
        let route = self.route.map(|route| &self.routes[route]);
        route.and_then(|route| route.stops.get(index)).copied()
    }

    /// Changes the waypoint to which it goes, if the last run of the rules told that.
    fn walk(&mut self) {
        if self.has(Tell::Coming) {
            self.coming = self.stop();
        }
        if self.has(Tell::Head) {
            self.point = self.coming;
        }
        if self.has(Tell::First) {
            self.point = self.stop();
        }
        if self.has(Tell::Leave) {
            self.point = None;
        }
        if self.has(Tell::Home) {
            self.point = Some(Stop {
                place: self.home,
                wait: [0.0; 2],
            });
        }
        if self.has(Tell::Forget) {
            self.point = None;
            self.route = None;
            self.see_route();
        }
        self.memory
            .set(self.steering.points[0], is(self.point.is_some()));
    }

    /// Lets its recording go on for a frame, after the bot has moved. It has a speed, and may have been pushed by something that has no
    /// effect yet.
    pub fn go_on(&mut self, frame: f64, speed: Point, is_pushed: bool, now: f64, dice: &mut Dice) {
        if !self.deck.plays() {
            return;
        }
        let [yaw, _, _] = self.view();
        let step = self.deck.step(frame, yaw, speed, is_pushed);
        self.take_step(&step);
        if step.is_over {
            self.after_track(now, dice);
        }
    }

    /// Takes what its recording did.
    fn take_step(&mut self, step: &Step) {
        if let Some(view) = step.view {
            self.look(view);
        }
        self.ways = step.ways.unwrap_or(self.ways);
        self.deeds.is_turned |= step.view.is_some();
        self.deeds.is_led_to_jump |= step.jumps;
        self.deeds.moved = step.moved.or(self.deeds.moved);
        if step.breaks && self.plays_first {
            self.has_first_broken = true;
        } else if step.breaks {
            self.habits.break_track();
        }
    }

    /// Hands over the first thing that the recording did with the keys for weapons and abilities, once.
    pub fn next_hold(&mut self) -> Option<Hold> {
        self.deck.next_hold()
    }

    /// Ends its recording, if one plays.
    pub fn end_track(&mut self, now: f64, dice: &mut Dice) {
        if self.deck.plays() {
            self.deck.end();
            self.after_track(now, dice);
            self.deck.turn_off();
        }
    }

    /// Goes on after a recording. After the one with which it appeared comes its next habit (0x141062060), and only then its keys are as it wants
    /// them, unless that habit has a recording that holds them (0x141049250 and 0x141049300).
    fn after_track(&mut self, now: f64, dice: &mut Dice) {
        self.acts.extend([Act::Lead(false)]);
        let was_first = std::mem::take(&mut self.plays_first);
        self.feel_track();
        if was_first {
            let [_, after_first] = self.steering.next;
            self.run(after_first, now, dice);
        }
        if !self.deck.moves() {
            self.acts.extend([Act::Match]);
        }
    }
}

/// Returns the angle of a way to the right of the x axis, and up.
pub fn angles(way: Point) -> [f64; 2] {
    let level = way.x.hypotenuse(way.y);
    [way.y.arctangent_over(way.x), way.z.arctangent_over(level)].map(f64::to_degrees)
}

/// Returns an angle between -180 and 180 degrees.
pub fn wrapped(angle: f64) -> f64 {
    let whole = angle.rem_euclid(360.0);
    if whole > 180.0 { whole - 360.0 } else { whole }
}
