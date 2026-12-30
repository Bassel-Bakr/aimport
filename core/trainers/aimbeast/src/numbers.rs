//! The numbers of this crate, which are in `constants/aimbeast.json` (docs/constants.md).

use constants::Numbers;
use serde::Deserialize;
use simulation::zones::gait::Blank;
use std::collections::BTreeMap;

/// All numbers of this crate.
pub static AIMBEAST: Numbers<All> = Numbers::new("aimbeast");

/// All numbers of this crate, by the module that uses them.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct All {
    /// Those of `body::growth`.
    pub body_growth: BodyGrowth,
    /// Those of `body::read`.
    pub body_read: BodyRead,
    /// Those of `body::write`.
    pub body_write: BodyWrite,
    /// Those of `common::blocks`.
    pub common_blocks: CommonBlocks,
    /// Those of `common::bodies`.
    pub common_bodies: CommonBodies,
    /// Those of `common::engine`.
    pub common_engine: CommonEngine,
    /// Those of `common::lifts`.
    pub common_lifts: CommonLifts,
    /// Those of `common::meshes`.
    pub common_meshes: CommonMeshes,
    /// Those of `common::room`.
    pub common_room: CommonRoom,
    /// Those of `common::steering`.
    pub common_steering: CommonSteering,
    /// Those of `common::weapons`.
    pub common_weapons: CommonWeapons,
    /// Those of `crouch::read`.
    pub crouch_read: CrouchRead,
    /// Those of `crouch::player`.
    pub crouch_player: CrouchPlayer,
    /// Those of `crouch::tries`.
    pub crouch_tries: CrouchTries,
    /// Those of `crouch::write`.
    pub crouch_write: CrouchWrite,
    /// Those of `dash::rockets`.
    pub dash_rockets: DashRockets,
    /// Those of `dash::read`.
    pub dash_read: DashRead,
    /// Those of `dash::write`.
    pub dash_write: DashWrite,
    /// Those of `distance::search`.
    pub distance_search: DistanceSearch,
    /// Those of `distance::write`.
    pub distance_write: DistanceWrite,
    /// Those of `editing`.
    pub editing: Editing,
    /// Those of `editing::path`.
    pub editing_path: EditingPath,
    /// Those of `file::format`.
    pub file_format: FileFormat,
    /// Those of `file::parts`.
    pub file_parts: FileParts,
    /// Those of `flight::floors`.
    pub flight_floors: FlightFloors,
    /// Those of `flight::wings`.
    pub flight_wings: FlightWings,
    /// Those of `play::legs`.
    pub play_legs: PlayLegs,
    /// Those of `play::gaits`.
    pub play_gaits: PlayGaits,
    /// Those of `play::events`.
    pub play_events: PlayEvents,
    /// Those of `play::bursts`.
    pub play_bursts: PlayBursts,
    /// Those of `flight::read`.
    pub flight_read: FlightRead,
    /// Those of `flight::times`.
    pub flight_times: FlightTimes,
    /// Those of `flight::write`.
    pub flight_write: FlightWrite,
    /// Those of `jump::air`.
    pub jump_air: JumpAir,
    /// Those of `jump::boosts`.
    pub jump_boosts: JumpBoosts,
    /// Those of `jump::bounces`.
    pub jump_bounces: JumpBounces,
    /// Those of `jump::fuel`.
    pub jump_fuel: JumpFuel,
    /// Those of `jump::jetpack`.
    pub jump_jetpack: JumpJetpack,
    /// Those of `jump::leaps`.
    pub jump_leaps: JumpLeaps,
    /// Those of `jump::counts`.
    pub jump_counts: JumpCounts,
    /// Those of `jump::read`.
    pub jump_read: JumpRead,
    /// Those of `jump::tries`.
    pub jump_tries: JumpTries,
    /// Those of `map::build`.
    pub map_build: MapBuild,
    /// Those of `map::read`.
    pub map_read: MapRead,
    /// Those of `map::scenery`.
    pub map_scenery: MapScenery,
    /// Those of `map::shells`.
    pub map_shells: MapShells,
    /// Those of `movement::draws`.
    pub movement_draws: MovementDraws,
    /// Those of `movement::drifts`.
    pub movement_drifts: MovementDrifts,
    /// Those of `movement::read`.
    pub movement_read: MovementRead,
    /// Those of `movement::recordings`.
    pub movement_recordings: MovementRecordings,
    /// Those of `movement::restarts`.
    pub movement_restarts: MovementRestarts,
    /// Those of `movement::waiting`.
    pub movement_waiting: MovementWaiting,
    /// Those of `movement::write`.
    pub movement_write: MovementWrite,
    /// Those of `path::gates`.
    pub path_gates: PathGates,
    /// Those of `path::hops`.
    pub path_hops: PathHops,
    /// Those of `path::layers`.
    pub path_layers: PathLayers,
    /// Those of `path::read`.
    pub path_read: PathRead,
    /// Those of `path::track`.
    pub path_track: PathTrack,
    /// Those of `path::ways`.
    pub path_ways: PathWays,
    /// Those of `path::write`.
    pub path_write: PathWrite,
    /// Those of `play`.
    pub play: Play,
    /// Those of `reaction::hits`.
    pub reaction_hits: ReactionHits,
    /// Those of `reaction::jetpack`.
    pub reaction_jetpack: ReactionJetpack,
    /// Those of `reaction::knockback`.
    pub reaction_knockback: ReactionKnockback,
    /// Those of `reaction::replacement`.
    pub reaction_replacement: ReactionReplacement,
    /// Those of `reaction::tuning`.
    pub reaction_tuning: ReactionTuning,
    /// Those of `reaction::write`.
    pub reaction_write: ReactionWrite,
    /// Those of `read::list`.
    pub read_list: ReadList,
    /// Those of `score::factor`.
    pub score_factor: ScoreFactor,
    /// Those of `score::health`.
    pub score_health: ScoreHealth,
    /// Those of `score::systems`.
    pub score_systems: ScoreSystems,
    /// Those of `session::write`.
    pub session_write: SessionWrite,
    /// Those of `spawn::crowds`.
    pub spawn_crowds: SpawnCrowds,
    /// Those of `spawn::heights`.
    pub spawn_heights: SpawnHeights,
    /// Those of `spawn::player`.
    pub spawn_player: SpawnPlayer,
    /// Those of `spawn::points`.
    pub spawn_points: SpawnPoints,
    /// Those of `spawn::read`.
    pub spawn_read: SpawnRead,
    /// Those of `spawn::level`.
    pub spawn_level: SpawnLevel,
    /// Those of `spawn::sides`.
    pub spawn_sides: SpawnSides,
    /// Those of `spawn::slots`.
    pub spawn_slots: SpawnSlots,
    /// Those of `spawn::waves`.
    pub spawn_waves: SpawnWaves,
    /// Those of `spawn::write`.
    pub spawn_write: SpawnWrite,
    /// Those of `wall::looking`.
    pub wall_looking: WallLooking,
    /// Those of `wall::read`.
    pub wall_read: WallRead,
    /// Those of `wall::search`.
    pub wall_search: WallSearch,
    /// Those of `wall::slopes`.
    pub wall_slopes: WallSlopes,
    /// Those of `wall::turns`.
    pub wall_turns: WallTurns,
    /// Those of `wall::write`.
    pub wall_write: WallWrite,
    /// Those of `weapon::aiming::write`.
    pub weapon_aiming_write: WeaponAimingWrite,
    /// Those of `weapon::guns`.
    pub weapon_guns: WeaponGuns,
    /// Those of `weapon::read`.
    pub weapon_read: WeaponRead,
    /// Those of `weapon::write`.
    pub weapon_write: WeaponWrite,
    /// Those of `write::bots`.
    pub write_bots: WriteBots,
    /// Those of `write::map`.
    pub write_map: WriteMap,
    /// Those of `write::overhead`.
    pub write_overhead: WriteOverhead,
    /// Those of `zone::parts`.
    pub zone_parts: ZoneParts,
    /// Those of `zone::read`.
    pub zone_read: ZoneRead,
    /// Those of `zone::springs`.
    pub zone_springs: ZoneSprings,
    /// Those of `zone::walls`.
    pub zone_walls: ZoneWalls,
    /// Those of `zone::mirrors`.
    pub zone_mirrors: ZoneMirrors,
    /// Those of `zone::shoves`.
    pub zone_shoves: ZoneShoves,
    /// Those of `zone::route`.
    pub zone_route: ZoneRoute,
    /// Those of `zone::doors`.
    pub zone_doors: ZoneDoors,
    /// Those of `zone::things`.
    pub zone_things: ZoneThings,
    /// Those of `zone::movers`.
    pub zone_movers: ZoneMovers,
    /// Those of `zone::trapdoors`.
    pub zone_trapdoors: ZoneTrapdoors,
    /// Those of `zone::users`.
    pub zone_users: ZoneUsers,
    /// Those of `zone::arrivals`.
    pub zone_arrivals: ZoneArrivals,
    /// Those of `zone::write`.
    pub zone_write: ZoneWrite,
    /// Those of `common::places`.
    pub common_places: CommonPlaces,
}

