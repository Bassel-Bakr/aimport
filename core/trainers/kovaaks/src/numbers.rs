//! The numbers of this crate, which are in `constants/kovaaks.json` (docs/constants.md).

use crate::common::ends::Setting;
use constants::Numbers;
use serde::Deserialize;

/// All numbers of this crate.
pub static KOVAAKS: Numbers<All> = Numbers::new("kovaaks");

/// All numbers of this crate, by the module that uses them.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct All {
    /// Those of `body`.
    pub body: Body,
    /// Those of `common::ability`.
    pub common_ability: CommonAbility,
    /// Those of `common::engine`.
    pub common_engine: CommonEngine,
    /// Those of `common::explosion`.
    pub common_explosion: CommonExplosion,
    /// Those of `crouch::read`.
    pub crouch_read: CrouchRead,
    /// Those of `crouch::write`.
    pub crouch_write: CrouchWrite,
    /// Those of `dash::drifts`.
    pub dash_drifts: DashDrifts,
    /// Those of `dash::hurts`.
    pub dash_hurts: DashHurts,
    /// Those of `dash::read`.
    pub dash_read: DashRead,
    /// Those of `dash::sprints`.
    pub dash_sprints: DashSprints,
    /// Those of `distance::search`.
    pub distance_search: DistanceSearch,
    /// Those of `distance::walls`.
    pub distance_walls: DistanceWalls,
    /// Those of `editing::path`.
    pub editing_path: EditingPath,
    /// Those of `file::json`.
    pub file_json: FileJson,
    /// Those of `file::recordings`.
    pub file_recordings: FileRecordings,
    /// Those of `file::text`.
    pub file_text: FileText,
    /// Those of the fuel in `movement::read`.
    pub flight_fuel: FlightFuel,
    /// Those of `flight::glides`.
    pub flight_glides: FlightGlides,
    /// Those of `flight::read`.
    pub flight_read: FlightRead,
    /// Those of `flight::write`.
    pub flight_write: FlightWrite,
    /// Those of `map::bends`.
    pub map_bends: MapBends,
    /// Those of `map::bodies`.
    pub map_bodies: MapBodies,
    /// Those of `map::drawings`.
    pub map_drawings: MapDrawings,
    /// Those of `map::json`.
    pub map_json: MapJson,
    /// Those of `map::labels`.
    pub map_labels: MapLabels,
    /// Those of `map::light`.
    pub map_light: MapLight,
    /// Those of `map::meshes`.
    pub map_meshes: MapMeshes,
    /// Those of `map::pieces::objects`.
    pub map_pieces_objects: MapPiecesObjects,
    /// Those of `map::shells`.
    pub map_shells: MapShells,
    /// Those of `map::pieces::shapes`.
    pub map_pieces_shapes: MapPiecesShapes,
    /// Those of `map::pieces::update`.
    pub map_pieces_update: MapPiecesUpdate,
    /// Those of `map::read`.
    pub map_read: MapRead,
    /// Those of `map::reflex`.
    pub map_reflex: MapReflex,
    /// Those of `map::write`.
    pub map_write: MapWrite,
    /// Those of `movement::changes`.
    pub movement_changes: MovementChanges,
    /// Those of `movement::cooldowns`.
    pub movement_cooldowns: MovementCooldowns,
    /// Those of `movement::keys`.
    pub movement_keys: MovementKeys,
    /// Those of `movement::pieces`.
    pub movement_pieces: MovementPieces,
    /// Those of `movement::read`.
    pub movement_read: MovementRead,
    /// Those of `movement::recordings`.
    pub movement_recordings: MovementRecordings,
    /// Those of `movement::slopes`.
    pub movement_slopes: MovementSlopes,
    /// Those of `movement::tilts`.
    pub movement_tilts: MovementTilts,
    /// Those of `movement::write`.
    pub movement_write: MovementWrite,
    /// Those of `path::aiming`.
    pub path_aiming: PathAiming,
    /// Those of `path::read`.
    pub path_read: PathRead,
    /// Those of `path::several`.
    pub path_several: PathSeveral,
    /// Those of `path::steering`.
    pub path_steering: PathSteering,
    /// Those of `path::write`.
    pub path_write: PathWrite,
    /// Those of `play`.
    pub play: Play,
    /// Those of `play::poses`.
    pub play_poses: PlayPoses,
    /// Those of `reaction::read`.
    pub reaction_read: ReactionRead,
    /// Those of `read::flights`.
    pub read_flights: ReadFlights,
    /// Those of `read::renewals`.
    pub read_renewals: ReadRenewals,
    /// Those of `score::headshots`.
    pub score_headshots: ScoreHeadshots,
    /// Those of `session`.
    pub session: Session,
    /// Those of `spawn::room`.
    pub spawn_room: SpawnRoom,
    /// Those of `spawn::read`.
    pub spawn_read: SpawnRead,
    /// Those of `spawn::write`.
    pub spawn_write: SpawnWrite,
    /// Those of `weapon::aiming`.
    pub weapon_aiming: WeaponAiming,
    /// Those of `weapon::fuses`.
    pub weapon_fuses: WeaponFuses,
    /// Those of `weapon::gunfire`.
    pub weapon_gunfire: WeaponGunfire,
    /// Those of `weapon::misses`.
    pub weapon_misses: WeaponMisses,
    /// Those of `weapon`.
    pub weapon: Weapon,
    /// Those of `weapon::read`.
    pub weapon_read: WeaponRead,
    /// Those of `weapon::spread`.
    pub weapon_spread: WeaponSpread,
    /// Those of `weapon::strikes`.
    pub weapon_strikes: WeaponStrikes,
    /// Those of `weapon::together`.
    pub weapon_together: WeaponTogether,
    /// Those of `weapon::write`.
    pub weapon_write: WeaponWrite,
    /// Those of `write::abilities`.
    pub write_abilities: WriteAbilities,
    /// Those of `write::bots`.
    pub write_bots: WriteBots,
    /// Those of `write::map`.
    pub write_map: WriteMap,
    /// Those of `write::plain`.
    pub write_plain: WritePlain,
    /// Those of `zone::write`.
    pub zone_write: ZoneWrite,
}

