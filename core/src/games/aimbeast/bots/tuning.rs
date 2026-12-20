//! Tunes the jetpack of a bot that others push away from the floor and the ceiling.
//!
//! No bot of the game pushes others, but a jetpack minds the floor and the ceiling. This plays both,
//! the bot with its pushes and one with a jetpack of the game, and searches for the settings with
//! which they move most alike (docs/porting-followup.md, C-010).

use std::collections::BTreeMap;
use std::ops::Range;

use crate::convert::Effort;
use crate::games::Search;
use crate::games::aimbeast::format::Value;
use crate::games::aimbeast::movement::{GRAVITY, Rhythm};
use crate::games::aimbeast::parts::{NamedValue, number};
use crate::heights::body::{Body, Drive};
use crate::heights::dice::Dice;
use crate::heights::look::{Counts, Look, Scales};
use crate::heights::memory::Memory;
use crate::heights::pushed::{Pushed, ends};
use crate::heights::search::{Genes, Size, search};
use crate::heights::{FASTEST_FALL, LENGTH, SOON};
use crate::parallel::in_parallel;
use crate::tables::{self, Table};

/// Number of runs that show how the bot moves with its pushes.
const SOURCE_RUNS: usize = 2000;

/// Number of runs that decide between the best settings in the end.
const LAST_RUNS: usize = 1500;

/// Number of the best settings that take part in that.
const FINALISTS: usize = 4;

/// How far the best known settings of most targets still are from them.
const REACHABLE: f64 = 0.07;

/// The first runs of a search are so much fewer than all of them.
const FIRST_PART: usize = 4;

/// Settings whose cost in the first runs is higher than another one times this are hopeless.
const HOPELESS: f64 = 1.25;

/// Seed of the runs with the pushes.
const SOURCE_SEED: u64 = 9;

/// Seed of the runs of the search.
const SEARCH_SEED: u64 = 77;

/// Seed of the last runs, of which the search has seen none.
const LAST_SEED: u64 = 9_000_000;

/// Makes the seeds of two runs that follow each other very different.
const SPREAD: u64 = 0x1234_5678_9ABC_DEF1;

/// Highest values that a first look at a bot tells apart: its speed and the time of a move.
const FIRST_SCALES: [f64; 2] = [3000.0, 60.0];

/// The same for all others, as multiples of the means in the first one.
const SCALES: [f64; 2] = [4.0, 5.0];

/// A speed with a gene from here on has no limit.
const ENDLESS: f64 = 1.45;

/// Top speed of a jetpack without a limit.
const NO_LIMIT: f64 = 100_000.0;

/// The gene of the braking is that much higher than the braking, so that the lowest ones mean none.
const NO_BRAKING: f64 = 0.5;

/// Number of settings that the search changes.
const GENES: usize = 14;

/// Place of the gravity in the genes.
const GRAVITY_GENE: usize = 11;

/// Place of the highest speed down in the genes.
const TERMINAL_GENE: usize = 12;

/// Lowest and highest genes, in the order of [`Target::genes`].
const LIMITS: [[f64; 2]; GENES] = [
    [0.0, 0.7],
    [0.0, 0.6],
    [0.5, 3.5],
    [0.0, 0.9],
    [0.1, 5.0],
    [0.0, 0.95],
    [0.05, 5.0],
    [0.0, 0.95],
    [0.2, 1.0],
    [0.2, 1.0],
    [0.1, 1.5],
    [0.5, 3.5],
    [0.1, 1.5],
    [0.0, 12.0],
];

/// Settings of a jetpack of the game, and of the fall of its bot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Settings {
    /// Distance to the floor at which it starts at once.
    pub floor: f64,
    /// Distance to the ceiling at which it stops.
    pub ceiling: f64,
    /// Its lowest and highest acceleration, of which each start draws one.
    pub force: [f64; 2],
    /// Time until it tries to stop.
    pub on: [f64; 2],
    /// Time until it tries to start.
    pub off: [f64; 2],
    /// Chance to start.
    pub starts: f64,
    /// Chance to stop.
    pub stops: f64,
    /// Highest speed up while it is on.
    pub fastest: f64,
    /// Acceleration of a fall.
    pub gravity: f64,
    /// Highest speed of a fall.
    pub terminal: f64,
    /// How much of the speed of a fall it takes away in each second while it is on.
    pub braking: f64,
}