/// The numbers of `body::growth`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyGrowth {
    /// Number of moments of a flight at which the sizes are compared.
    pub moments: usize,
    /// Shortest time in seconds of a change, because the game divides by it.
    pub shortest: f64,
    /// Parts of the way to the player after which the second change may start. The search begins with each.
    pub starts: [f64; 3],
    /// Step of the search at its start, as a share of each number.
    pub first_step: f64,
    /// Time in seconds of the last change of a bot that keeps its size at the end. It is longer than any run.
    pub for_good: f64,
    /// Step of the search at its end.
    pub last_step: f64,
}

/// The numbers of `body::read`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyRead {
    /// Time in seconds after which a bot with a life time of 0 or less is gone.
    pub shortest_life: f64,
}

/// The numbers of `body::write`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyWrite {
    /// Radius in centimetres of a ball with the size 1, and half the length of such a
    /// box.
    pub body_radius: f64,
    /// Radius of the body of a capsule with the size 1.
    pub capsule_radius: f64,
    /// Height of the straight part of a capsule with the size 1.
    pub capsule_length: f64,
    /// Radius of a head with the size 1.
    pub head_radius: f64,
    /// Distance between the top of a capsule and the bottom of its head for each size 1
    /// of the body, if the offset of the head is 1 (docs/porting-open-questions.md,
    /// question 7).
    pub head_step: f64,
    /// Smallest size of a capsule's straight part that a known file has.
    pub shortest: f64,
    /// Time in seconds after which a bot regains health again. It is so short that the health changes
    /// evenly.
    pub health_interval: f64,
    /// Time in seconds after a hit in which a bot gains no health.
    pub hit_pause: f64,
}

/// The numbers of `common::blocks`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommonBlocks {
    /// Share of the width that is empty in the game's round wall.
    pub hole: f64,
}

/// The numbers of `common::bodies`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommonBodies {
    /// Radius of every player.
    pub player_radius: f64,
    /// Half the height of the player in centimetres.
    pub half_player: f64,
    /// How far the player's eyes are above the middle of the body.
    pub eye_height: f64,
    /// Radius of the cylinder that looks as large as a human body without its head
    /// (docs/porting-followup.md, C-091).
    pub human_radius: f64,
    /// Height of a human body without its head.
    pub human_height: f64,
    /// Radius and half of the height of the capsule with which a human body moves.
    pub human_mover: [f64; 2],
    /// The steepest floor in degrees on which the game lets anybody walk, whatever a file says (0x142a0a530).
    pub steepest: f64,
}

/// The numbers of `common::engine`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommonEngine {
    /// How the world of the game pulls down whatever has the gravity 1, in cm/s² (docs/porting-followup.md, C-096).
    pub world: f64,
    /// Delay in seconds that nobody notices, because it is about one frame long.
    pub frame: f64,
}

/// The numbers of `common::lifts`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommonLifts {
    /// Number of jumps in the air from which on a bot never runs out of them. No known file has
    /// a number between 10 and 1000.
    pub endless: u32,
    /// Shortest time in seconds between two decisions to jump that a known file has.
    pub shortest_jump: f64,
    /// Largest difference between equal chances or times.
    pub rounding: f64,
}

/// The numbers of `common::meshes`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommonMeshes {
    /// Number of flat sides that stand for a quarter of a circle.
    pub sides: u32,
    /// How many of them the quarter of a cone has in the game.
    pub cone_sides: u32,
}

/// The numbers of `common::room`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommonRoom {
    /// Gap in centimetres between a character and what is above or below.
    pub gap: f64,
    /// How deep in centimetres a character may be in the ground and is still raised
    /// out of it.
    pub deepest: f64,
    /// Steps in centimetres from a point that can be just inside the side of a wall.
    pub beside: [[f64; 2]; 5],
}

/// The numbers of `common::steering`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommonSteering {
    /// Smallest share of its friction on the ground that a bot keeps, so that it still stops there.
    pub least: f64,
    /// How often the interval with the friction on the ground is cut in half.
    pub halvings: usize,
    /// Lowest friction that slows somebody, compared to the acceleration.
    pub noticed: f64,
}

/// The numbers of `common::weapons`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommonWeapons {
    /// Shortest time between two shots.
    pub shortest_interval: f64,
    /// Speed in centimetres per second that a hit adds for each 1 in a record.
    pub push: f64,
}