/// The numbers of `body`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    /// Seconds between two steps of the health that a character gains or loses by itself.
    pub health_step: f64,
}

/// The numbers of `common::ability`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommonAbility {
    /// Shortest time in seconds between two tries of a bot to use an ability, because it only
    /// tries once in a frame.
    pub shortest_try: f64,
    /// Share of the time between two tries that only comes from rounded numbers.
    pub rounding: f64,
    /// Largest angle in degrees between the view of a bot and its target.
    pub behind: f64,
    /// Health of a character that nothing has hurt, in percent.
    pub unhurt: f64,
    /// Shortest and longest time in seconds from a hit to the use of an ability, if it has none of its own.
    pub usual_delay: [f64; 2],
}

/// The numbers of `common::engine`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommonEngine {
    /// How the world of the game pulls down whatever has the gravity 1, in cm/s² (docs/porting-followup.md, C-096).
    pub world: f64,
    /// Factor for the friction of any character while it stops. The game never uses the one of a profile
    /// (docs/porting-followup.md, C-096).
    pub braking: f64,
}

/// The numbers of `common::explosion`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommonExplosion {
    /// Distance in centimetres that no room is longer than. A shot without a flight explodes somewhere
    /// within it.
    pub room: f64,
}

/// The numbers of `crouch::read`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrouchRead {
    /// Seconds that a bot takes to go down or up, by the curve `CrouchCurve` at a `CrouchAnimationSpeed` of 1.
    pub time: f64,
    /// Whether that way begins and ends slowly.
    pub is_smooth: bool,
}

/// The numbers of `crouch::write`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrouchWrite {
    /// How fast a bot goes down and up, as files have it for one that does so at once.
    pub at_once: f64,
}

/// The numbers of `dash::drifts`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DashDrifts {
    /// Health of a character that nothing has hurt, in percent.
    pub unhurt: f64,
}

/// The numbers of `dash::hurts`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DashHurts {
    /// Number of shots that are played.
    pub shots: usize,
    /// Seed of the dice.
    pub seed: u64,
    /// Share of the shots that hit.
    pub accuracy: f64,
}

