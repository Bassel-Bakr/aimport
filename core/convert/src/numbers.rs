//! The numbers of this crate, which are in `constants/convert.json` (docs/constants.md).

use constants::Numbers;
use serde::Deserialize;

/// All numbers of this crate.
pub static CONVERT: Numbers<Convert> = Numbers::new("convert");

/// All numbers of this crate, by the module that uses them.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Convert {
    /// Those of `courses`.
    pub courses: Courses,
    /// Those of `trips`.
    pub trips: Trips,
    /// Those of `touches`.
    pub touches: Touches,
    /// Those of `doors`.
    pub doors: Doors,
    /// Those of `reach`.
    pub reach: Reaching,
    /// Those of `dives`.
    pub dives: Dives,
    /// Those of `fitting`.
    pub fitting: Fitting,
    /// Those of `rebounds`.
    pub rebounds: Rebounds,
    /// Those of `tuning`.
    pub tuning: Tuned,
}

/// The numbers of `dives`. All lengths are in cm.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dives {
    /// How large the cubes are into which the search cuts the cave.
    pub cube: f64,
    /// How many cubes the box around a map can have at most.
    pub most: usize,
    /// The angle in degrees than which no part of the way is steeper.
    pub steepest: f64,
    /// The angle in degrees above which a way that ends on a climb gets a level end.
    pub climb: f64,
    /// Up to how much the side can lead up at which the player touches a bot. The game needs less than 0.5.
    pub under: f64,
    /// How long the level end of a way is at most that would end on a steeper climb.
    pub landing: f64,
    /// Up to how far from the last bot the way can end.
    pub reach: f64,
    /// The angle in degrees up to which the player can walk.
    pub walkable: f64,
    /// Up to how far from the middle of the body the search avoids walls.
    pub wide: f64,
    /// How much longer a step counts that is nearer to a wall, as a share of its length.
    pub walls: f64,
    /// How much longer a step counts that turns on the level. On a slope of 45 degrees, it is twice as much, because the plates there stand so much farther apart.
    pub bend: f64,
    /// How many times the search begins again without the steps that turned out to have no room.
    pub tries: usize,
    /// How many cubes to each side the smoother way is the mean of at most.
    pub span: usize,
    /// How long a plate is at least.
    pub knot: f64,
    /// Up to how far from the way a bot can be.
    pub near: f64,
    /// How far a bot is from walls and plates at least, and by how much it gets higher at a time to be so.
    pub gap: f64,
    /// Which shares of its distance from the way a bot can keep, from the first choice on.
    pub shares: Vec<f64>,
    /// How wide and how thick a plate is.
    pub plate: [f64; 2],
    /// How far a plate goes on at each of its ends.
    pub overlap: f64,
    /// How fast the player falls, in cm/s².
    pub gravity: f64,
    /// How many seconds the recording lasts that leads the player ahead again and again.
    pub stride: f64,
    /// For how many seconds the recording of the source can lead nowhere.
    pub pause: f64,
    /// How high a step is that the player takes.
    pub step: f64,
}

/// The numbers of `trips`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trips {
    /// From where the chances of the run come.
    pub seed: u64,
    /// Seconds of the longest run that is played.
    pub longest: f64,
    /// How many seconds after the begin of a run the bot may appear.
    pub late: f64,
    /// How far two rounds may be apart, in the longest steps of the bot. It only looks every 0.1 s whether it is at a waypoint.
    pub near: usize,
    /// Fewest steps for which two rounds have to be the same.
    pub fewest: usize,
    /// How many steps after its begin a round has to be where the bot is then, too.
    pub ahead: usize,
}

/// The numbers of `courses`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Courses {
    /// From where the chances of the run come.
    pub seed: u64,
    /// For how many seconds it is played at most.
    pub longest: f64,
    /// A player who rests for less than so many seconds at the begin sets off at once.
    pub patience: f64,
    /// How fast a player goes who seems to rest, in cm/s.
    pub creeping: f64,
    /// Speeds that differ by less than so many cm/s are the same.
    pub same: f64,
    /// How many times in a row the speed has to be the same for a straight part.
    pub least: usize,
    /// Up to which speed the player stands still, in cm/s.
    pub still: f64,
    /// How little two ways differ, as a part of the square of their speeds, if they count as parallel.
    pub parallel: f64,
    /// By how many degrees a wall has to turn the player at least to throw them back.
    pub turned: f64,
    /// Up to which multiple of the speed before it is still that of the player, and not that of a zone which throws them.
    pub thrown: f64,
}

/// The numbers of `touches`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Touches {
    /// Up to which share of the speed of the player a bot is slow enough to stand still.
    pub slow: f64,
    /// From where the chances of the run come.
    pub seed: u64,
    /// For how many seconds it is played at most.
    pub longest: f64,
    /// How far from its ends a bot may turn, as a part of its way.
    pub near: f64,
    /// How far beside its line a bot may be, as a part of its way.
    pub straight: f64,
    /// How many powers of the time are tried for the begin and the end of a way.
    pub powers: u32,
    /// How far these are from each other.
    pub finer: f64,
    /// Half the width that something deadly has at least, in centimetres.
    pub thinnest: f64,
}

