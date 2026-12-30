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
    /// See [`HeightsDice`].
    pub heights_dice: HeightsDice,
    /// Those of `obstacles`.
    pub obstacles: Obstacles,
    /// Those of `obstacles::capsules`.
    pub obstacles_capsules: ObstaclesCapsules,
    /// Those of `obstacles::spots`.
    pub obstacles_spots: ObstaclesSpots,
    /// Those of `obstacles::floors`.
    pub obstacles_floors: ObstaclesFloors,
    /// Those of `obstacles::rays`.
    pub obstacles_rays: ObstaclesRays,
    /// Those of `obstacles::traces`.
    pub obstacles_traces: ObstaclesTraces,
    /// Those of `obstacles::shells`.
    pub obstacles_shells: ObstaclesShells,
    /// Those of `obstacles::cores`.
    pub obstacles_cores: ObstaclesCores,
    /// Those of `obstacles::exits`.
    pub obstacles_exits: ObstaclesExits,
    /// The numbers of `obstacles::pushes`.
    pub obstacles_pushes: ObstaclesPushes,
    /// Those of `obstacles::order`.
    pub obstacles_order: ObstaclesOrder,
    /// Those of `obstacles::solids`.
    pub obstacles_solids: ObstaclesSolids,
    /// Those of `obstacles::trunks`.
    pub obstacles_trunks: ObstaclesTrunks,
    /// Those of `obstacles::columns`.
    pub obstacles_columns: ObstaclesColumns,
    /// Those of `pushing`.
    pub pushing: Pushing,
    /// Those of `ground`.
    pub ground: Ground,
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
    /// The square of a speed that is so low that it has no direction (0x141063610 in KovaaKs).
    pub nothing: f64,
    /// Seconds of a step in which two directions are played against each other.
    pub beat: f64,
    /// For how many seconds they are. Only the second half counts.
    pub played: f64,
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

/// The numbers of `heights::dice`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeightsDice {
    /// The highest number that `rand` returns, by which both games divide it (0x143bd0210 in KovaaKs, 0x143b95770 in Aimbeast).
    pub most: f64,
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
    /// The most steps to the place where a capsule meets something.
    pub rounds: usize,
    /// How near in centimetres it is then.
    pub touch: f64,
}

/// The numbers of `obstacles::spots`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObstaclesSpots {
    /// By how many centimetres a body is smaller on each side when its place is tested (`p.EncroachEpsilon`, 0x143dab054 in KovaaKs).
    pub shrink: f64,
    /// Up to how many centimetres a step along an axis counts as none (0x143be1610 in KovaaKs).
    pub least: f64,
    /// The longest way out in centimetres that counts as none, after which the game asks for that of the smaller body too (0x143bb29a8 in
    /// 0x142d40e60 of KovaaKs).
    pub nothing: f64,
}

/// The numbers of `obstacles::rays`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObstaclesRays {
    /// How far beside a side of a box a line can come in, and how much before the end of a line it has to meet a convex body, in centimetres
    /// (0x1801614f8 in the library `PhysX3Common_x64` of KovaaKs).
    pub near: f64,
    /// How fast a line of the length 1 can go towards a side and still counts as one along it (0x1801614f4 there).
    pub along: f64,
}

/// The numbers of `obstacles::traces`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObstaclesTraces {
    /// Up to how many centimetres a line counts as none (0x143bb29a8 in KovaaKs).
    pub least: f64,
}

/// The numbers of `obstacles::solids`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObstaclesSolids {
    /// How much larger the capsules are, one after the other, that show a way out of what one only touches (0x143baf334 and 0x1443e7aa8 in
    /// KovaaKs).
    pub larger: [f64; 2],
    /// How many centimetres the ends of a line and the corners of a side can be apart when the line still lies flat along the side.
    pub level: f64,
    /// How far such a capsule is at least in it, and how much a side of a box has to lead away with what it stops (0x143be1610 in KovaaKs).
    pub least: f64,
    /// How far before the place of a hit the game looks for the side that was hit (0x143bb29c8 in KovaaKs).
    pub before: f64,
    /// How far behind a side that place may be (0x143bb2a38 in KovaaKs).
    pub behind: f64,
    /// How many hits the engine sorts at once without dividing them (0x142ae72c0 in KovaaKs).
    pub short: usize,
    /// The smallest and the largest scale on an axis that a convex body and triangles take over (0x142e731e0 with 0x143d69634 and 0x143c28a14 in
    /// KovaaKs).
    pub scales: [f64; 2],
}