/// The numbers of `crouch::read`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrouchRead {
    /// Seconds that a bot takes to go down or up, by the timeline `CrouchTL`.
    pub time: f64,
    /// Whether that way begins and ends slowly.
    pub is_smooth: bool,
}

/// The numbers of `crouch::player`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrouchPlayer {
    /// How far the camera of a player goes down in cm.
    pub way: f64,
    /// How long that takes in seconds, by the timeline `Crouch_TL`.
    pub time: f64,
    /// How long a blink of a player takes in seconds.
    pub blink: f64,
}

/// The numbers of `crouch::tries`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrouchTries {
    /// Shortest interval in seconds of a new bot. Its timer is about as short if the interval allows
    /// that, and at least 0.03 s.
    pub shortest: f64,
    /// Rest in seconds of the time of a new bot after its last try. It keeps a bot down that always
    /// succeeds, even if a frame is late.
    pub rest: f64,
    /// Number of equal parts of a range of times whose middles stand for all of it.
    pub parts: u32,
    /// Part of the time between two tries that only comes from rounded numbers.
    pub rounding: f64,
}

/// The numbers of `crouch::write`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrouchWrite {
    /// Seconds by which the event that brings the own speed back comes later than the one before it, which its
    /// timer may delay by a frame twice as often.
    pub delay: f64,
    /// Shortest time for which a bot can keep each of two speeds by events.
    pub shortest_turn: f64,
}

/// The numbers of `dash::rockets`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DashRockets {
    /// How many shots at the ground are compared, from the feet to the end of their reach.
    pub tries: u32,
}

/// The numbers of `dash::read`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DashRead {
    /// First version of a bot that draws the time of each blink.
    pub drawn_time: f64,
}

/// The numbers of `dash::write`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DashWrite {
    /// Distance in centimetres before the end of its way at which the game stops a blink.
    pub gap: f64,
}

/// The numbers of `distance::search`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DistanceSearch {
    /// Limits of these numbers.
    pub limits: [[f64; 2]; 5],
    /// How much worse than its parent a child may be in the first part of the test.
    pub hopeless: f64,
    /// Number of the best settings that are compared again.
    pub finalists: usize,
    /// Number of runs of that comparison.
    pub last_runs: u64,
    /// How much closer to the player the far end of the distance may be in a room, as shares of the way that the bot
    /// has there. At a wall, it only turns around if it gets beyond that end.
    pub closer: [f64; 4],
    /// Gap to the source in the room up to which the settings without walls stay. Chance alone gives up to half of it.
    pub fits: f64,
    /// Share of the gap in the room that other settings may have at most to replace those of the search where no wall is in
    /// the way.
    pub clearly: f64,
    /// The first run of that comparison, which the search has not seen.
    pub last: u64,
    /// Number of settings, of generations and of runs of a usual and of a thorough search.
    pub sizes: [[usize; 3]; 2],
}

/// The numbers of `distance::write`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DistanceWrite {
    /// Time in seconds after which a bot that left its distance decides again.
    pub notice: f64,
    /// Time in seconds of each way of a bot that has none of its own, so that it stops once it is back in its distance.
    pub last_way: f64,
    /// Friction from which on a bot can stop, instead of sliding on.
    pub least_friction: f64,
}

/// The numbers of `editing`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Editing {
    /// Most files that a scenario may need.
    pub most_files: usize,
    /// Most movement profiles of a bot.
    pub most_profiles: f64,
}

/// The numbers of `editing::path`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditingPath {
    /// How far a track may pass a corner of its path, as a share of the size of the path.
    pub most_missed: f64,
    /// Most tracks that are kept.
    pub most_known: usize,
    /// Fewest points of a path. With two of them, it would be a movement to and fro.
    pub fewest: usize,
}

/// The numbers of `file::format`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileFormat {
    /// Most structs that may be nested in each other. Known files nest two.
    pub max_depth: usize,
}

/// The numbers of `file::parts`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileParts {
    /// Longest part of a scenario's name in the name of another file.
    pub scenario_characters: usize,
    /// Longest part of a profile's name in the name of its file.
    pub profile_characters: usize,
}

/// The numbers of `flight::wings`: how far the bots of old versions of the game look for a floor and a ceiling, as multiples
/// of the size of the part of the body from which they look.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlightWings {
    /// From a capsule.
    pub capsule: f64,
    /// From a ball or a box.
    pub other: f64,
}

/// The numbers of `play::legs`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayLegs {
    /// The version from which on a bot that must take another direction after a rest draws it with one try.
    pub draws_from_rest: f64,
}

/// The numbers of `play::events`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayEvents {
    /// How many events of a scenario can have a timer, because the spawner only has functions for so many (`Event_Timer_1` to `Event_Timer_10`).
    pub timers: usize,
}

/// The numbers of `play::gaits`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayGaits {
    /// How far from its middle the places are to which a bot walks.
    pub marker: f64,
    /// How far behind such a place a bot looks that has no player to look at (0x144d75068 in the program).
    pub beyond: f64,
    /// Up to how many degrees of each of its angles a controller does not turn its bot (0x14431eed0 in the program).
    pub still: f64,
    /// How far the eyes of a bot are above its middle for its controller (0x142e96710 and 0x142e89480 in the program).
    pub eyes: f64,
    /// How near on the level such a place has to be so that a bot is there: the radius of the capsule in the template of `AB_M_BOT` (40) times 0.1 (0x1433d064f).
    pub near: f64,
    /// How far above or below the feet of a bot it can be then, as a part of half of its height (0x1433ada27).
    pub tall: f64,
    /// The square of a way, or of the level part of a direction, below which that counts as none (0x143bbe774).
    pub nothing: f64,
    /// How long a new bot stands before it takes its first direction.
    pub first: f64,
    /// After how many frames a bot chooses its place again.
    pub frames: f64,
    /// After which time a bot with a recorded movement tries to stop, to crouch and to jump.
    pub recorded_timer: f64,
    /// The square of the last bit that a size goes at once.
    pub close: f64,
    /// The body that a bot has before its first life.
    pub blank: Blank,
}

/// The numbers of `play::bursts`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayBursts {
    /// The version from which on a bot that leaps or blinks away from a wall keeps the other part of its direction.
    pub keeps_own_way: f64,
    /// How much a blink in two directions at once leads ahead or back in a file that does not say it.
    pub usual_part: f64,
    /// The version from which on the direction of a blink is turned up or down before its length is drawn.
    pub tilts_first: f64,
    /// The version from which on a blink that a wall ends takes less time.
    pub is_shortened: f64,
    /// The version from which on blinks in two directions at once are as long as others.
    pub is_even: f64,
    /// The version from which on the time of a blink can be drawn.
    pub drawn_time: f64,
}

