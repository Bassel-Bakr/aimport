//! The numbers of this crate, which are in `constants/physics.json` (docs/constants.md).

use constants::Numbers;
use serde::Deserialize;

/// All numbers of this crate.
pub static PHYSICS: Numbers<Physics> = Numbers::new("physics");

/// All numbers of this crate, by the module that uses them.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Physics {
    /// The times that all modules share.
    pub clock: Clock,
    /// Those of `beats`.
    pub beats: Beats,
    /// Those of `distances`.
    pub distances: Distances,
    /// Those of `distances::crossing`.
    pub distances_crossing: DistancesCrossing,
    /// Those of `drag`.
    pub drag: Dragging,
    /// Those of `keys`.
    pub keys: Keys,
    /// Those of `heights::body`.
    pub heights_body: HeightsBody,
    /// Those of `heights::look`.
    pub heights_look: HeightsLook,
    /// Those of `heights`.
    pub heights: Heights,
    /// Those of `heights::search`.
    pub heights_search: HeightsSearch,
    /// Those of `obstacles`.
    pub obstacles: Obstacles,
    /// Those of `obstacles::capsules`.
    pub obstacles_capsules: ObstaclesCapsules,
    /// Those of `obstacles::floors`.
    pub obstacles_floors: ObstaclesFloors,
    /// Those of `pushing`.
    pub pushing: Pushing,
    /// Those of `walking`.
    pub walking: Walking,
    /// Those of `walls`.
    pub walls: Walls,
}

/// Those of `keys`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keys {
    /// Shortest interval in which a bot holds a key or not. A game decides once in each of its frames at most.
    pub shortest: f64,
}

/// Those of `drag`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dragging {
    /// Number of steps in a frame in which a character may be too fast.
    pub steps: u32,
}

/// The times of a run that the file has.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Times {
    /// Seconds between two heights of a pattern.
    step: f64,
    /// Number of heights in the pattern of one run.
    length: usize,
    /// Number of frames between two distances that are written down.
    sample: usize,
}

/// The times that all modules share.
#[derive(Debug, Deserialize)]
#[serde(from = "Times")]
pub struct Clock {
    /// Seconds between two heights of a pattern.
    pub step: f64,
    /// Number of heights in the pattern of one run.
    pub length: usize,
    /// Number of frames between two distances that are written down.
    pub sample: usize,
    /// Seconds of a frame.
    pub frame: f64,
    /// Number of frames of a run.
    pub frames: usize,
}

impl From<Times> for Clock {
    /// Works out the frames once, because every step needs them.
    fn from(times: Times) -> Self {
        let Times {
            step,
            length,
            sample,
        } = times;
        Self {
            step,
            length,
            sample,
            frame: step / sample as f64,
            frames: length * sample,
        }
    }
}

/// The numbers of `beats`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Beats {
    /// How many flights are played to find the mean time between two pushes whose interval is drawn. More of them make the result more
    /// exact and the conversion slower.
    pub events: usize,
}

/// The numbers of `distances`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Distances {
    /// Where the numbers of the dice of each run begin.
    pub spread: u64,
    /// Part of the distance that counts, from its near end. Bots rarely get farther if there is no end.
    pub deepest: f64,
    /// Smallest size of a distance to which differences are compared.
    pub smallest: f64,
    /// How much room before and behind the distance is looked at, as a share of its size.
    pub margin: f64,
    /// Highest values that a first look at a bot tells apart: its speed and the time of a move.
    pub first_scales: [f64; 2],
    /// The same for all others, as multiples of the means in the first one.
    pub scales: [f64; 2],
    /// Shortest length, so that each has a direction.
    pub shortest: f32,
}

/// The numbers of `distances::crossing`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DistancesCrossing {
    /// Seconds from the moment in which a bot turns around at an end of its distance until it looks at that end again.
    pub after_turn: f64,
    /// How many seconds early a time counts as over, so that it does not take another frame because of rounding.
    pub early: f64,
}

/// The numbers of `heights::body`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeightsBody {
    /// Distance by which a body passes an edge, so that it is on the other side. Speeds that are closer
    /// than this are the same.
    pub past: f64,
    /// Two times that are closer than this are the same.
    pub same: f64,
    /// Most steps to find a time. Usually 3 to 5 are enough.
    pub steps: usize,
}

/// The numbers of `heights::look`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeightsLook {
    /// Share of the room that a move must cover before it counts as one.
    pub moved: f64,
    /// Share of the room that counts as near the floor or near the ceiling.
    pub near: f64,
    /// How much each part of a [`Look`] counts: heights, speeds, ways and times of the moves, and the
    /// time near the floor, near the ceiling and in the lower half.
    pub weights: [f64; 7],
}