/// The numbers of `obstacles::trunks`, by how much something can be farther away than it has to be to touch a body, so that no rounding decides whether it does.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObstaclesTrunks {
    /// How many times as far.
    pub wider: f64,
    /// How many cm more.
    pub spare: f64,
}

/// The numbers of `obstacles::columns`. They only decide how fast something is found, and not what.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObstaclesColumns {
    /// Width of a column in cm, unless there would be too many.
    pub width: f64,
    /// Number of columns along an axis at most.
    pub most: f64,
    /// How far from a column a body may be to be in its list, in cm.
    pub reach: f64,
}

/// The numbers of `obstacles::shells`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObstaclesShells {
    /// How often a ball is pushed out of the triangles that it touches (0x180033ffc in the library of shapes).
    pub pushes: usize,
    /// Within how many times its radius a triangle counts then (0x180161580 there).
    pub reach: f64,
    /// Which part of their distance may be between two triangles that are equally far, for at least 1 cm (0x1801600c4 there).
    pub alike: f64,
    /// By how many radians two sides must lean back from each other so that the edge between them sticks out (0x1800324ac in the library that
    /// prepares meshes).
    pub sharp: f64,
    /// The cosine of the angle from which on two sides count as the front and the back of the same one (0x180031c38 there).
    pub opposite: f64,
    /// How close in cm a triangle is to the line in a capsule so that this counts as going through it (0x180161b30 in the library of shapes, as a
    /// square). It is also how far outside of an edge a place may be, as a product of the ways to both ends (0x1801600c4 there).
    pub crossed: f64,
    /// By how much longer that line is at both ends to look for edges, in cm (0x180161650 there).
    pub longer: f64,
    /// The shortest way out of triangles in cm (0x180161230 there, as a square).
    pub still: f64,
    /// Below which length a number of a mesh is 0 that has been in the map and back. The library asks on which side of a corner something is, so nothing
    /// may be left there of the rounding with 64 bits.
    pub noise: f64,
    /// Which part of the height of a triangle still belongs to it beyond each of its edges, for a line, for each centimetre of the largest number
    /// among the corners of its mesh (0x18000dea0 in the `PhysX3Cooking_x64.dll` of KovaaKs).
    pub border: f64,
    /// How many triangles of a mesh, or places on these, the game takes at once at most (0x142b1a550, 0x180092cb0 in the library of shapes).
    pub most: usize,
    /// How many flat sides of a mesh are looked at together, so that those that are far away take less time. This changes no result.
    pub group: usize,
}

/// The numbers of `obstacles::cores`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObstaclesCores {
    /// Which part of the shortest half side of the largest box within it rounds the edges of a body that is no box (0x180161240 in the library
    /// of shapes).
    pub round: f64,
    /// The least part of a direction that counts as not level (0x180032cc0 in the library that builds shapes).
    pub level: f64,
}

/// The numbers of `obstacles::exits`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObstaclesExits {
    /// Which part of its shortest half side rounds the edges of a box for the way out (0x18015fbf4 in the library of shapes).
    pub core: f64,
    /// How long a direction across two others must be in one axis at least (0x18015faac there).
    pub aside: f64,
    /// The least square of the length of one across an edge and a capsule (0x180161234 there). It is also how far beyond its edges a triangle
    /// still pushes away what is on its way, as a part of its height from there (in 0x18012c4a0).
    pub crossed: f64,
    /// How far beyond its edges a triangle still counts, as a part of its height from there (0x1801600c4 there).
    pub border: f64,
    /// How far apart two capsules must be for a direction between them, for a way that begins in one (0x1801614f4 there).
    pub apart: f64,
    /// The least square of that for somebody who only stands there (0x18015faac there).
    pub shared: f64,
}