impl Settings {
    /// Takes over what a bot does with its jump key and how it falls, with two clearances.
    pub fn new(target: &Pushed, rhythm: Rhythm, [floor, ceiling]: [f64; 2]) -> Self {
        Self {
            floor,
            ceiling,
            force: [target.jetpack.acceleration; 2],
            on: ends(rhythm.duration),
            off: ends(rhythm.interval),
            starts: rhythm.starts,
            stops: rhythm.stops,
            fastest: target.jetpack.speed,
            gravity: target.gravity,
            terminal: target.terminal(),
            braking: 0.0,
        }
    }

    /// Returns the records of the jetpack.
    pub fn jetpack_records(&self) -> Vec<NamedValue> {
        vec![
            ("JetpackMinFloorClearance", number(self.floor)),
            ("JetpackMinCeilingClearance", number(self.ceiling)),
            ("JetpackRandomizeForce", Value::Bool(true)),
            ("JetpackForceMin", number(self.force[0])),
            ("JetpackForceMax", number(self.force[1])),
            ("JetpackForceDurationMin", number(self.on[0])),
            ("JetpackForceDurationMax", number(self.on[1])),
            ("JetpackActivationIntervalMin", number(self.off[0])),
            ("JetpackActivationIntervalMax", number(self.off[1])),
            ("JetpackActivationChance", number(self.starts)),
            ("JetpackDeactivationChance", number(self.stops)),
            ("JetpackMaxSpeed", number(self.fastest)),
            ("JetpackFallingBrakingSpeedSpin", number(self.braking)),
        ]
    }

    /// Returns the records of the fall.
    pub fn fall_records(&self) -> Vec<NamedValue> {
        let is_limited = self.terminal < FASTEST_FALL;
        vec![
            ("GravityScale", number(self.gravity / GRAVITY)),
            ("LimitTerminalVelocity?", Value::Bool(is_limited)),
            ("TerminalVelocity", number(self.terminal)),
            ("TerminalVelocityDrag", number(0.0)),
        ]
    }

    /// Plays one run of a bot that appears at a height between two bounds, and adds its heights to a
    /// pattern.
    fn play(&self, bounds: [f64; 2], start: f64, dice: &mut Dice, pattern: &mut Vec<f32>) {
        let start = start.clamp(bounds[0], bounds[1]);
        let mut body = Body::new(bounds, self.terminal, start, pattern);
        let edges = [bounds[0] + self.floor, bounds[1] - self.ceiling];
        let mut switch = Switch::new(self, dice);
        while body.time_left() > SOON {
            switch.mind(body.height, edges, dice);
            let drive = Drive {
                pull: -self.gravity,
                thrust: switch.force.unwrap_or(0.0),
                fastest: self.fastest,
                braking: self.braking,
            };
            let most = switch.time_left().min(body.time_left()).max(SOON);
            let time = body.advance(&drive, edges, most);
            switch.pass(time, dice);
        }
    }
}

/// What turns a jetpack on and off. It has a timer for each, and only a start at the floor stops the
/// one for the next start. So after the ceiling has stopped it, the other timer still ends, and may
/// make it wait once more.
struct Switch<'a> {
    /// The settings.
    settings: &'a Settings,
    /// Its acceleration since its last start, if it is on.
    force: Option<f64>,
    /// Time until it tries to start.
    start: f64,
    /// Time until it tries to stop.
    stop: f64,
}

impl<'a> Switch<'a> {
    /// Starts with a jetpack that is off.
    fn new(settings: &'a Settings, dice: &mut Dice) -> Self {
        Self {
            settings,
            force: None,
            start: dice.span(settings.off),
            stop: f64::INFINITY,
        }
    }

    /// Returns the time until one of the timers ends.
    fn time_left(&self) -> f64 {
        self.start.min(self.stop)
    }

    /// Turns it on.
    fn turn_on(&mut self, dice: &mut Dice) {
        self.start = f64::INFINITY;
        self.stop = dice.span(self.settings.on);
        self.force = Some(dice.span(self.settings.force));
    }

    /// Turns it off. It waits for its next start from now on.
    fn turn_off(&mut self, dice: &mut Dice) {
        self.force = None;
        self.start = dice.span(self.settings.off);
    }

    /// Turns it off near the ceiling and on near the floor. Where both are near, it stays off, because
    /// it stops before it has lifted anything. A clearance of 0 does nothing.
    fn mind(&mut self, height: f64, [low, high]: [f64; 2], dice: &mut Dice) {
        if self.settings.ceiling > 0.0 && height > high {
            if self.force.is_some() {
                self.turn_off(dice);
            }
        } else if self.force.is_none() && self.settings.floor > 0.0 && height < low {
            self.turn_on(dice);
        }
    }