/// The numbers of `dash::read`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DashRead {
    /// Delay in seconds that nobody notices.
    pub frame: f64,
}

/// The numbers of `dash::sprints`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DashSprints {
    /// Smallest factor of the speed, so that slow sprints never stop a bot for good.
    pub least: f64,
    /// How long the tries of a bot with several sprints are played.
    pub played: f64,
    /// Seed of the random numbers for them.
    pub seed: u64,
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
    /// The first run of that comparison, which the search has not seen.
    pub last: u64,
    /// Number of settings, of generations and of runs of a usual and of a thorough search.
    pub sizes: [[usize; 3]; 2],
}

/// The numbers of `distance::walls`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DistanceWalls {
    /// Share of the nearest and of the farthest distances of a bot that do not count to the room that it uses.
    pub unused: f64,
    /// What is tried one after the other, with the values for it. All others stay as they were best until then.
    pub tries: Vec<(Setting, Vec<f64>)>,
    /// How far from the source a bot with other settings may be compared to one without, to be better.
    pub clearly: f64,
}

/// The numbers of `editing::path`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditingPath {
    /// Fewest points of a path. With two of them, it would be a movement to and fro.
    pub fewest: usize,
}

/// The numbers of `file::json`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileJson {
    /// Length in centimetres of most meshes, which the parts are measured in.
    pub length: f64,
    /// The first and the last version of the maps that the game loads.
    pub versions: [[u8; 3]; 2],
    /// The first version of the maps whose zones have their place in a corner instead of their middle.
    pub corner_version: [u8; 3],
}

/// The numbers of `file::recordings`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileRecordings {
    /// Lowest speed up or down in cm/s of somebody in the air.
    pub rising: f32,
}

/// The numbers of `file::text`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileText {
    /// Shortest time in seconds before something happens that is written.
    pub shortest_delay: f64,
}

/// The numbers of the fuel in `movement::read`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlightFuel {
    /// Fuel in seconds of a jetpack that has just run dry.
    pub dry: f64,
    /// Time in seconds for which such a jetpack does nothing.
    pub block: f64,
    /// How many seconds more than a full tank can be missing.
    pub deepest: f64,
}

/// The numbers of `flight::glides`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlightGlides {
    /// Speed in centimetres per second with which the played glide starts.
    pub first: f64,
    /// Time in seconds after which the glide does not depend on its start any more.
    pub settled: f64,
    /// Longest time in seconds that is played.
    pub longest: f64,
    /// Shortest time in seconds of a round.
    pub shortest: f64,
    /// Distance in centimetres from its start at which a round is over.
    pub close: f64,
    /// Least cosine of the angle between two directions that count as the same.
    pub same: f64,
    /// Distance in centimetres between the player and a wall that still counts as gliding along it.
    pub touch: f64,
    /// Way in centimetres from one zone to the next.
    pub spacing: f64,
    /// Distance in centimetres that a zone keeps from other parts of the way.
    pub apart: f64,
    /// Way in centimetres along the round within which parts belong together.
    pub together: f64,
    /// Angle in radians by which a zone turns the player to the wall.
    pub outward: f64,
    /// Distance in centimetres of the player from the wall at the start.
    pub start: f64,
    /// Height in centimetres of the player's feet above the floor at the start.
    pub drop: f64,
    /// Step in centimetres to measure a slope, and least difference that counts.
    pub step: f64,
}

/// The numbers of `flight::read`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlightRead {
    /// Time in seconds after which a bot counts as one that never kills itself.
    pub longest: f64,
    /// Share of the health that only comes from rounded numbers, in percent.
    pub rounding: f64,
}

/// The numbers of `flight::write`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlightWrite {
    /// Time in seconds that nobody notices.
    pub unnoticed: f64,
}