/// The numbers of `obstacles::pushes`, with the 32 bits that they have in the library of shapes.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObstaclesPushes {
    /// How an upright capsule is turned, whose axis leads forward before that (0x144cd2c50 in Aimbeast).
    pub upright: [f32; 4],
    /// The least square of the length of a line that is no point (0x180162130 in the library).
    pub point: f32,
    /// The part below which a line is level with a triangle or with another line, how much a direction across an edge must lead along one axis at
    /// least, and how long a line must be to have a direction (0x18015faac there).
    pub level: f32,
    /// The greatest square of the distance to a triangle at which a line goes through that (0x180161b30 there).
    pub through: f32,
    /// The greatest square of the distance to a triangle at which the middle of a ball is in it (0x1801601b0 there).
    pub inside: f32,
    /// How many triangles the library sorts by looking for the nearest one again and again (0x180092360 there).
    pub few: usize,
    /// How much two corners of a triangle count together for the places on the edge between them at least (0x180160130 there).
    pub beyond: f32,
    /// How much a triangle must look along a direction to have places in front of it that way (0x1801614f0 there).
    pub slope: f32,
    /// How far beyond its edges a triangle still counts, as a part of its height from there. It is also how far beyond the ends of an edge something
    /// may meet that (0x1801600c4 there).
    pub border: f32,
    /// How much longer a line is at both ends where it meets edges (0x180161650 there).
    pub longer: f32,
    /// How much larger the boxes in the tree of a mesh are than what is in them, to each side and in the lengths of the mesh. It is in all meshes that both
    /// games bring along.
    pub around: f32,
    /// The least part of a direction along an axis that the library divides by, and the least length after which a line leaves a box that it meets
    /// (0x180180920 there).
    pub thin: f32,
    /// The least square of the length of a quaternion that is a turn (0x143b81c30 in Aimbeast, 0x143babb30 in KovaaKs).
    pub turned: f32,
    /// The least square of the length of a way that counts (0x180161230 there).
    pub nothing: f32,
    /// How much further away a side may be that ours still asks for, in centimetres. Numbers of 32 bits are 0.001 cm apart at 100 m.
    pub aside: f64,
}

/// The numbers of `obstacles::order`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObstaclesOrder {
    /// How many bodies a group may have that is not divided any more (0x1800d11d0 in the library for physics).
    pub leaf: usize,
    /// How much larger the box around a body is there than the body (0x18019f55c there).
    pub larger: f64,
    /// By how much each part of the axes of a turned box counts as longer in a search (0x1801af4c0 there).
    pub thicker: f64,
    /// From which last part of its turn on a box counts as one without a turn in a search (0x1801600cc in `PhysX3Common_x64.dll`).
    pub straight: f64,
}

/// The numbers of `obstacles::floors`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObstaclesFloors {
    /// Distance from the side of a capsule in cm within which an edge below it does not carry it, and how far from its middle an
    /// edge always carries it (0x142b39ee0 in KovaaKs).
    pub beside: [f64; 2],
    /// Steps in which the place is found where a body touches an edge, for each of the two directions.
    pub searches: usize,
    /// Part of a range that is left after each step.
    pub golden: f64,
    /// How much lower a place beside a solid counts with each centimetre between them.
    pub outside: f64,
    /// Half of the side of the square with which a capsule with a flat base stands, as a part of its radius (0x1429fa870 in Aimbeast).
    pub flat: f64,
    /// The angles in degrees by which that square is turned, of which each one is only tried if those before it meet nothing.
    pub turns: [f64; 2],
}