    /// Lets time pass, and does what the timers want.
    fn pass(&mut self, time: f64, dice: &mut Dice) {
        self.start -= time;
        self.stop -= time;
        let [starts, stops] = [self.start <= SOON, self.stop <= SOON];
        if stops {
            self.stop = f64::INFINITY;
            if dice.roll() < self.settings.stops {
                self.turn_off(dice);
            } else {
                self.stop = dice.span(self.settings.on);
            }
        } else if starts && dice.roll() < self.settings.starts {
            self.turn_on(dice);
        } else if starts {
            self.start = dice.span(self.settings.off);
        }
    }
}

/// How large a search is, with the number of runs for each settings.
#[derive(Debug, Clone, Copy)]
struct Plan {
    /// Number of settings and of generations.
    size: Size,
    /// Number of runs.
    runs: usize,
}

impl Plan {
    /// Returns the search for an effort, if it allows any.
    fn new(effort: Effort) -> Option<Self> {
        let ([people, generations, runs], patience) = match effort {
            Effort::Quick => return None,
            Effort::Usual => ([48, 100, 150], 300.0),
            Effort::Thorough => ([96, 200, 300], 1200.0),
        };
        let size = Size {
            people,
            generations,
            patience,
            reachable: REACHABLE,
        };
        Some(Self { size, runs })
    }
}

/// The best known genes for some targets, in the order of [`Target::genes`]. Similar targets need
/// similar ones, so each search begins with them.
static SOLVED: Table<BTreeMap<&'static str, Genes<GENES>>> =
    Table::new(|| tables::read(include_str!("solved.json")));

/// What the searches have found so far.
static FOUND: Memory<Option<Settings>> = Memory::new();

/// A bot, and how it moves with its pushes. This is all that a search depends on.
#[derive(Debug)]
struct Target {
    /// Lowest and highest place of its middle.
    bounds: [f64; 2],
    /// Height above the floor at which its middle appears.
    start: f64,
    /// Height from the floor to the ceiling.
    room: f64,
    /// The acceleration of its fall.
    gravity: f64,
    /// The acceleration of its jetpack.
    acceleration: f64,
    /// What its pattern looks like.
    look: Look,
    /// The highest values in that.
    scales: Scales,
    /// Settings that come from the formula and from the keys of the bot.
    formula: Settings,
    /// Whether the fall has to stay as it is.
    keeps_fall: bool,
}

impl Target {
    /// Plays a bot with its pushes. There is nothing to compare if it does not move.
    fn new(pushed: &Pushed, formula: Settings, keeps_fall: bool) -> Option<Self> {
        let mut dice = Dice(SOURCE_SEED);
        let mut pattern = Vec::with_capacity(SOURCE_RUNS * LENGTH);
        for _ in 0..SOURCE_RUNS {
            pushed.play(&mut dice, &mut pattern);
        }
        let [speed, time] = FIRST_SCALES;
        let room = pushed.room;
        let first = Look::new(&pattern, pushed.bounds(), &Scales { room, speed, time });
        let [speed, way, time] = first.means;
        if speed <= 0.0 || way <= 0.0 {
            return None;
        }
        let scales = Scales {
            room,
            speed: SCALES[0] * speed,
            time: SCALES[1] * time,
        };
        Some(Self {
            bounds: pushed.bounds(),
            start: pushed.start,
            room,
            gravity: pushed.gravity,
            acceleration: pushed.jetpack.acceleration,
            look: Look::new(&pattern, pushed.bounds(), &scales),
            scales,
            formula,
            keeps_fall,
        })
    }

    /// Returns how far some settings are from the bot with its pushes. Each run has its own seed, so
    /// all settings get the same luck.
    fn cost(&self, settings: &Settings, runs: usize, seed: u64) -> f64 {
        let mut counts = Counts::new();
        self.count(&mut counts, settings, 0..runs, seed);
        self.gap(&counts)
    }

    /// Plays some runs and adds what occurs in them to the counts.
    fn count(&self, counts: &mut Counts, settings: &Settings, runs: Range<usize>, seed: u64) {
        let mut pattern = Vec::with_capacity(runs.len() * LENGTH);
        for run in runs {
            let mut dice = Dice((seed + run as u64).wrapping_mul(SPREAD));
            settings.play(self.bounds, self.start, &mut dice, &mut pattern);
        }
        counts.add(&pattern, self.bounds, &self.scales);
    }