/// The numbers of `map::bends`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapBends {
    /// Number of the straight pieces of a pipe for each quarter of a circle.
    pub pieces: u32,
    /// Radius of the circle that the middle of a bent pipe follows, which is also how far to the right
    /// its centre is.
    pub bend: f64,
    /// Half of the widths and half of the heights of the two slabs that cross in a pipe of radius 0.125.
    pub cross: [[f64; 2]; 2],
    /// Where the corners of the outline of a bent trim are along it, as the points forward and to the right
    /// at its inside and at its outside.
    pub trim: [[[f64; 2]; 2]; 4],
    /// Share of a trim's width that its upper half has, which is the mean of its slope.
    pub upper: f64,
    /// Number of the steps of the spiral staircase, which goes around once.
    pub steps: u32,
    /// Outline of the first step, forward and to the right.
    pub step: [[f64; 2]; 7],
    /// Height of the first step's bottom.
    pub first: f64,
    /// Height from the bottom of a step to that of the next one.
    pub rise: f64,
    /// Thickness of a step.
    pub thickness: f64,
    /// Radius of the pillar in the middle of the staircase.
    pub pillar: f64,
}

/// The numbers of `map::bodies`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapBodies {
    /// Number of slices of a part with more corners than a convex body may have.
    pub slices: usize,
}

/// The numbers of `map::drawings`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapDrawings {
    /// Thickness of a drawing in centimetres.
    pub thickness: f64,
    /// Largest distance of a corner from the plane of a drawing, as a share of the size of the drawing.
    pub flat: f64,
    /// Largest area of the box around a pair of triangles, as a share of the area of the pair.
    pub filled: f64,
    /// Count of the places along each side of a rectangle at which a drawing that fills it has no hole.
    pub places: usize,
    /// Largest error of a right angle and of a place in a rectangle, as a share of its sides.
    pub rounding: f64,
    /// How far outside of a triangle a place is still at its rim.
    pub rim: f64,
}

/// The numbers of `map::json`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapJson {
    /// Most corners of a convex body. Finding its sides takes too long if it has
    /// more, and real ones have at most eight.
    pub most_corners: usize,
    /// The meshes of brushes that are full. All others stop things with their triangles, and only from outside.
    pub full_meshes: Vec<String>,
    /// The props that stop things with their triangles, and only from outside. All others are full.
    pub open_props: Vec<String>,
    /// The props without a simple body, which only stop looks.
    pub thin_props: Vec<String>,
    /// Half of the length in centimetres of the cube of water in each direction.
    pub water: f64,
    /// Degrees between two shades that are shown as one.
    pub shade: f64,
    /// Distance below which two corners of a cut cube are one.
    pub same_corner: f64,
    /// Parts of a unit that tell two corners of a mesh apart.
    pub parts: f64,
}

/// The numbers of `map::labels`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapLabels {
    /// The distance between the middles of two such signs, as a share of the size of the letters.
    pub advance: f64,
    /// The width of such a sign, as a share of this distance.
    pub wide: f64,
    /// The height of such a sign, as a share of a line, which is as high as the size of the letters.
    pub high: f64,
    /// Parts of a unit that tell two places apart.
    pub parts: f64,
}

/// The numbers of `map::light`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapLight {
    /// The way from a wall to the sun over the ground, forward and to the right.
    pub sun: [f64; 2],
    /// The angle of a corner that faces straight down.
    pub down: f64,
    /// Most that a direction may be beside the one to the sun.
    pub beside: f64,
}

/// The numbers of `map::meshes`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapMeshes {
    /// Number of steps of every staircase.
    pub steps: u32,
    /// Share of the width of a dome that is empty.
    pub dome_hole: f64,
}

/// The numbers of `map::shells`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapShells {
    /// Corners of a mesh that are closer to each other are the same one, as a share of its width.
    pub same: f64,
    /// A corner of an outline that turns by less does not turn at all.
    pub flat: f64,
    /// The meshes whose sides are in no order in the files of the game, so that AimPort only has regular ones for them.
    pub unordered: Vec<String>,
}

/// The numbers of `map::pieces::objects`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapPiecesObjects {
    /// Longest distance between two corners of a mesh that count as one.
    pub same: f64,
}

/// The numbers of `map::pieces::shapes`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapPiecesShapes {
    /// Most indices in a line of the file.
    pub line: usize,
}