/// The numbers of `heights`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Heights {
    /// Shortest time to the next event, so that a run always goes on.
    pub soon: f64,
    /// Highest speed of a fall without another limit, which is that of the Unreal Engine.
    pub fastest_fall: f64,
}

/// The numbers of `heights::search`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeightsSearch {
    /// Seed of the search.
    pub seed: u64,
    /// Number of people in the first generation that are close to the first one.
    pub relatives: usize,
    /// How far the genes of the relatives are from those of the first one.
    pub near: [f64; 2],
    /// Share of the lowest cost below which a generation has to come, or it has gained nothing.
    pub gain: f64,
    /// Number of the best people of which a child gets one as its model.
    pub models: usize,
    /// How far a child moves towards its model, and by how much of the difference of two others.
    pub strength: [f64; 2],
    /// Share of the genes of a child that change.
    pub changes: [f64; 2],
}

/// The numbers of `obstacles`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Obstacles {
    /// Number that only differs from 0 because numbers are rounded.
    pub rounding: f64,
    /// Turns to all sides of a body in which its nearest point to another one is found.
    pub projections: usize,
    /// Steepness of a side below which it counts as a floor or a ceiling, which no outline has.
    pub flat: f64,
}

/// The numbers of `obstacles::capsules`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObstaclesCapsules {
    /// How far in centimetres a capsule may reach into something without touching it.
    pub allowed: f64,
    /// Highest cosine of the angle between two directions that count as at right angles.
    pub right_angle: f64,
}

/// The numbers of `obstacles::floors`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObstaclesFloors {
    /// Steps in which the place is found where a body touches an edge, for each of the two directions.
    pub searches: usize,
    /// Part of a range that is left after each step.
    pub golden: f64,
    /// How much lower a place beside a solid counts with each centimetre between them.
    pub outside: f64,
}

/// The numbers of `pushing`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pushing {
    /// How far behind its place a bot looks for walls, so that it also finds one that it touches, and how far
    /// from the player another bot has to appear.
    pub behind: f64,
    /// How far a bot can get that nothing stops.
    pub far: f64,
}

/// The numbers of `walking`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Walking {
    /// Centimetres that are nothing but a rounding error.
    pub edge: f64,
    /// How far a bot moves until what is near it is collected again.
    pub stride: f64,
    /// Shortest steps in cm in which a fast body looks for walls.
    pub smallest: f64,
    /// Way up or down after which the walls around a body can be other ones.
    pub level: f64,
    /// How much faster than its highest speed a body has to be until it counts as too fast, as a share of the
    /// squares.
    pub too_fast: f64,
    /// Level speed in cm/s below which a body in the air has more control. It is the one of the Unreal Engine.
    pub slow: f64,
    /// How much more control that is, up to the whole one.
    pub boost: f64,
}

/// The numbers of `walls`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Walls {
    /// Height of a room without a ceiling.
    pub open: f64,
    /// Smallest sizes of the places in one direction that is compared. The second one is for a bot that only
    /// wobbles, which does not get as far as the first one in any direction.
    pub smallest: [f64; 2],
    /// How much room beside the places is looked at, as a share of their size.
    pub margin: f64,
    /// Highest values that a first look at a bot tells apart: its speed and the time of a move.
    pub first_scales: [f64; 2],
    /// The same for all others, as multiples of the means in the first one.
    pub scales: [f64; 2],
    /// Seconds at the start of a run in which a bot still gains its speed.
    pub start: f64,
    /// Seconds after which it does not matter any more in which direction a bot began.
    pub begin: f64,
    /// Number of runs that show on which side a bot begins.
    pub begins: u64,
    /// Number of ways to one side from which their usual time is known.
    pub enough: usize,
    /// How long it does not matter whether a bot is slow after it has turned around, or after its pause.
    pub grace: f64,
    /// Time between two looks at whether a bot is slow.
    pub look: f64,
    /// Shortest time until a bot turns around at a wall.
    pub soonest: f64,
    /// How much a whole speed can be off by rounding, as a share.
    pub rounding: f64,
    /// Slowest turn around the player, in radians per second, that counts as a way to a side. It is half a degree.
    pub slowest: f64,
    /// Weight of how often a bot turns around beside its places, speeds and ways, which all count 1 together.
    pub turns: f64,
    /// Number of frames between two looks at how others push a bot.
    pub push: usize,
    /// How often a bot at its whole speed counts as slower than that by rounding. It is between 0.1 and 0.8
    /// for different speeds.
    pub rounded: f64,
}