    /// Returns how far what was counted is from the bot with its pushes.
    fn gap(&self, counts: &Counts) -> f64 {
        counts.look().gap(&self.look, &self.scales)
    }

    /// Returns the cost of some settings in the first runs of the search and in all of them. Those
    /// that are hopeless after the first runs do not play the others.
    fn race(&self, settings: &Settings, runs: usize, highest: f64) -> [f64; 2] {
        let part = runs / FIRST_PART;
        let mut counts = Counts::new();
        self.count(&mut counts, settings, 0..part, SEARCH_SEED);
        let first = self.gap(&counts);
        if first > highest * HOPELESS {
            return [first, f64::INFINITY];
        }
        self.count(&mut counts, settings, part..runs, SEARCH_SEED);
        [first, self.gap(&counts)]
    }

    /// Returns the highest speed that the bot can reach in its room.
    fn speed(&self) -> f64 {
        let fastest = self.gravity.max(self.acceleration - self.gravity);
        (2.0 * fastest * self.room).sqrt()
    }

    /// Turns the settings of the formula into genes: both clearances, then the middle and the spread of
    /// the force, of the time on and of the time off, both chances, top speed, gravity, highest speed
    /// down, and braking.
    fn genes(&self) -> Genes<GENES> {
        let settings = &self.formula;
        let middle = |[low, high]: [f64; 2]| (low + high) / 2.0;
        let spread = |[low, high]: [f64; 2]| {
            if high > low {
                (high - low) / (high + low)
            } else {
                0.0
            }
        };
        let genes = [
            settings.floor / self.room,
            settings.ceiling / self.room,
            middle(settings.force) / self.acceleration,
            spread(settings.force),
            middle(settings.on),
            spread(settings.on),
            middle(settings.off),
            spread(settings.off),
            settings.starts,
            settings.stops,
            settings.fastest / self.speed(),
            settings.gravity / self.gravity,
            settings.terminal / self.speed(),
            settings.braking,
        ];
        std::array::from_fn(|gene| genes[gene].clamp(LIMITS[gene][0], LIMITS[gene][1]))
    }

    /// Turns genes into settings.
    fn express(&self, genes: &Genes<GENES>) -> Settings {
        let range = |middle: f64, spread: f64| [middle * (1.0 - spread), middle * (1.0 + spread)];
        let speed = |gene: f64, highest| {
            if gene < ENDLESS {
                gene * self.speed()
            } else {
                highest
            }
        };
        let [gravity, terminal] = if self.keeps_fall {
            [self.formula.gravity, self.formula.terminal]
        } else {
            [
                genes[GRAVITY_GENE] * self.gravity,
                speed(genes[TERMINAL_GENE], FASTEST_FALL).min(FASTEST_FALL),
            ]
        };
        Settings {
            floor: genes[0] * self.room,
            ceiling: genes[1] * self.room,
            force: range(genes[2] * self.acceleration, genes[3]),
            on: range(genes[4], genes[5]),
            off: range(genes[6], genes[7]),
            starts: genes[8],
            stops: genes[9],
            fastest: speed(genes[10], NO_LIMIT),
            gravity,
            terminal,
            braking: (genes[13] - NO_BRAKING).max(0.0),
        }
    }

    /// Returns the limits of all genes. Those of the fall are fixed if it has to stay as it is.
    fn limits(&self, start: &Genes<GENES>) -> [[f64; 2]; GENES] {
        let mut limits = LIMITS;
        if self.keeps_fall {
            for gene in [GRAVITY_GENE, TERMINAL_GENE] {
                limits[gene] = [start[gene]; 2];
            }
        }
        limits
    }

    /// Searches for better settings than those of the formula. The best ones are compared with it on
    /// runs that the search has not seen, and there is no result if it is still the best.
    fn tune(&self, Plan { size, runs }: Plan) -> Option<Settings> {
        let start = self.genes();
        let limits = self.limits(&start);
        let found = search(&starts(start, &limits), &limits, size, |genes, highest| {
            self.race(&self.express(genes), runs, highest)
        });
        let best = found
            .iter()
            .take(FINALISTS)
            .map(|genes| self.express(genes));
        let finalists: Vec<_> = [self.formula].into_iter().chain(best).collect();
        let costs = in_parallel(&finalists, |settings| {
            self.cost(settings, LAST_RUNS, LAST_SEED)
        });
        let results = finalists.into_iter().zip(costs);
        let (best, _) = results.min_by(|(_, one), (_, other)| one.total_cmp(other))?;
        (best != self.formula).then_some(best)
    }
}

