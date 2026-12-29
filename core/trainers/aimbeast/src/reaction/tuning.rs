//! Tunes the jetpack of a bot that others push away from the floor and the ceiling.
//!
//! No bot of the game pushes others, but a jetpack minds the floor and the ceiling. This plays both,
//! the bot with its pushes and one with a jetpack of the game, and searches for the settings with
//! which they move most alike (docs/porting-followup.md, C-010).

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use physics::PHYSICS;
use std::collections::BTreeMap;
use std::ops::Range;

use crate::reaction::jetpack::{Jump, Settings};
use contracts::Effort;
use contracts::trainer::Search;
use physics::heights::dice::Dice;
use physics::heights::look::{Counts, Look, Scales};
use physics::heights::memory::Memory;
use physics::heights::pushed::{Lift, Pushed};
use physics::heights::search::{Genes, Size, search};

use constants::Numbers;
use support::parallel::in_parallel;

/// Number of settings that the search changes.
const GENES: usize = 14;

/// Place of the gravity in the genes.
const GRAVITY_GENE: usize = 11;

/// Place of the highest speed down in the genes.
const TERMINAL_GENE: usize = 12;

/// Places of the distance to the ceiling, of the top speed and of the braking, which only matter for a
/// jetpack with a force.
const FORCE_GENES: [usize; 3] = [1, 10, 13];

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
        let level = match effort {
            Effort::Quick => return None,
            Effort::Usual => 0,
            Effort::Thorough => 1,
        };
        let [people, generations, runs] = AIMBEAST.reaction_tuning.sizes[level];
        let size = Size {
            people,
            generations,
            patience: AIMBEAST.reaction_tuning.patience[level],
            reachable: AIMBEAST.reaction_tuning.reachable,
        };
        Some(Self { size, runs })
    }
}

/// The best known genes for some targets, in the order of [`Target::genes`]. Similar targets need
/// similar ones, so each search begins with them.
static SOLVED: Numbers<BTreeMap<&'static str, Genes<GENES>>> = Numbers::new("aimbeast/solved");

/// Reads the best known genes.
pub(crate) fn load() {
    SOLVED.load();
}

/// What the searches have found so far.
static FOUND: Memory<Option<Settings>> = Memory::new();

/// How bots move with their pushes, by all that this depends on.
static SEEN: Memory<Option<(Look, Scales)>> = Memory::new();

/// Plays a bot with its pushes, and returns what its pattern looks like and the highest values in that. There is nothing to see if it does not move.
fn watch(pushed: &Pushed) -> Option<(Look, Scales)> {
    let mut dice = Dice(AIMBEAST.reaction_tuning.source_seed);
    let mut pattern =
        Vec::with_capacity(AIMBEAST.reaction_tuning.source_runs * PHYSICS.clock.length);
    for _ in 0..AIMBEAST.reaction_tuning.source_runs {
        pushed.play(&mut dice, &mut pattern);
    }
    let [speed, time] = AIMBEAST.reaction_tuning.first_scales;
    let room = pushed.room;
    let first = Look::new(&pattern, pushed.bounds(), &Scales { room, speed, time });
    let [speed, way, time] = first.means;
    if speed <= 0.0 || way <= 0.0 {
        return None;
    }
    let scales = Scales {
        room,
        speed: AIMBEAST.reaction_tuning.scales[0] * speed,
        time: AIMBEAST.reaction_tuning.scales[1] * time,
    };
    Some((Look::new(&pattern, pushed.bounds(), &scales), scales))
}

/// A bot, and how it moves with its pushes. This is all that a search depends on.
#[derive(Debug)]
struct Target {
    /// Lowest and highest place of its middle.
    bounds: [f64; 2],
    /// Height above the floor at which its middle appears.
    pub(crate) start: f64,
    /// Height from the floor to the ceiling.
    room: f64,
    /// The acceleration of its fall.
    gravity: f64,
    /// What lifts it.
    lift: Lift,
    /// What its pattern looks like.
    look: Look,
    /// The highest values in that.
    scales: Scales,
    /// Settings that come from the formula and from the keys of the bot.
    pub(crate) formula: Settings,
    /// Whether the fall has to stay as it is.
    keeps_fall: bool,
}