/// The numbers of `flight::floors`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlightFloors {
    /// The first version of the game whose bots look as far as their ranges say.
    pub exact_looks: f64,
    /// Part of the free height in which a bot has to gain its speed and lose it again.
    pub used: f64,
    /// Longest time in seconds between two looks: a single frame of a computer that stutters, whatever its frame rate is
    /// otherwise. The game looks for a floor and a ceiling once in a frame. A bot that passes its whole range in one frame flies out
    /// of the map and never comes back, which cannot happen to that of the source. So this is no copy of a stutter, but room
    /// for one (docs/porting-followup.md, C-076).
    pub frame: f64,
    /// How many centimetres more a bot looks up and down that waits at a ceiling and a floor. It stops 2 cm before them. Things that are not higher than that
    /// above a floor belong to it.
    pub margin: f64,
}

/// The numbers of `flight::read`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlightRead {
    /// Acceleration of bots that events move up and down.
    pub event_acceleration: f64,
    /// Acceleration of bots that get their whole speed at once.
    pub at_once: f64,
    /// Speed at which a flying bot has its whole acceleration if that depends on the speed.
    pub speed_of_whole: f64,
}

/// The numbers of `jump::fuel`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JumpFuel {
    /// How many seconds of runs are played at least.
    pub played: f64,
    /// How many seconds are flown at least to know a mean height.
    pub flown: f64,
    /// How often the room for the chance of the jump key is halved.
    pub halvings: usize,
    /// Number with which the random numbers of these runs begin.
    pub seed: u64,
    /// For how many seconds a jetpack has to last to count as one that never ends.
    pub endless: f64,
}

/// The numbers of `flight::times`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlightTimes {
    /// Seconds of a frame in which it is played by the rules of the game, as with many frames in a second.
    pub frame: f64,
    /// In how many of its first places a flying bot is played.
    pub places: usize,
    /// How often it is played in each by the rules of the game.
    pub runs: u64,
    /// How often it is played in each with each of the times that are tried.
    pub tries: u64,
    /// For how many seconds at most.
    pub seconds: f64,
    /// Shortest life in seconds of a bot whose room matters. One that dies earlier rarely gets to a floor or a ceiling.
    pub shortest: f64,
    /// How many seconds are between two looks at how high it is.
    pub look: f64,
    /// Which share of these heights is left out at the lower and at the upper end to say how far apart they are.
    pub ends: f64,
    /// Number of ways that are enough to know how it flies.
    pub fewest: usize,
    /// Factors for the mean time of its ways that are tried.
    pub factors: Vec<f64>,
    /// Halves of the ranges of the times as shares of their mean that are tried.
    pub spreads: Vec<f64>,
    /// How much more like the game a flight must be, as a share, until it does not keep the times of the file.
    pub better: f64,
}

/// The numbers of `flight::write`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlightWrite {
    /// How many cm/s² a flying body loses for each part of friction in the air while it presses no key.
    pub air_braking: f64,
    /// Shortest time in seconds in which a flying bot stops, and which it flies up or down.
    pub shortest: f64,
    /// How long a frame of the game may be in seconds until its length may change how a flying bot turns around.
    pub long_frame: f64,
    /// Which share of its speed a flying bot may gain in such a frame because its brakes are stronger than its engine.
    pub most_jump: f64,
    /// Share of its speed that a flying bot has to keep in a pause, so that the pause is a part of the way before it.
    pub drifting: f64,
}

/// The numbers of `jump::air`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JumpAir {
    /// Share of its time that a bot with a jetpack is taken to be in the air, because it only
    /// comes down to the ground now and then.
    pub with_jetpack: f64,
}

/// The numbers of `jump::boosts`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JumpBoosts {
    /// Version of a movement profile from which on it has one time between two tries to jump on the
    /// ground, which starts at each landing, and another one in the air.
    pub two_timers: f64,
    /// Version from which on the one on the ground is between two ends.
    pub drawn_timer: f64,
}

/// The numbers of `jump::jetpack`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JumpJetpack {
    /// Number of jumps in the air of a bot that never runs out of them, as files have it.
    pub always: u32,
    /// Highest speed that stands for none.
    pub no_limit: f64,
}

/// The numbers of `jump::leaps`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JumpLeaps {
    /// Time in seconds from the jump at the start of a leap until it sets the speed.
    pub delay: f64,
}

/// The numbers of `jump::bounces`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JumpBounces {
    /// For how many seconds such a bot holds its jump key until it holds it again.
    pub held: f64,
}

/// The numbers of `jump::counts`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JumpCounts {
    /// How many ends of timers and landings are played to count jumps, first few to get close fast and then more of them. More make the
    /// result more exact and the conversion slower.
    pub events: [usize; 3],
    /// After how many rounds without an improvement the search for the interval of a key ends. A slightly longer interval can lead to more jumps
    /// if a flight lasts about as long as some whole intervals, so the first such round is not the end yet.
    pub worse_rounds: usize,
}

/// The numbers of `jump::read`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JumpRead {
    /// How often the intervals and the chances to hold the key are found anew, because each movement
    /// profile needs those of the others. They hardly change any more after a few times.
    pub rounds: usize,
}

/// The numbers of `jump::tries`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JumpTries {
    /// Intervals of the neutral scenario that one try to jump stands for if the key must be released.
    pub intervals: f64,
    /// Highest chance of a try to jump if the key must be released.
    pub most: f64,
}

/// The numbers of `map::build`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapBuild {
    /// Widths of the boxes that fill the tip of an invisible cone, as shares of its own. The sides leave
    /// a hole there that is smaller than the first one.
    pub tip: [f64; 7],
}

/// The numbers of `map::read`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapRead {
    /// The lowest and the highest corner of the mesh of a picture, which stops everything (`Image_Block_SM`).
    pub picture: [[f64; 3]; 2],
}

/// The numbers of `map::scenery`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapScenery {
    /// Number of directions in which somebody leaves a place.
    pub directions: usize,
    /// Most places from which somebody goes on in all directions.
    pub most_starts: usize,
    /// Number of places on the ways from a place where somebody turns.
    pub turns: usize,
    /// Share of the way to an obstacle after which somebody turns.
    pub turn: f64,
    /// Distance in centimetres that stands for a way without an end.
    pub far: f64,
    /// Room in centimetres that a bot needs behind its middle.
    pub behind: f64,
    /// Gap in centimetres that still counts as no gap.
    pub rounding: f64,
    /// Most places at which the player may aim if they are not spawn points.
    pub most_aims: usize,
}