/// Returns the genes with which a search begins: those of its formula, and all that are known for
/// other targets.
fn starts(formula: Genes<GENES>, limits: &[[f64; 2]; GENES]) -> Vec<Genes<GENES>> {
    let inside = |genes: &Genes<GENES>| {
        std::array::from_fn(|gene| genes[gene].clamp(limits[gene][0], limits[gene][1]))
    };
    let solved = SOLVED.values().map(inside);
    [formula].into_iter().chain(solved).collect()
}

/// Settings with which a bot moves more like with its pushes than with those of the formula. They have
/// to be searched for, but only once for all bots that move in the same way.
pub(super) struct Wanted {
    /// The bot.
    target: Target,
    /// How to search.
    plan: Plan,
}

impl Wanted {
    /// Describes what a bot needs, unless the effort allows no search. The fall can stay as it is, if
    /// something else than the jetpack also moves the bot up or down.
    pub fn new(
        pushed: &Pushed,
        formula: Settings,
        keeps_fall: bool,
        effort: Effort,
    ) -> Option<Self> {
        let plan = Plan::new(effort)?;
        let target = Target::new(pushed, formula, keeps_fall)?;
        Some(Self { target, plan })
    }

    /// Returns everything that the result depends on.
    fn key(&self) -> String {
        let Self { target, plan } = self;
        format!("{plan:?} {target:?}")
    }

    /// Returns the settings, unless the search finds nothing better.
    pub fn find(&self) -> Option<Settings> {
        FOUND.get(self.key(), || self.target.tune(self.plan))
    }