/// The numbers of `map::pieces::update`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapPiecesUpdate {
    /// Largest difference between a corner and that of a box, as a share of its size.
    pub near: f64,
}

/// The numbers of `map::read`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapRead {
    /// Most places that the bots may have together. A file can repeat the same ones
    /// for many bots.
    pub most_places: usize,
    /// Gap in centimetres between the middle of the player and a prop that only looks good.
    pub prop_gap: f64,
    /// Distance in centimetres from which a small prop may be in front of bots.
    pub prop_distance: f64,
    /// Largest size of such a small prop, as a share of its distance.
    pub prop_share: f64,
    /// Angle in degrees by which bots may move to the side without getting behind what is near the player.
    pub prop_angle: f64,
}

/// The numbers of `map::reflex`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapReflex {
    /// Most words of a line that matter.
    pub most_words: usize,
    /// Newest version of the game whose files put objects without a position lower.
    pub old_version: f64,
    /// By how many centimetres they are lower, after the scale of the map.
    pub old_drop: f64,
    /// By how many centimetres the edges of a box along an axis may differ, and by how much the cosine of the angle between them.
    pub same_edges: f64,
}

/// The numbers of `map::write`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapWrite {
    /// Most brushes that are written. The largest known map has far fewer.
    pub most_brushes: usize,
    /// Distance in centimetres between the player and the bots in a map that has no
    /// place for them.
    pub in_front: f64,
    /// Gap in centimetres between the ground and a player who has no spawn point.
    pub gap: f64,
    /// Least upward part of the direction of a side that counts as level.
    pub level: f64,
    /// Least upward part of the direction of a side that is no wall.
    pub slope: f64,
    /// The same as `LEVEL` for the blocks of an old map.
    pub old_level: f64,
}

/// The numbers of `movement::changes`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovementChanges {
    /// How often the search for the part of its own times with which a bot moves as in the source halves what is left.
    pub rounds: usize,
}

/// The numbers of `movement::cooldowns`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovementCooldowns {
    /// Number of changes that are played.
    pub changes: usize,
    /// Seed of the dice.
    pub seed: u64,
}

/// The numbers of `movement::keys`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovementKeys {
    /// How many intervals of both keys are drawn. Then the times are less than 1 % off.
    pub draws: u32,
    /// Where the random numbers begin, so that every conversion finds the same times.
    pub seed: u64,
}

/// The numbers of `movement::pieces`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovementPieces {
    /// Seed of all choices, so that a scenario always becomes the same one.
    pub seed: u64,
    /// How many of its mean times up or down a piece of a flying bot lasts at least. Each new piece turns the bot
    /// around, so short ones would do that too often.
    pub turns: f64,
    /// Seconds for which a recording goes on after the end of its piece, so that the bot always has a direction.
    pub spare: f64,
    /// Of how many random places the player takes the best one.
    pub hand: usize,
}

/// The numbers of `movement::recordings`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovementRecordings {
    /// How far up somebody looks at most who looks straight down, in degrees.
    pub down: f64,
}

/// The numbers of `movement::read`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovementRead {
    /// Seconds of the frame in which a bot walks wherever it appears. Here, that is one of a game with 240 frames a second (docs/porting-followup.md, C-042).
    pub first_step: f64,
    /// Seconds after which the game goes on with a character that it has put somewhere (docs/porting-followup.md, C-011).
    pub settling: f64,
    /// Seconds after that until it may jump.
    pub unblocking: f64,
    /// Shortest time in seconds for the animation of a character that comes back.
    pub shortest_animation: f64,
    /// Seconds after which the jump key of a new character counts, even if it was held all the time.
    pub jump_counts: f64,
    /// Friction that takes all of a speed away at once. The game has it if a file names none.
    pub at_once: f64,
    /// How many cm/s² a character with `FlightObeysPitch` loses for each part of friction in the air while it presses no key.
    pub air_braking: f64,
    /// Shortest and longest own frame of a character in seconds (0x141045b80).
    pub tick: [f64; 2],
    /// Friction of what surrounds a character that flies, which is that of a `PhysicsVolume` of the engine.
    pub fluid_friction: f64,
    /// Which share of it such a character feels.
    pub fluid_share: f64,
    /// Share of its highest speed that a character which flies with its view gains in a second besides its acceleration.
    pub flight_gain: f64,
    /// Speed up in cm/s with which a character that flies leaves the ground.
    pub leaving: f64,
    /// Time in seconds after which a character takes the highest speed for its keys again and again.
    pub pace: f64,
}