/// The numbers of `map::shells`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapShells {
    /// Thickness in centimetres of the sides of a shell.
    pub plate: f64,
    /// Difference in centimetres that does not matter.
    pub tiny: f64,
    /// Share of a length that does not matter.
    pub tiny_share: f64,
    /// Highest strip in centimetres of a shell's side. No character fits through
    /// the gaps that are left where strips meet a slope.
    pub strip: f64,
    /// Fewest and most strips of a shell's side.
    pub strips: [f64; 2],
    /// Highest cosine between the directions of two sides that are opposite to each other.
    pub opposite: f64,
    /// How far beside an edge a line still crosses it, as a share of its length.
    pub rim: f64,
    /// Scale of a wedge that is 1 cm long.
    pub block: f64,
}

/// The numbers of `movement::drifts`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovementDrifts {
    /// For how many seconds it holds its key, which is longer than any run.
    pub held: f64,
}

/// The numbers of `movement::draws`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovementDraws {
    /// How long a direction without a time lasts, in seconds. The timer of the game never ends it, so this is longer than any run.
    pub lasting: f64,
}

/// The numbers of `movement::read`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovementRead {
    /// Share of all weights from which on that of a direction makes it the first one.
    pub sure: f64,
    /// Version of the game from which bots have their own factor for the way back.
    pub two_factors: f64,
}

/// The numbers of `movement::recordings`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovementRecordings {
    /// Number of steps that the game plays in a row from a random place.
    pub run: usize,
    /// Seconds from one question whether a player jumps whom a recording moves to the next (`AB_C_Trainer` 51437).
    pub jump_try: f64,
}

/// The numbers of `movement::restarts`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovementRestarts {
    /// How long the real one lasts, which is longer than any run.
    pub endless: f64,
    /// Largest share by which a time of a file may be off, because its numbers are less exact.
    pub inexact: f64,
}

/// The numbers of `movement::waiting`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovementWaiting {
    /// Most events that a bot can have.
    pub most: usize,
}

/// The numbers of `movement::write`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovementWrite {
    /// Weight of left and right if the first direction ahead or back is known. The game divides the weights
    /// of ahead and back by the sum of all four, and those of left and right only by their own.
    pub light: f64,
    /// Seconds that a run usually lasts.
    pub usual_run: f64,
    /// Seconds after which a bot that rests chooses its next direction.
    pub rest: f64,
}

/// The numbers of `path::gates`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathGates {
    /// Drift in centimetres from the path that the check allows, which is also half the width and height of
    /// a gate.
    pub allowed: f64,
    /// Thickness in centimetres of a gate along the way to it.
    pub thickness: f64,
    /// Shortest way in centimetres between two pads.
    pub spacing: f64,
    /// Fewest frames a second, during each of which the bot must not cross a whole pad.
    pub slowest_frames: f64,
    /// Share by which the time of a frame varies in the check.
    pub jitter: f64,
    /// How far the wave of the uneven frames goes on with each one, in radians.
    pub wave: f64,
}

/// The numbers of `path::hops`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathHops {
    /// Seconds of the shortest hop. The game counts a life in whole frames, and this is a whole number of them at 120, 144, 240, 360, 480 and 960 frames a second.
    pub hop: f64,
    /// Seconds by which a life is shorter than its hop, so that rounding never costs another frame.
    pub early: f64,
    /// Most points along a path.
    pub most: usize,
}

/// The numbers of `path::layers`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathLayers {
    /// Most layers in depth of all tracks.
    pub most_layers: usize,
    /// Least distance of a layer to the player, as a share of that of the path.
    pub nearest: f64,
}

/// The numbers of `path::read`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathRead {
    /// Longest life time in seconds that stands for hops along a path.
    pub longest_hop: f64,
    /// Fewest spawn points of a path.
    pub fewest_points: usize,
}

/// The numbers of `path::track`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathTrack {
    /// Frames a second that the check plays.
    pub frames: [f64; 3],
    /// Most rounds that the check plays.
    pub most_rounds: f64,
    /// Pads before and after the last one that the bot touched, which the check looks at. Others are too far
    /// away to touch, because no track comes close to itself.
    pub near: usize,
    /// Gates before and after one that may come close to it, because they lead to it and away from it.
    pub neighbours: usize,
    /// Steps of the search for the nearest point of a way to a pad. The distance along a straight way is
    /// convex, so each step keeps two thirds.
    pub search: usize,
    /// Way in centimetres past the first point of a path at which the bot appears.
    pub start: f64,
    /// Depth in centimetres to which a body may be in something solid because of rounding.
    pub rounding: f64,
    /// Largest share of the turn at a gate by which a tuned gate aims to the inside of the bend.
    pub most_bend: f64,
}

/// The numbers of `path::ways`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathWays {
    /// Sharpest bend in degrees at a gate. At a sharper one, the bot would touch the gate before it again.
    pub sharpest: f64,
    /// Bend in degrees from which on a way turns back, which the layers resolve instead.
    pub reversal: f64,
    /// Most rounds of leaving out the points at sharper bends.
    pub most_cuts: usize,
    /// Distance in centimetres from a straight way within which a point gets no gate.
    pub straight: f64,
    /// Farthest that a track with gates only at bends may lie beside its path, in centimetres.
    pub beside: f64,
}

/// The numbers of `path::write`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathWrite {
    /// Most launch pads of all tracks.
    pub most_pads: usize,
    /// How many seconds of its way a bot may be beside its round. A game that only looks now and then whether it is at a waypoint turns it at other moments in each round.
    pub astray: f64,
}

/// The numbers of `play`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Play {
    /// How far behind the eyes the settings of the game let the camera be, and how far above them the point from which that counts (`Settings`).
    pub camera: [f32; 2],
    /// How far a bot looks up and down that says nothing about it.
    pub usual_height: f64,
    /// How close a body may not be to a spawn point when a bot appears there (`AI_Spawn` `IsAnyBotInRange?`).
    pub gate_room: f64,
    /// From which version of its file on a bot closes the spawn points around itself when it goes away, and not those around its own
    /// one (AB_M_BOT `Disable Spawn` 687).
    pub gates_around: f64,
    /// From which version of the character on blocks that kill or end the run do that to the player (AB_C_Trainer 6640).
    pub blocks_reach: f64,
    /// From which version of its weapon on what a bot shoots flies with its own gravity (`AB_Projectile` 180).
    pub tosses: f64,
    /// The acceleration upwards with which a bot aims if what it shoots has no gravity (`AB_Projectile` 7839).
    pub weightless: f64,
    /// How many degrees a strength of 1 turns the view up when the player is hit (AB_C_Trainer 28690, and `InputPitchScale` in `BaseGame.ini`).
    pub punch: f64,
    /// For how many seconds a hit turns it (AB_C_Trainer `Aimpunch_TL`).
    pub shakes: f64,
    /// How fast targets are at the start and at the end of a way, as parts of their mean speed, by the names of the
    /// ways that the game has for that.
    pub curves: BTreeMap<String, [f64; 2]>,
    /// The same for a bot without such a name.
    pub usual_curve: [f64; 2],
}