/// The numbers of `fitting`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fitting {
    /// By how much everything grows at most.
    pub most: f64,
}

/// The numbers of `doors`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Doors {
    /// From where the chances of the run come in which every bot is shot.
    pub seed: u64,
    /// Seconds between two looks at that run.
    pub beat: f64,
    /// How many seconds a bot is there before it is shot. Those that open a door are gone by themselves before that.
    pub patience: f64,
    /// How many seconds that run lasts.
    pub time: f64,
    /// Up to how many seconds apart two bots are gone at the same moment.
    pub moment: f64,
    /// How many times its radius a bot is away from all others where it appears.
    pub apart: f64,
    /// How many runs of the new scenario show who falls, all with other chances.
    pub seeds: u64,
    /// For how many seconds.
    pub watched: f64,
    /// How many frames each picture of 1/60 s has there. Who falls does not need more.
    pub frames: u32,
    /// How many centimetres lower than at first a bot has fallen.
    pub drop: f64,
}

/// The numbers of `reach`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reaching {
    /// Which share of the width of the body has to fit.
    pub thick: f64,
    /// How far a body is lifted beside a step to fit there, as shares of the highest step.
    pub lifts: Vec<f64>,
    /// How many places are looked at at most.
    pub most: usize,
}

/// The numbers of `tuning`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuned {
    /// For how many seconds each run is played.
    pub time: f64,
    /// How many ways of bots all runs of a scenario show together. If several bots are there at the same time, fewer runs show as many, but there are at least two.
    pub ways: u64,
    /// How many frames the games have in each picture of 1/60 s in more runs, besides those with as many as usual. A setting has to be good with each of them.
    pub frames: Vec<u32>,
    /// Number of settings that are played as often as the source, after all have been played once.
    pub finalists: usize,
    /// The shares of its distance at which a bot with times of its own ahead and back may turn, first those of the near end.
    pub ends: [Vec<f64>; 2],
    /// The same for a bot that only pushes itself back.
    pub pushed_ends: [Vec<f64>; 2],
    /// How many times as strong a braked bot may jump.
    pub jumps: Vec<f64>,
    /// How many times as much it may be pulled down.
    pub pulls: Vec<f64>,
    /// Which shares of its speed its falls may lose in a second.
    pub brakes: Vec<f64>,
    /// How many times as strong a flying bot may brake that waits at floors and ceilings.
    pub waits: Vec<f64>,
}

/// The numbers of `rebounds`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rebounds {
    /// The angles in degrees between which a side of a solid leans. The lower one is that of the ground, and the upper one that of a wall.
    pub leaning: [f64; 2],
    /// For how many seconds each run is played.
    pub time: f64,
    /// How many times as many runs a thorough search has.
    pub thorough: u64,
    /// Number of runs of the source.
    pub source_runs: u64,
    /// How many times its own speed up a jump gives a bot in the first choice, and how many times its own gravity pulls it down.
    pub start: [f64; 2],
    /// The jumps that are tried next.
    pub jumps: Vec<f64>,
    /// The gravities that are tried with each of these jumps.
    pub falls: Vec<f64>,
    /// The seed of the first run with a choice. The source has the ones from 0 on.
    pub tried_seed: u64,
    /// Number of runs that decide whether a bot turns back at a landing, with it, without it, and with none at all.
    pub landing_runs: u64,
    /// The rounds that decide how strong it jumps and falls.
    pub rounds: Vec<Round>,
    /// The seed of the first of the last runs.
    pub last_seed: u64,
    /// Number of other runs in each of two halves, in which the best choice is compared with none.
    pub last_runs: u64,
    /// By how many cm/s a bot of the source that goes up has to be faster after a turn. Less can come from rounding.
    pub gain: f64,
    /// How many cm/s a bot has to fall, and to go up right after that, so that this counts as a jump off the ground.
    pub landing: f32,
    /// The longest way of a bot from one moment that is written down to the next in cm. A longer one leads to its next life.
    pub farthest: f32,
    /// How fast it has to go to a side in cm/s so that this counts as a direction.
    pub slowest: f32,
    /// How many seconds after a turn another one is a quick one. A turn that comes so soon after the bot has appeared does not count for that, because something may still push the bot about.
    pub quick: f64,
    /// Into how many parts of the same size the heights are divided to compare them.
    pub parts: usize,
    /// The parts of the time for which the report says how high the bots are.
    pub told: [f64; 2],
}

/// A round in which choices are played. Each one after the first goes on with the best ones of the last.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Round {
    /// Number of choices at most.
    pub choices: usize,
    /// Number of runs with each of them.
    pub runs: u64,
}