/// The numbers of `movement::slopes`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovementSlopes {
    /// Steepest slope in degrees that anybody walks up (docs/porting-followup.md, C-083).
    pub steepest_slope: f64,
}

/// The numbers of `movement::tilts`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovementTilts {
    /// Steps in degrees to which the angles of slopes are rounded. The last one always leaves few enough.
    pub steps: [f64; 4],
    /// Longest step in degrees that nobody notices.
    pub fine: f64,
    /// Highest number of kinds into which a bot is divided.
    pub most_kinds: usize,
    /// Smallest part of a direction that counts.
    pub part: f64,
    /// Time in seconds after which a bot that keeps its direction does so for its whole life.
    pub long: f64,
}

/// The numbers of `movement::write`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovementWrite {
    /// Seconds of fuel, and of new fuel in each second, that never runs out.
    pub endless: f64,
    /// Lowest limit for the speed of falling that is written, because 0 means none.
    pub slowest_fall: f64,
    /// Lowest and highest share of a speed per second that something takes that is written for a limit of falls. The game has the
    /// lowest one without a setting, and higher ones do harm at few frames per second.
    pub drag: [f64; 2],
    /// Lowest speed in cm/s of a flight for which its friction is computed.
    pub slowest: f64,
    /// Smallest way ahead for each part sideways that is written, because 0 means 1.
    pub smallest_part: f64,
    /// Largest difference between two times that count as the same, as a share of the
    /// longest one.
    pub near: f64,
    /// Shortest time in seconds in which a bot ignores hits after a reaction, as files have it. With
    /// 0, it would ignore them forever.
    pub shortest_cooldown: f64,
}

/// The numbers of `path::aiming`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathAiming {
    /// Angle in degrees above or below the level of the steepest way. Half of its reach on the level is enough for a bot to arrive,
    /// so along a steeper one it would do that much too early or too late.
    pub steepest: f64,
    /// Fewest checks of the game from one point of a path to the next.
    pub checks: f64,
}

/// The numbers of `path::read`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathRead {
    /// Shortest part of a way in centimetres that counts as a movement in that direction.
    pub shortest: f64,
    /// Turn rate in degrees a second of a movement pattern that gives none, as in the template of
    /// KovaaKs.
    pub turn_rate: f64,
    /// Frames in a second of a round that a bot is steered around.
    pub frames: f64,
}

/// The numbers of `path::several`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathSeveral {
    /// Steps in degrees to which slopes are rounded, from the finest on, until there are few enough kinds.
    pub steps: Vec<f64>,
    /// Most kinds that a bot becomes.
    pub most_kinds: usize,
    /// How many parts of a whole way the first way of a bot is counted in.
    pub parts: f64,
    /// By which share two lengths or times may differ and still count as the same.
    pub alike: f64,
    /// Seconds of a way that never ends in a run.
    pub endless: f64,
}

/// The numbers of `path::steering`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathSteering {
    /// Time of a frame in seconds.
    pub frame: f64,
    /// Frames from one kept point to the next, so that a point is kept each 1/60 s.
    pub kept: usize,
    /// Seconds from one look whether a bot has reached its waypoint to the next.
    pub check: f64,
    /// Frames from one of these looks to the next.
    pub checked: usize,
    /// Rounds after which a bot goes the same one again and again.
    pub settled: usize,
    /// Share of its speed that a bot which flies loses in a second, and that turns toward its key in a second.
    pub drag: f64,
    /// Angle in degrees above the level from which a bot that flies climbs.
    pub climb: f64,
    /// Factor of the reach while a bot climbs.
    pub climb_reach: f64,
    /// Widest angle in degrees between a waypoint and where a bot faces at which it presses ahead.
    pub ahead: f64,
    /// Widest angle in degrees at which it presses right or left. Beyond that it presses back.
    pub sideways: f64,
    /// Rounds of time within which a bot has to come round.
    pub rounds_of_time: f64,
    /// Share of its highest speed from which the slowest speed of a bot counts.
    pub full: f64,
}