/// The numbers of `reaction::hits`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReactionHits {
    /// Real seconds that a player usually needs to aim at a new target.
    pub aiming: f64,
}

/// The numbers of `reaction::jetpack`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReactionJetpack {
    /// Top speed of a jetpack without a limit.
    pub no_limit: f64,
}

/// The numbers of `reaction::knockback`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReactionKnockback {
    /// Share of its time in the air from which a bot is hardly ever on the ground.
    pub nearly_always: f64,
    /// Part of its push that a bot gets if it only walks. In simulations, it then goes about as
    /// far as one that stays on the ground.
    pub lifted: f64,
    /// Control in the air of a bot that moves there as it does on the ground.
    pub full_control: f64,
}

/// The numbers of `reaction::replacement`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReactionReplacement {
    /// How far the jetpack starts from `Zone::middle` towards the place where a falling bot turns around
    /// as with the pushes. In simulations, going all the way is worse, and so is half of it
    /// (docs/porting-followup.md, C-010).
    pub correction: f64,
}

/// The numbers of `reaction::tuning`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReactionTuning {
    /// Number of runs that show how the bot moves with its pushes.
    pub source_runs: usize,
    /// Number of runs that decide between the best settings in the end.
    pub last_runs: usize,
    /// Number of the best settings that take part in that.
    pub finalists: usize,
    /// How far the best known settings of most targets still are from them.
    pub reachable: f64,
    /// The first runs of a search are so much fewer than all of them.
    pub first_part: usize,
    /// Settings whose cost in the first runs is higher than another one times this are hopeless.
    pub hopeless: f64,
    /// Seed of the runs with the pushes.
    pub source_seed: u64,
    /// Seed of the runs of the search.
    pub search_seed: u64,
    /// Seed of the last runs, of which the search has seen none.
    pub last_seed: u64,
    /// Makes the seeds of two runs that follow each other very different.
    pub spread: u64,
    /// Highest values that a first look at a bot tells apart: its speed and the time of a move.
    pub first_scales: [f64; 2],
    /// The same for all others, as multiples of the means in the first one.
    pub scales: [f64; 2],
    /// A speed with a gene from here on has no limit.
    pub endless: f64,
    /// The gene of the braking is that much higher than the braking, so that the lowest ones mean none.
    pub no_braking: f64,
    /// Lowest and highest genes, in the order of `Target::genes`.
    pub limits: [[f64; 2]; 14],
    /// Number of settings, of generations and of runs of a usual and of a thorough search.
    pub sizes: [[usize; 3]; 2],
    /// What such searches wait for something better. See `Size::patience`.
    pub patience: [f64; 2],
}

/// The numbers of `reaction::write`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReactionWrite {
    /// Number of delays that stand for all between the lowest and the highest one.
    pub delays: u32,
    /// Part of a quotient that only comes from rounded numbers.
    pub rounding: f64,
}

/// The numbers of `read::list`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadList {
    /// Most entries in the list of bots that are read. The longest known one has
    /// 188.
    pub most_bots: usize,
}

/// The numbers of `score::factor`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoreFactor {
    /// Powers of ten that can make points whole, smallest first.
    pub powers: [f64; 5],
    /// The highest factor for points, which is used if no lower one makes all of them whole.
    pub most: f64,
    /// Into how many parts a whole is divided when a factor is shown.
    pub shown: f64,
}

/// The numbers of `score::health`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoreHealth {
    /// Largest part of the bonus by which the penalties of a whole life may differ from it.
    pub nearly: f64,
}

/// The numbers of `score::systems`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoreSystems {
    /// Points for each second in which the player moves at full speed, in the distance system.
    pub per_second: f64,
    /// Seconds between two looks of the system that takes points away for movements (`T_HUD` 310).
    pub look: f64,
    /// Time in seconds between two checks of a movement system, as all known files have it.
    pub check: f64,
    /// How far points are from a whole number at most to count as one.
    pub whole: f64,
}

/// The numbers of `session::write`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionWrite {
    /// Distance from a whole second up to which a time limit only has a fraction
    /// because numbers are rounded. The game keeps about six digits.
    pub rounding_error: f64,
}

/// The numbers of `spawn::crowds`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnCrowds {
    /// Most spawn points for bots. The largest known map has 1,887.
    pub most_points: usize,
    /// Most spawn points for bots if each place is a single point, which no grid divides.
    pub most_single: usize,
    /// Points that an area gets at least if there are not too many then.
    pub fewest: usize,
    /// Smallest distance in centimetres between the points that stand for an area.
    pub closest: f64,
    /// Distance in centimetres between the player and the bots in a map that has no
    /// place for them.
    pub in_front: f64,
    /// How much wider the next grid is if one has too many places.
    pub wider: f64,
}

/// The numbers of `spawn::heights`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnHeights {
    /// Highest distance between the target of a bot and its body for which hits push it as if it
    /// were on the ground.
    pub on_ground: f64,
    /// How far in centimetres the game looks for the ground below a spawn point.
    pub deepest: f64,
    /// Most places that the bots may have together.
    pub most_places: usize,
}

/// The numbers of `spawn::player`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnPlayer {
    /// Room in centimetres to each side of the way on which zones throw the player. The new body is wider, so it
    /// turns around a bit elsewhere than the old one.
    pub aside: f64,
    /// Distance in centimetres that a player may fall who cannot walk.
    pub highest_fall: f64,
}

/// The numbers of `spawn::points`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnPoints {
    /// Longest time in seconds for which the player still looks at the place of the last bot if there
    /// are others.
    pub looks_on: f64,
    /// How far outside of a radius a point still counts, as a share of it.
    pub rim: f64,
}

/// The numbers of `spawn::read`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnRead {
    /// Time in seconds that nobody notices. A spawn point that is blocked for no
    /// longer is always free.
    pub frame: f64,
}

/// The numbers of `spawn::level`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnLevel {
    /// From when on a spawn point looks straight up or down, as the sine of the angle. The engine draws the same line for its angles.
    pub vertical: f64,
}

/// The numbers of `spawn::sides`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnSides {
    /// Most points to which the turns of a place lead that have the same ones. The game goes through all teleporters of a map each time that somebody gets into one.
    pub most_points: usize,
    /// Distance in centimetres between two hidden teleporters, and between them and everything else in the map.
    pub apart: f64,
    /// The shortest time in seconds after which a bot comes back. A teleporter opens again 0.1 s after somebody has left it, and the spawner looks for bots that are missing every 0.02 s.
    pub opens: f64,
}