impl Target {
    /// Takes a bot with how it moves with its pushes, which is only played once. There is nothing to compare if it does not move.
    fn new(pushed: &Pushed, formula: Settings, keeps_fall: bool) -> Option<Self> {
        let (look, scales) = SEEN.get(format!("{pushed:?}"), || watch(pushed))?;
        Some(Self {
            bounds: pushed.bounds(),
            start: pushed.start,
            room: pushed.room,
            gravity: pushed.gravity,
            lift: pushed.lift,
            look,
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
        let mut pattern = Vec::with_capacity(runs.len() * PHYSICS.clock.length);
        for run in runs {
            let mut dice = Dice((seed + run as u64).wrapping_mul(AIMBEAST.reaction_tuning.spread));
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
        let part = runs / AIMBEAST.reaction_tuning.first_part;
        let mut counts = Counts::new();
        self.count(
            &mut counts,
            settings,
            0..part,
            AIMBEAST.reaction_tuning.search_seed,
        );
        let first = self.gap(&counts);
        if first > highest * AIMBEAST.reaction_tuning.hopeless {
            return [first, f64::INFINITY];
        }
        self.count(
            &mut counts,
            settings,
            part..runs,
            AIMBEAST.reaction_tuning.search_seed,
        );
        [first, self.gap(&counts)]
    }

    /// Returns the highest speed that the bot can reach in its room without jumps.
    fn speed(&self) -> f64 {
        let fastest = match self.lift {
            Lift::Jetpack(jetpack) => self.gravity.max(jetpack.acceleration - self.gravity),
            Lift::Jumps { .. } => self.gravity,
        };
        (2.0 * fastest * self.room).sqrt()
    }

    /// Turns the settings of the formula into genes: both clearances, then the middle and the spread of
    /// the force, of the time on and of the time off, both chances, top speed, gravity, highest speed
    /// down, and braking. If the bot jumps instead, the speed of its jumps and their distance to the
    /// ceiling stand in the places of the force.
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
        let strength = match (self.lift, settings.jump) {
            (Lift::Jetpack(jetpack), _) => [
                middle(settings.force) / jetpack.acceleration,
                spread(settings.force),
            ],
            (Lift::Jumps { speed, .. }, jump) => jump.map_or([0.0; 2], |jump| {
                [jump.speed / speed, jump.ceiling / self.room]
            }),
        };
        let genes = [
            settings.floor / self.room,
            settings.ceiling / self.room,
            strength[0],
            strength[1],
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
        std::array::from_fn(|gene| {
            genes[gene].clamp(
                AIMBEAST.reaction_tuning.limits[gene][0],
                AIMBEAST.reaction_tuning.limits[gene][1],
            )
        })
    }

    /// Turns genes into settings.
    fn express(&self, genes: &Genes<GENES>) -> Settings {
        let range = |middle: f64, spread: f64| [middle * (1.0 - spread), middle * (1.0 + spread)];
        let speed = |gene: f64, highest| {
            if gene < AIMBEAST.reaction_tuning.endless {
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
                speed(genes[TERMINAL_GENE], PHYSICS.heights.fastest_fall)
                    .min(PHYSICS.heights.fastest_fall),
            ]
        };
        let (force, jump) = match self.lift {
            Lift::Jetpack(jetpack) => (range(genes[2] * jetpack.acceleration, genes[3]), None),
            Lift::Jumps { speed, .. } => {
                let jump = Jump {
                    speed: genes[2] * speed,
                    ceiling: genes[3] * self.room,
                };
                ([0.0; 2], Some(jump))
            }
        };
        Settings {
            floor: genes[0] * self.room,
            ceiling: genes[1] * self.room,
            force,
            on: range(genes[4], genes[5]),
            off: range(genes[6], genes[7]),
            starts: genes[8],
            stops: genes[9],
            fastest: speed(genes[10], AIMBEAST.reaction_jetpack.no_limit),
            gravity,
            terminal,
            braking: (genes[13] - AIMBEAST.reaction_tuning.no_braking).max(0.0),
            jump,
        }
    }

    /// Tells whether the jumps lift the bot and no force.
    fn jumps(&self) -> bool {
        matches!(self.lift, Lift::Jumps { .. })
    }

    /// Returns the limits of all genes. Those of the fall are fixed if it has to stay as it is, and
    /// those that belong to a force if there is none.
    fn limits(&self, start: &Genes<GENES>) -> [[f64; 2]; GENES] {
        let mut limits = AIMBEAST.reaction_tuning.limits;
        let fall = [GRAVITY_GENE, TERMINAL_GENE].into_iter();
        let force = FORCE_GENES.into_iter().filter(|_| self.jumps());
        for gene in fall.filter(|_| self.keeps_fall).chain(force) {
            limits[gene] = [start[gene]; 2];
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
            .take(AIMBEAST.reaction_tuning.finalists)
            .map(|genes| self.express(genes));
        let finalists: Vec<_> = [self.formula].into_iter().chain(best).collect();
        let costs = in_parallel(&finalists, |settings| {
            self.cost(
                settings,
                AIMBEAST.reaction_tuning.last_runs,
                AIMBEAST.reaction_tuning.last_seed,
            )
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
pub(crate) struct Wanted {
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