/// The numbers of `path::write`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathWrite {
    /// Distance in centimetres from the line between two kept points within which a point is left out.
    pub tolerance: f64,
    /// Acceleration of a bot that follows a path, in cm/s², so high that it reaches its speed at once.
    pub path_acceleration: f64,
}

/// The numbers of `play::poses`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayPoses {
    /// Between which angles in degrees the waist of a standing character is turned before its feet follow (0x143c28a28 and 0x143dce9d4).
    pub waist: [f64; 2],
    /// How fast the waist turns back when the character moves, as a share of the way in a second (0x143baf354).
    pub pace: f64,
    /// How far from the middle of a character the line for its pose in the air ends, in centimetres (0x143dab098).
    pub probe: f64,
    /// From which distance on that line the pose in the air stays the same, in centimetres (0x143c289fc).
    pub height: f64,
    /// How much less of the pose in the air there is for each centimetre (0x143de8608).
    pub lower: f64,
}

/// The numbers of `play`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Play {
    /// The radius in centimetres of the ball that shows a projectile with a `ProjectileEnemyHitRadius` of 1 (docs/porting-followup.md, C-109).
    pub ball: f64,
    /// Length of a frame of the game in seconds, with which its bots are played.
    pub beat: f64,
    /// Part of the whole that 1 percent is.
    pub percent: f64,
    /// Scale on an axis of a body whose object has none (0x142e731e0).
    pub least_scale: f64,
    /// Most scale on an axis that counts as none there (0x143bb29a8).
    pub no_scale: f64,
    /// How far the scale of an object can be from 1 on each axis so that its body does not notice it (0x142e8a520).
    pub same_scale: f64,
    /// What a play says before the reason for which something in the files of the game cannot be read.
    pub helpless: String,
    /// What it says if nobody can look for the props of the game.
    pub approximated: String,
    /// Least number of places in the list of the abilities of a character (0x141053330).
    pub abilities: usize,
    /// How often in a second an ability remembers where its character is that takes it back (0x14103f8b0).
    pub places: f64,
    /// The version of the game in scenarios that do not name one (0x1411cc4d0).
    pub unnamed: String,
    /// How `GameVersion` begins in scenarios that are so old that the game turns their spawn offsets (0x141186140).
    pub turned: Vec<String>,
    /// How it begins in scenarios that are so old that weapons which get ammunition for a kill have one less of it (0x141185150).
    pub magazines: Vec<String>,
    /// Number of places for the weapons of a character (0x1411a9180).
    pub weapons: usize,
    /// Least time between two shots (0x1411bb960).
    pub interval: f64,
    /// Highest number of bullets of a shot that have their own turn (0x1411a08d0).
    pub turns: usize,
    /// What a character without a profile (0x14106f7a0) has instead of the usual values of the settings: the radius of its head (0x140d08460),
    /// and what 0x142b2c560, 0x141040e70 and the Blueprint `FPSCharacter` give its movement.
    pub bare: Vec<(String, String)>,
}

/// The numbers of `reaction::read`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReactionRead {
    /// Shortest time in seconds of a way back that shows.
    pub frame: f64,
}

/// The numbers of `read::flights`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadFlights {
    /// How far apart in centimetres the places on the way are at which a bot may get into a zone.
    pub pace: f64,
}

/// The numbers of `read::renewals`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadRenewals {
    /// Seconds of a run in the table.
    pub run: f64,
    /// Seconds that a key may come earlier or later on average.
    pub late: f64,
    /// Seconds between two looks at the keys.
    pub look: f64,
}

/// The numbers of `score::headshots`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoreHeadshots {
    /// Smallest difference between two numbers that counts.
    pub close: f64,
}

/// The numbers of `session`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Session {
    /// Lowest speed of the time (0x1430d6520).
    pub slowest: f64,
    /// Time limit in game seconds from which KovaaKs authors mean "no time limit".
    pub infinite_time: f64,
    /// Time after a kill in which new files forgive misses (docs/porting-followup.md, C-028).
    pub forgiven_time: f64,
}