/// The numbers of `spawn::slots`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnSlots {
    /// Most kinds of bots with places of their own. Each more lets all of them wait longer, and more were not played.
    pub most_kinds: usize,
    /// Seconds after which the event goes on to the next entry of the list.
    pub step: f64,
    /// Shortest time in seconds for which a place stays closed after its bot has died. By then, the spawner has come to an entry without a place since that bot appeared: `step`, and the 0.02 s after which it looks again.
    pub least: f64,
    /// How far before a bot that runs at the player its launch pad is, in centimetres.
    pub gap: f64,
}

/// The numbers of `spawn::waves`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnWaves {
    /// Longest delay in seconds that nobody notices.
    pub noticed: f64,
}

/// The numbers of `spawn::write`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnWrite {
    /// Scale of every spawn point in a known file.
    pub marker_scale: f64,
    /// Radius in centimetres of a ball whose size does not change.
    pub marker_radius: f64,
    /// Time in seconds for which spawn points near a bot are blocked. The game looks
    /// for a free one every 0.02 seconds, and 0 would block a point for ever.
    pub blocked: f64,
    /// Time in seconds in which the game notices that a bot died and looks for a free point, with some
    /// to spare.
    pub notices: f64,
}

/// The numbers of `wall::looking`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WallLooking {
    /// Time in seconds from the moment in which the bot sees a wall until it turns around, unless its whole range does that.
    pub before_turn: f64,
    /// Time in seconds from there until it looks again.
    pub after_turn: f64,
}

/// The numbers of `wall::read`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WallRead {
    /// The ranges of a bot that says nothing about them.
    pub usual_range: f64,
    /// Its share.
    pub usual_share: f64,
}

/// The numbers of `wall::search`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WallSearch {
    /// How many of the last gaits, which are the fastest, only the judge tries.
    pub fastest: usize,
    /// How many choices are compared again if there are more of them, so that chance does not decide.
    pub finalists: usize,
    /// How many of the best choices are judged at the end as the player sees them.
    pub judged: usize,
    /// How many times more runs there are up to the end of the second comparison.
    pub longer: u64,
    /// How much smaller the gap has to be with other times, a stronger control in the air or a higher speed than
    /// with the own ones of the bot, so that chance does not decide about them.
    pub clearly: f64,
}

/// The numbers of `wall::slopes`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WallSlopes {
    /// Smallest part of a direction in another one that is the same.
    pub same: f64,
    /// The first version of the game whose bots look as far for walls as their ranges say. Older ones have a
    /// fixed end of their look.
    pub exact_looks: f64,
    /// Longest way in centimetres that a bot gets to slow down before a wall.
    pub longest_stop: f64,
}

/// The numbers of `wall::turns`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WallTurns {
    /// Range in which a bot looks for walls, as a share of its radius. A round body that moves ahead and to
    /// the side at once is 0.41 of its radius from a wall when it touches the wall.
    pub range: f64,
    /// More ranges for a bot that walls throw back in the source, and for a thorough search. They hardly help
    /// any other bot and take three times as long.
    pub wide: [f64; 3],
    /// The ranges to the sides, and those ahead and back, for a bot that others push away from walls.
    pub pushed: [f64; 8],
    /// How many times stronger its control in the air can be.
    pub strengths: [f64; 4],
    /// How many times faster it can be if others push it.
    pub speeds: [f64; 8],
    /// Number of runs with which settings are compared, and with which a thorough search does it.
    pub runs: [u64; 2],
}

/// The numbers of `wall::write`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WallWrite {
    /// The share with which the whole range turns the bot around at once. All others have a delay.
    pub whole: f64,
}

/// The numbers of `weapon::aiming::write`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponAimingWrite {
    /// Number of a point for a place whose angle has a tangent of 1.
    pub place: f64,
    /// Largest angle of a bullet off the crosshair, which keeps its tangent small.
    pub widest: f64,
    /// Units of a point of a recoil pattern for each degree.
    pub per_degree: f64,
    /// Time that a turn or the way back takes at a speed of 1.
    pub turn: f64,
    /// Shortest time that a turn or the way back gets.
    pub shortest_turn: f64,
    /// Largest part of the time between two shots that a turn takes, so that the next shot never cuts it
    /// off.
    pub part_of_interval: f64,
    /// Factor of the time between two shots until the way back starts, if it must not start while the
    /// player goes on shooting.
    pub after_interval: f64,
    /// Part of the recoil from which on the view follows all of it.
    pub most: f64,
    /// Part of the recoil that the view follows if bullets fly by more than the view turns.
    pub half: f64,
}

/// The numbers of `weapon::guns`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponGuns {
    /// Chance of a shot to hit in every known file, for a bot whose chance is not known.
    pub usual_chance: f64,
}

/// The numbers of `weapon::read`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponRead {
    /// Radius of a projectile with a scale of 1. Its ball looks as big as it is.
    pub projectile_radius: f64,
    /// Damage of a weapon without a file, which is the health of a new bot.
    pub plain_damage: f64,
    /// Version of a weapon from which it takes another time to reload each time, as files store it.
    pub reload_range: f64,
}

/// The numbers of `weapon::write`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponWrite {
    /// Number that Aimbeast divides a spread by to get degrees.
    pub spread_per_degree: f64,
}

/// The numbers of `write::bots`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WriteBots {
    /// Delay in seconds from which a bot never comes back within a run.
    pub never: f64,
}

/// The numbers of `write::overhead`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WriteOverhead {
    /// The widest field of view that the settings of the game allow (`FOV_Spin` in `Settings`).
    pub widest: f64,
    /// How far the corners of two solids may be apart that are the same wall, in centimetres.
    pub same: f64,
    /// How much the upper side of a wall may lean, as the cosine of the angle, so that its copy gets wider.
    pub upright: f64,
    /// How thin a copy of a wall becomes at most, in centimetres.
    pub thinnest: f64,
}

/// The numbers of `write::map`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WriteMap {
    /// Depth in centimetres below the lowest body from which on a block does not count. Some maps have
    /// walls that go down for kilometres, and only what is near the bodies can be in the way of a shot.
    pub deepest: f64,
    /// Depth in centimetres below 0 that does not matter, because numbers are rounded.
    pub rounding: f64,
}

/// The numbers of `zone::parts`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneParts {
    /// How fast the parts of a zone grow until there are not too many.
    pub growth: f64,
    /// Share of the radius of a body by which the parts of a zone end before their neighbours begin. Then a
    /// body always touches one of them, and seldom another one.
    pub apart: f64,
}