/// The numbers of `pushing`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pushing {
    /// How far from the player another bot has to appear.
    pub apart: f64,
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
    /// Speed in cm/s at which a body that brakes with a deceleration stands still at once.
    pub stops: f64,
    /// Speed in cm/s that counts as none.
    pub nothing: f64,
    /// Square of the level speed that a body which falls loses at the end of a frame.
    pub at_rest: f64,
    /// Earliest time in a frame at which the highest point of a jump divides it.
    pub soonest_peak: f64,
    /// The lowest and the highest place above a floor in cm at which a body walks. It goes to the middle of them if it gets out of
    /// them.
    pub above_floor: [f64; 2],
    /// Speed away from a floor in cm/s from which on a launch leaves it.
    pub leaves: f64,
    /// Pushes lift a body off a floor if they are stronger than gravity is in this time or in a longer frame, by more than this speed in
    /// cm/s (`+0xbb0` of the movement in KovaaKs, set at 0x141040e70, and 0x143bb29a8).
    pub lifts: [f64; 2],
    /// Shortest time that is worth a step.
    pub shortest: f64,
    /// Longest step of a body that brakes.
    pub braking_step: f64,
    /// How much shorter than 1 the way of the keys can be that still counts as a whole one for the highest speed (0x143be1610 in 0x1410423e0 of
    /// KovaaKs).
    pub whole: f64,
}

/// The numbers of `ground`, all of them of the engine of KovaaKs.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ground {
    /// How far a capsule gets out of something that it is in if it is not known how far that is, and how much farther than out of it it always
    /// gets (0x143cb5870 and 0x144da484c).
    pub out: [f64; 2],
    /// The longest way out of something, and out of somebody else (0x142b2c560, +0x2a8 and +0x2b0).
    pub farthest: [f64; 2],
    /// How much larger a capsule is while it looks whether it can get out of something without a way (0x143baf330).
    pub larger: f64,
    /// The least radius of the body of a capsule (0x143baf330 in 0x142e731e0).
    pub thinnest: f64,
    /// Highest part up of the direction out of a wall that somebody who flies steps over (0x143be1614).
    pub wall: f64,
    /// The parts down of a way between which somebody who flies steps over a wall (0x1440d3a64 and 0x143baf338).
    pub downward: [f64; 2],
    /// How many times in a frame the highest point of a jump divides a move (+0x2a4, 0x142b2c560).
    pub peaks: usize,
    /// Shortest time after which that point counts (0x143be1610).
    pub soonest_peak: f64,
    /// Square of the level speed up to which somebody who falls has none (0x143de1d08).
    pub at_rest: f64,
    /// Least part up of a floor against which the keys of somebody who falls do nothing (0x143bb29b8).
    pub leans: f64,
    /// How far in front of something a capsule stops: as a distance on a way up to 1 and as a share of longer ones, but no more than 1.
    /// The second number is a share that always comes on top (0x143baf330 and 0x143bb29b8).
    pub back: [f64; 2],
    /// Square of the length of a way that counts as none (0x1443f7ec0).
    pub still: f64,
    /// Square of the length of a step that has no direction (0x143bb29a8).
    pub nothing: f64,
    /// Smallest part up that is not level, and also the shortest way and the shortest time of a step that count (0x143be1610).
    pub flat: f64,
    /// Part up from which a floor is level (0x143cbdad8).
    pub level: f64,
    /// Part up from which a floor does not lead a body along a ceiling (0x143db5478).
    pub upright: f64,
    /// The least, the usual and the highest distance above a floor (0x1443ea050, 0x1443ea054 and 0x143e0ca90).
    pub heights: [f64; 3],
    /// How much deeper than a step somebody who walks looks for a floor (0x1443ea058).
    pub deeper: f64,
    /// Shares of the straight part of a capsule by which it is lower at each end while it looks for a floor (0x1443ea040 and 0x143c289d0).
    pub shrinks: [f64; 2],
    /// How much farther down than up a step is looked for (0x1443ea060).
    pub lower: f64,
    /// Part up of the direction out of a wall below which nobody steps over it to a place without a floor (0x143e16918).
    pub against: f64,
    /// How far a body moves away from a second side that is the same as the first one.
    pub apart: f64,
    /// Shortest way along a direction for which it slides a second time (0x143bb29b8).
    pub worth: f64,
    /// Shortest time of a move (0x143d69634).
    pub shortest: f64,
    /// Part of the time that is left which a move takes at most if it is not the last one.
    pub half: f64,
    /// The longest time of a move (+0x29c, 0x142b2c560).
    pub longest: f64,
    /// How many moves there are at most in a frame (+0x2a0).
    pub most: usize,
    /// Whether somebody who walks keeps his level speed on slopes and steps (the first bit of +0x38b).
    pub keeps_level: bool,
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