/// The numbers of `spawn::read`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnRead {
    /// How many turns the common list of several rotations has at most if these have different lengths.
    pub most_turns: usize,
}

/// The numbers of `spawn::room`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnRoom {
    /// Share of its radius that a body keeps away from others in any case.
    pub own_room: f64,
}

/// The numbers of `spawn::write`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnWrite {
    /// Most slots for bots that are written.
    pub most_slots: i32,
    /// Most entries that the rotations may have together.
    pub most_turns: usize,
}

/// The numbers of `weapon::aiming`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponAiming {
    /// Most bullets of one shot that get a place, so that a damaged file does not need much memory.
    pub most_bullets: usize,
    /// Largest difference in degrees between two spreads that nobody notices.
    pub same_spread: f64,
}

/// The numbers of `weapon::fuses`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponFuses {
    /// Time in seconds for which a use pulls the trigger.
    pub held: f64,
    /// Time in seconds after a spawn in which nobody hits a bot.
    pub unseen: f64,
    /// Tries after which a bot counts as one that never kills itself.
    pub tries: u32,
}

/// The numbers of `weapon::gunfire`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponGunfire {
    /// Speed in centimetres per second up to which a projectile hardly leaves the bot.
    pub slowest: f64,
}

/// The numbers of `weapon::misses`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponMisses {
    /// Speed of the shots of a weapon that hits at once otherwise.
    pub speed: f64,
}

/// The numbers of `weapon`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Weapon {
    /// Distance at which nearly all real weapons start to lose damage, which is
    /// farther than any map is wide.
    pub out_of_reach: f64,
    /// Shortest time in seconds between two shots of a weapon (0x1411bb960).
    pub shortest_pause: f64,
}

/// The numbers of `weapon::read`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponRead {
    /// Distance in centimetres that a shot without a flight must reach to hit anybody.
    pub no_reach: f64,
}

/// The numbers of `weapon::spread`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponSpread {
    /// Time in seconds of one frame in the game. Players decide about it, and many who train to aim have
    /// a screen for 240 frames in a second.
    pub played_frame: f64,
}

/// The numbers of `weapon::strikes`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponStrikes {
    /// Longest time in seconds from such a hit to the death, in which nobody shoots the bot any more.
    pub last: f64,
}

/// The numbers of `weapon::together`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponTogether {
    /// Distance in cm that a projectile must be able to fly, so that it can hit anybody.
    pub nearest: f64,
    /// Part of the time between two shots that the time of another weapon may differ by without being a loss.
    pub same_pause: f64,
}

/// The numbers of `weapon::write`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponWrite {
    /// Time in which a speed comes back evenly, for each second of one that comes back at once. Both
    /// lose about as much.
    pub evenly: f64,
}

/// The numbers of `write::abilities`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WriteAbilities {
    /// Time in seconds between two tries of a bot, as most files have it.
    pub step: f64,
}

/// The numbers of `write::bots`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WriteBots {
    /// Time in seconds that no run lasts.
    pub endless: f64,
}

/// The numbers of `write::map`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WriteMap {
    /// Most letters in the lists of characters of all spawn points together.
    pub most_letters: usize,
}

/// The numbers of `write::plain`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WritePlain {
    /// Health, and damage of a shot, if the source only has names.
    pub plain_health: f64,
    /// Time in seconds between two shots, or before a spawn, if the source only has
    /// names.
    pub plain_time: f64,
    /// Shots of the plain weapon in this time.
    pub shots: f64,
    /// Height of the eyes of the plain player in centimetres.
    pub eye_height: f64,
    /// Radius and height of the plain player in centimetres.
    pub player: [f64; 2],
    /// Radius and height of the plain bot in centimetres.
    pub bot: [f64; 2],
}

/// The numbers of `zone::write`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneWrite {
    /// Multiplier of the gravity below which nothing in KovaaKs throws a character.
    pub weightless: f64,
    /// Share of a number by which others may differ from it.
    pub same: f64,
}