/// The numbers of `zone::read`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneRead {
    /// First version of character files with which a recording can stop the player.
    pub stopping_player: f64,
    /// After how many times the length of a frame a recording takes the direction and the turn of the player anew.
    pub led_frames: f64,
    /// Speed in cm/s of everybody who gets out of a teleporter that takes away the own speed.
    pub gate_speed: f64,
    /// Seconds for which a teleporter stays closed after somebody left it.
    pub gate_pause: f64,
    /// Lowest weight of a way out.
    pub least_weight: f64,
    /// First version of maps in which the random angles of launch pads turn the throw.
    pub turned_angles: f64,
    /// Speed in cm/s to the side for each degree of these angles in older maps.
    pub angle_speed: f64,
}

/// The numbers of `zone::springs`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneSprings {
    /// How long the player may stand before each jump at most, as a part of the time between two tries to jump. The first try comes after half of that on average, so a jump without any wait is nearer below half of that.
    pub soon: f64,
    /// How wide the launch pad is, in centimetres.
    pub width: f64,
    /// How high it is above the floor. The player is thrown up that much earlier.
    pub height: f64,
}

/// The numbers of `zone::walls`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneWalls {
    /// Which part of all rebounds a wall needs at least to get launch pads.
    pub least: f64,
    /// By how many degrees the directions away from a wall may differ.
    pub angle: f64,
    /// By how many centimetres the places at a wall may be nearer or farther.
    pub apart: f64,
    /// How thick and how high each launch pad is, in centimetres.
    pub thickness: f64,
}

/// The numbers of `zone::mirrors`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneMirrors {
    /// Which part of all moments a place needs at least to get a launch pad.
    pub least: f64,
    /// Which part of them all these places need together.
    pub whole: f64,
    /// By how many degrees the ways after that may differ at the same wall.
    pub angle: f64,
    /// How far above the head of a player on the ground the launch pad begins, and how high it is at least, in centimetres.
    pub above: f64,
    /// How thick it is.
    pub thickness: f64,
    /// How far it reaches along the wall.
    pub wide: f64,
}

/// The numbers of `zone::shoves`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneShoves {
    /// How often a player bounces in the calculation of the mean speeds.
    pub draws: u32,
    /// Where its random numbers begin, so that every conversion finds the same speeds.
    pub seed: u64,
    /// How thick a launch pad in front of a wall is at least, and how large the one is where the player begins, in centimetres.
    pub thinnest: f64,
    /// Bots whose radius is smaller than this, in centimetres, are nothing to shoot at.
    pub thin: f64,
    /// How far before a wall the player turns at least, in centimetres.
    pub before: f64,
    /// Bots that die by themselves sooner than this, in seconds, are nothing to shoot at.
    pub brief: f64,
}

/// The numbers of `zone::route`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneRoute {
    /// How large the launch pads and the teleporters at a bend are, in centimetres.
    pub spot: f64,
    /// A player who is slower than this, in cm/s, gets no teleporter at a bend, because it would take them too long to the launch pad behind it.
    pub slowest: f64,
    /// How far behind a teleporter that launch pad is, in centimetres.
    pub behind: f64,
    /// By which share a player may be faster or slower than in the source to be at the next bend in time.
    pub faster: f64,
    /// How far a launch pad behind a teleporter is from all other parts of the way at least, in centimetres.
    pub clear: f64,
    /// How much a point of the body has to look ahead to be the first that touches something: the cosine of the angle between both.
    pub least_ahead: f64,
    /// The same for a launch pad behind a teleporter, for the way before it and the one after it. The body is round, so with less it would slide past the pad.
    pub least_between: f64,
    /// How far from the middle of the body the first launch pad is, as a share of the radius of the body.
    pub inside: f64,
    /// After how many seconds a way that is still in no wall has none.
    pub longest: f64,
    /// How often the search for that wall halves this time.
    pub halves: usize,
    /// How many points there are around the body.
    pub turns: usize,
    /// The rows of these points: how high the middle of the round part is, as a share of the straight half of the body, and by how many degrees they look up.
    pub rows: Vec<[f64; 2]>,
}

/// The numbers of `zone::doors`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneDoors {
    /// How deep a way out is, in centimetres.
    pub deep: f64,
    /// How wide it is.
    pub wide: f64,
    /// How far its middle is behind the place where the player arrives.
    pub behind: f64,
    /// How much larger the block around it is that keeps the player away.
    pub around: f64,
}

/// The numbers of `zone::things`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneThings {
    /// Height of the middle of the box of a launch pad above its place, at scale 1.
    pub pad_middle: f64,
}

/// The numbers of `zone::movers`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneMovers {
    /// Half the width that a moving block has at least, in centimetres.
    pub thinnest: f64,
    /// Seconds between two ends of the timer of a block that goes on as soon as it has arrived.
    pub often: f64,
    /// How many seconds a moving block may stand still at first where it turns.
    pub patience: f64,
    /// How many seconds earlier than its timer a moving block arrives. That has to be more than two frames.
    pub spare: f64,
    /// By how many seconds the first ways of a moving block may miss its second turn.
    pub uneven: f64,
    /// In how many steps it goes to its first turn at most.
    pub steps: usize,
    /// How far below the floor a moving block is while another one stands in for it, in centimetres.
    pub sunk: f64,
    /// By how many centimetres a plate may differ from a square and from its thickness, because files have 32 bits.
    pub even: f64,
    /// How thick the plate on the floor is that shows how wide something deadly looks, in centimetres.
    pub plate: f64,
    /// How high the block above it reaches that ends the run.
    pub high: f64,
    /// How far the body of a player who walks is above the floor: the middle of what the engine allows (`MIN_FLOOR_DIST` and `MAX_FLOOR_DIST` of `UCharacterMovementComponent`).
    pub floats: f64,
    /// How far something else stays away from such a block.
    pub gap: f64,
    /// The radius that a bot has at least that the player has to touch, so that somebody sees it.
    pub smallest: f64,
}

/// The numbers of `zone::trapdoors`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneTrapdoors {
    /// How wide a trapdoor is in centimetres. The player has to be locked in on less than that.
    pub width: f64,
    /// How thick it is.
    pub thick: f64,
    /// Distance between it and the teleporter below, so that nobody who stands on it touches that.
    pub gap: f64,
    /// How high the teleporter is.
    pub room: f64,
    /// At how many places on the way to each side something can stop the player.
    pub looks: u32,
}

/// The numbers of `zone::users`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneUsers {
    /// Share of a speed by which those of different characters may differ from it.
    pub same: f64,
}

/// The numbers of `zone::arrivals`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneArrivals {
    /// Thickness of the invisible walls that hold the player.
    pub wall: f64,
}

/// The numbers of `zone::write`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneWrite {
    /// Scale of a teleporter that is only a way out.
    pub out_scale: f64,
    /// Longest delay in seconds of a teleporter that nobody notices.
    pub short: f64,
    /// Most launch pads that stand for others of the source.
    pub most_pads: f64,
}

/// The numbers of `common::places`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommonPlaces {
    /// Shortest quaternion that is a turn.
    pub shortest: f64,
}