    /// Returns the search for them.
    pub fn search(self) -> Search {
        Search {
            key: self.key(),
            run: Box::new(move || _ = self.find()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{GENES, LIMITS, Plan, SOURCE_SEED, Settings, Target};
    use crate::convert::Effort;
    use crate::heights::dice::Dice;
    use crate::heights::look::assert_alike;
    use crate::heights::pushed::samples::{gain, play_frames, pushed, sphere};
    use crate::heights::search::Size;

    /// What the formula gives for the sphere.
    const FORMULA: Settings = Settings {
        floor: 578.17,
        ceiling: 486.0,
        force: [640.0; 2],
        on: [1.0, 2.0],
        off: [1.0, 2.0],
        starts: 1.0,
        stops: 1.0,
        fastest: 9999.0,
        gravity: 392.0,
        terminal: 1500.0,
        braking: 0.0,
    };

    /// Settings that use everything that a search can change.
    const TUNED: Settings = Settings {
        floor: 633.0,
        ceiling: 514.0,
        force: [604.0, 1250.0],
        on: [0.7, 1.9],
        off: [0.9, 1.5],
        starts: 0.7,
        stops: 0.6,
        fastest: 680.0,
        gravity: 500.0,
        terminal: 600.0,
        braking: 1.5,
    };

    /// Seed of runs that nothing else uses.
    const OTHER_SEED: u64 = 5_000_000;

    /// A search that is small enough for a test.
    const PLAN: Plan = Plan {
        size: Size {
            people: 24,
            generations: 12,
            patience: f64::INFINITY,
            reachable: 0.0,
        },
        runs: 60,
    };

    /// Plays some settings frame by frame. The timer for the next stop goes on if the ceiling has
    /// stopped the jetpack.
    fn play_slowly(settings: &Settings, runs: u64) -> Vec<f32> {
        let bot = sphere();
        let pushed = pushed(&bot);
        let (mut force, mut start, mut stop) = (None, 0.0, f64::INFINITY);
        play_frames(
            &pushed,
            settings.terminal,
            runs,
            |now, height, speed, dice| {
                if now == 0.0 {
                    (force, start, stop) = (None, dice.span(settings.off), f64::INFINITY);
                }
                let is_low = height - 31.0 < settings.floor;
                let starts = now >= start && dice.roll() < settings.starts;
                if now >= stop {
                    if dice.roll() < settings.stops {
                        (force, start, stop) = (None, now + dice.span(settings.off), f64::INFINITY);
                    } else {
                        stop = now + dice.span(settings.on);
                    }
                }
                if force.is_none() && (is_low || starts) {
                    force = Some(dice.span(settings.force));
                    (start, stop) = (f64::INFINITY, now + dice.span(settings.on));
                } else if now >= start {
                    start = now + dice.span(settings.off);
                }
                if force.is_some() && height + 31.0 > 2176.0 - settings.ceiling {
                    (force, start) = (None, now + dice.span(settings.off));
                }
                let braked = if force.is_some() && speed < 0.0 {
                    gain(speed, -speed * settings.braking)
                } else {
                    speed
                };
                let lifted = gain(braked, force.unwrap_or(0.0)).min(settings.fastest);
                gain(
                    if force.is_some() { lifted } else { speed },
                    -settings.gravity,
                )
            },
        )
    }

    /// The jetpack of the game moves its bot as in a player that goes frame by frame.
    #[test]
    fn jetpacks_move_bots_as_frame_by_frame() {
        let bot = sphere();
        let pushed = pushed(&bot);
        for settings in [FORMULA, TUNED] {
            let (mut dice, mut pattern) = (Dice(1), Vec::new());
            for _ in 0..600 {
                settings.play(pushed.bounds(), pushed.start, &mut dice, &mut pattern);
            }
            let slow = play_slowly(&settings, 600);
            assert_alike(&pattern, &slow, pushed.bounds(), pushed.room);
        }
    }

    /// The formula becomes the first genes and comes back from them, and no gene is ever outside its
    /// limits.
    #[test]
    fn genes_stand_for_settings() {
        let bot = sphere();
        let pushed = pushed(&bot);
        let target = Target::new(&pushed, FORMULA, false).expect("it moves");
        let genes = target.genes();
        assert!((0..GENES).all(|gene| (LIMITS[gene][0]..=LIMITS[gene][1]).contains(&genes[gene])));
        let found = target.express(&genes);
        let pairs = [
            (found.floor, FORMULA.floor),
            (found.ceiling, FORMULA.ceiling),
            (found.force[1], 640.0),
            (found.on[0], 1.0),
            (found.on[1], 2.0),
            (found.gravity, 392.0),
            (found.braking, 0.0),
        ];
        let is_same = pairs.iter().all(|(one, two)| (one - two).abs() < 1e-9);
        assert!(is_same, "{found:?}");
    }

    /// A search does the same each time, is better than the formula on runs that it has not seen, and
    /// leaves the fall alone if it has to.
    #[test]
    fn searches_find_better_settings() {
        let bot = sphere();
        let pushed = pushed(&bot);
        for keeps_fall in [false, true] {
            let target = Target::new(&pushed, FORMULA, keeps_fall).expect("it moves");
            let found = target.tune(PLAN).expect("there is something better");
            assert_eq!(target.tune(PLAN), Some(found));
            let costs = [found, FORMULA].map(|it| target.cost(&it, 600, OTHER_SEED));
            assert!(costs[0] < 0.9 * costs[1], "{costs:?} {found:?}");
            let has_same_fall = [found.gravity, found.terminal] == [392.0, 1500.0];
            assert_eq!(has_same_fall, keeps_fall, "{found:?}");
        }
    }

    /// Prints how good both sizes of the search are for the sphere, and how long they take. The
    /// thorough one is not worse than the usual one.
    #[test]
    #[ignore = "takes a minute"]
    fn thorough_searches_are_not_worse() {
        let bot = sphere();
        let pushed = pushed(&bot);
        let target = Target::new(&pushed, FORMULA, false).expect("it moves");
        let cost = |settings: &Settings| target.cost(settings, 3000, OTHER_SEED);
        let same = {
            let (mut dice, mut pattern) = (Dice(SOURCE_SEED + 1), Vec::new());
            (0..3000).for_each(|_| pushed.play(&mut dice, &mut pattern));
            let look = super::Look::new(&pattern, pushed.bounds(), &target.scales);
            look.gap(&target.look, &target.scales)
        };
        println!(
            "the same bot again {same:.4}, formula {:.4}",
            cost(&FORMULA)
        );
        let costs = [Effort::Usual, Effort::Thorough].map(|effort| {
            let start = std::time::Instant::now();
            let plan = Plan::new(effort).expect("it searches");
            let found = target.tune(plan).expect("there is something better");
            let time = start.elapsed().as_secs_f64();
            println!("{effort:?}: {:.4} in {time:.2} s, {found:?}", cost(&found));
            cost(&found)
        });
        assert!(costs[1] <= costs[0], "{costs:?}");
    }
}
