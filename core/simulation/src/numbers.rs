//! The numbers of this crate, which are in `constants/simulation.json` (docs/constants.md).

use std::ops;

use constants::Numbers;
use physics::PHYSICS;
use serde::Deserialize;

/// All numbers of this crate.
pub static SIMULATION: Numbers<Simulation> = Numbers::new("simulation");

/// All numbers of this crate, by the module that uses them.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Simulation {
    /// Those of runs on a stage.
    pub play: Play,
    /// Those of `judge`.
    pub judge: Judge,
    /// Those of `growth`.
    pub growth: Growth,
    /// Those of `poses`.
    pub poses: Poses,
    /// Those of `renewals`.
    pub renewals: Renewals,
    /// Those of `scene`.
    pub scene: Scene,
    /// Those of `score`.
    pub score: Score,
    /// Those of `score::duel`.
    pub score_duel: ScoreDuel,
    /// Those of `score::gallery`.
    pub score_gallery: ScoreGallery,
    /// Those of `score::perfect`.
    pub score_perfect: ScorePerfect,
    /// Those of `score::table`.
    pub score_table: ScoreTable,
    /// Those of `score::words`.
    pub score_words: ScoreWords,
    /// Those of `session`.
    pub session: Session,
    /// Those of `session::blast`.
    pub session_blast: SessionBlast,
    /// Those of `session::fire`.
    pub session_fire: SessionFire,
    /// Those of `session::hands`.
    pub session_hands: SessionHands,
    /// Those of `stage`.
    pub stage: Stage,
    /// Those of `traits`.
    pub traits: Traits,
    /// Those of `zones`.
    pub zones: Zones,
    /// Those of `zones::actor`.
    pub zones_actor: ZonesActor,
    /// Those of `stage::strides`.
    pub stage_strides: StageStrides,
    /// Those of `zones::acts`.
    pub zones_acts: ZonesActs,
    /// Those of `zones::feet`.
    pub zones_feet: ZonesFeet,
    /// Those of `zones::crowd`.
    pub zones_crowd: ZonesCrowd,
    /// Those of `zones::glide`.
    pub zones_glide: ZonesGlide,
    /// Those of `zones::habits`.
    pub zones_habits: ZonesHabits,
    /// Those of `zones::hero`.
    pub zones_hero: ZonesHero,
    /// Those of `zones::rebounds`.
    pub zones_rebounds: ZonesRebounds,
    /// Those of `arena`.
    pub arena: Arena,
    /// Those of `arena::adapting`.
    pub arena_adapting: ArenaAdapting,
    /// Those of `arena::aim`.
    pub arena_aim: ArenaAim,
    /// Those of `arena::bodies`.
    pub arena_bodies: ArenaBodies,
    /// Those of `arena::bodies::depths`.
    pub arena_depths: ArenaDepths,
    /// Those of `arena::health`.
    pub arena_health: ArenaHealth,
    /// Those of `arena::cells`.
    pub arena_cells: ArenaCells,
    /// Those of `arena::lives`.
    pub arena_lives: ArenaLives,
    /// Those of `arena::sight`.
    pub arena_sight: ArenaSight,
    /// Those of `arena::arms`.
    pub arena_arms: ArenaArms,
    /// Those of `arena::shots`.
    pub arena_shots: ArenaShots,
    /// Those of `arena::jolts`.
    pub arena_jolts: ArenaJolts,
    /// Those of `zones::figure::hands`.
    pub arena_hands: ArenaHands,
    /// Those of `arena::help`.
    pub arena_help: ArenaHelp,
    /// Those of `arena::skins`.
    pub arena_skins: ArenaSkins,
    /// Those of `arena::darts`.
    pub arena_darts: ArenaDarts,
    /// Those of `arena::fate`.
    pub arena_place: ArenaPlace,
    /// Those of `arena::recall`.
    pub arena_recall: ArenaRecall,
    /// Those of `arena::score`.
    pub arena_score: ArenaScore,
    /// Those of `zones::figure`.
    pub zones_figure: ZonesFigure,
    /// Those of `zones::pilot`.
    pub zones_pilot: ZonesPilot,
    /// Those of `zones::figure::practice`.
    pub zones_practice: ZonesPractice,
    /// Those of `zones::reins`.
    pub zones_reins: ZonesReins,
    /// Those of `zones::tick`.
    pub zones_tick: ZonesTick,
}

/// The numbers of `judge`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Judge {
    /// The numbers of the runs. The app does not use them.
    pub runs: ops::Range<u64>,
    /// The numbers of the runs in which its distance to the player is compared, which last longer.
    pub long_runs: ops::Range<u64>,
    /// How many of the runs each choice gets. Only the best of them get the others.
    pub first_runs: u64,
    /// The same for the long runs.
    pub first_long_runs: u64,
    /// Seconds that a run lasts.
    pub time: f64,
    /// Number of frames from one look at the bot to the next.
    pub look: usize,
    /// Degrees per second up to which the bot counts as still.
    pub still: f64,
    /// Angle in degrees between two looks above which something has put the bot to another place.
    pub leap: f64,
    /// What is added to each number of a habit, so that tiny ones do not count much.
    pub least: f64,
}

/// The numbers of `renewals`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Renewals {
    /// Number of turns and changes of the pattern that are played for each direction.
    pub events: usize,
    /// Number with which the dice begin.
    pub seed: u64,
    /// Share by which the mean time of a way may be another one until it counts as the same.
    pub same: f64,
    /// Seconds by which it may always be another one.
    pub moment: f64,
    /// Longest time of a way in seconds. No run is so long that a longer one would show.
    pub longest: f64,
}

/// The numbers of `scene`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    /// Real seconds after which a bot that waits for the first hit gets it if nobody plays.
    pub wake: f64,
    /// Number of frames from one moment that is written down to the next.
    pub every: usize,
    /// Shortest way in centimetres, to the side or up, that counts as a movement of the player.
    pub moved: f64,
    /// Slowest speed of a game that is played.
    pub slowest: f64,
    /// Most bodies of a map whose sides are written down.
    pub most_bodies: usize,
}

/// The numbers of `score`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Score {
    /// Slowest speed of a game that is reckoned with.
    pub slowest: f64,
}

/// The numbers of `score::duel`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoreDuel {
    /// Most kills in a second of the fast player.
    pub fast: f64,
    /// Accuracy of the fast player.
    pub hasty: f64,
    /// Kills of the careful player for each one of the fast player.
    pub pace: f64,
    /// Accuracy of the careful player.
    pub careful: f64,
}

/// The numbers of `score::gallery`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoreGallery {
    /// Where the chance for the next bot begins.
    pub seed: u64,
    /// How often another bot is chosen if one is no target.
    pub tries: usize,
}

/// The numbers of `score::perfect`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScorePerfect {
    /// Most shots of a run. One that is still not over never ends.
    pub most: usize,
    /// Shortest time in seconds between two shots that is reckoned with. The games shoot several times in a frame if they
    /// have to, so frames set no limit.
    pub shortest: f64,
    /// Seconds before the end from which on a time is the end, because many added numbers are not exact.
    pub near: f64,
}

/// The numbers of `score::table`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoreTable {
    /// Real seconds of a run that has no end.
    pub minute: f64,
    /// How much faster than the best run another one may shoot, because the last shot of a run needs no time.
    pub room: f64,
    /// The accuracy that tells how much misses cost.
    pub less: f64,
    /// Usual kills in a second.
    pub rates: [f64; 4],
    /// Accuracies of somebody who clicks, in percent.
    pub clicks: [f64; 4],
    /// Accuracies of somebody who tracks, in percent.
    pub tracks: [f64; 6],
}

/// The numbers of `score::words`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoreWords {
    /// Share of a run without any bot from which on the targets limit it.
    pub idle: f64,
}

/// The numbers of runs on a stage.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Play {
    /// Seconds of a frame of the game. Everything in a run has this one length, as in the game.
    pub beat: f64,
}

impl Play {
    /// Returns how many frames of the game there are from one picture to the next.
    pub fn frames(&self) -> usize {
        (PHYSICS.clock.frame / self.beat).round() as usize
    }
}

/// The numbers of `session`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Session {
    /// Most real seconds that are played at once.
    pub longest: f64,
}

/// The numbers of `session::blast`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionBlast {
    /// Within how many centimetres two places are the same for the library for physics (0x1801614f4).
    pub same: f64,
}

/// The numbers of `session::fire`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionFire {
    /// How far in centimetres a miss is off along each axis.
    pub miss: [f64; 2],
    /// How far in centimetres a hit is off along each axis (AB_M_BOT `Accuracy Offset`).
    pub near: [f64; 2],
    /// The same two for a ball that flies (AB_Projectile `Accuracy Offset`): how far a miss is off,
    pub ball_miss: [f64; 2],
    /// and how far a hit.
    pub ball_near: [f64; 2],
    /// How far in centimetres from the middle of the map a shot ends (AB_M_BOT 617).
    pub far: f64,
    /// How far in centimetres from the middle of the map the world ends along each axis (0x142ba8a50).
    pub world: f64,
    /// Height in centimetres below which everything is gone (0x1430eb621).
    pub floor: f64,
}

/// The numbers of `session::hands`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionHands {
    /// How far in centimetres a bullet of the player flies (AB_C_Trainer `GetShotLinetracePositions`).
    pub reach: f64,
    /// Highest speed that counts as none (0x140a81568).
    pub nothing: f64,
    /// How far up and down the player can look, in degrees (0x142ed1a7c).
    pub highest: f64,
    /// Degrees of a whole turn.
    pub circle: f64,
    /// Which part of the way back to the side a move of the mouse takes away in a second (AB_C_Trainer 77950).
    pub yields: f64,
    /// Below how many degrees a move of the mouse takes all of it away (1e-8 at 0x1412946a1 is the square, and the controller multiplies by 2.5).
    pub settled: f64,
    /// Which part of the way back down the mouse has to pull up to end it (AB_C_Trainer 78618).
    pub against: f64,
    /// How fast something flies whose weapon has no speed for it, in centimetres a second (0x142ba0ade).
    pub crawl: f64,
    /// How far ahead of the camera, to its right and above it something that flies begins (AB_C_Trainer 9748, `ProjectileSpawnPoint`).
    pub muzzle: [f64; 3],
    /// How many pictures the one of a player may be behind.
    pub frames: usize,
    /// How far in centimetres something has to come in a frame so that it is a jump, which has no places in between. The page has the same.
    pub jump: f64,
}

/// The numbers of `stage`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    /// How far apart the numbers are from which the chances of two bots come.
    pub tries: u64,
    /// Seconds from one run of the timer that lets bots appear to the next (`AI_Spawner_Manager`).
    pub timer: f64,
    /// Seconds after a hit in which a bot gets no health back (AB_M_BOT 48044).
    pub hurt: f64,
    /// Seconds of the game from one look at the time that is left to the next (`T_HUD` 4753 to 5544).
    pub look: f64,
    /// Seconds by which the ends of timers count as the same. Sums of numbers of 64 bits differ by far less, and times of 32 bits by more.
    pub grain: f64,
    /// How often in a second the clock goes on that the game reads the time from, and how many ticks a second of its times has (0x1413327b0, 0x142d37493).
    pub clock: [f64; 2],
    /// How many seconds the clock of the computer has gone on since the begin of a frame or a run when the game reads it. This is less than anybody
    /// notices, but a whole second is never quite left at first.
    pub late: f64,
    /// How many steps from 0 to 1 the page knows of a turn, which moves the edge of a bot by less than a millimetre.
    pub fine: f64,
}

/// The numbers of `traits`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Traits {
    /// Centimetres of a metre.
    pub metre: f64,
    /// Shortest distance that is reckoned with.
    pub nearest: f64,
    /// Shortest step of a target across the view that has a direction, as a part of its distance.
    pub step: f64,
    /// Share of the targets that the area has.
    pub most: f64,
}

/// The numbers of `zones`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Zones {
    /// Number of runs that are played.
    pub runs: u64,
    /// Longest time in seconds that a run lasts.
    pub longest: f64,
    /// Way in centimetres after which a character looks for the floor and the ceiling again.
    pub pace: f64,
    /// Way down or up to nothing.
    pub endless: f64,
    /// Number that only differs from 0 because numbers are rounded.
    pub rounding: f64,
    /// Share of its mean by which a life may differ from others of the same character and still counts as
    /// the same.
    pub same: f64,
}

/// The numbers of `zones::actor`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZonesActor {
    /// Number of frames after which the pushes of others are looked at again.
    pub push: usize,
}

/// The numbers of `zones::feet`, which say how somebody of Aimbeast jumps off somebody else.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZonesFeet {
    /// Which part of its highest speed it gets (0x143d6375c).
    pub push: f64,
    /// How far up its direction leads for each part to the side, before that gets the length 1 (0x143b85458).
    pub lean: f64,
    /// Which part of the speed of its jumps it gets up (+0x15c, 0x1429ef584).
    pub up: f64,
}

/// The numbers of `stage::strides`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageStrides {
    /// After which part of a frame the timer ends that counts how the player moves (`AB_C_Trainer` 43578).
    pub count: f64,
}

/// The numbers of `zones::acts`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZonesActs {
    /// How long nothing more comes from a wall that a bot touches after something did, in seconds.
    pub touch_pause: f64,
    /// How far up the side of something can lead at most that a bot touches like a wall (`Event1ComponentHit` in `AB_M_BOT` 98702).
    pub touch_level: f64,
    /// How long a bot cannot turn away from a direction by itself after it did so, in seconds.
    pub turn_pause: f64,
}

/// The numbers of `zones::crowd`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZonesCrowd {
    /// How far two bodies can be in each other and still block each other. Those that are deeper in each other let each
    /// other out.
    pub overlap: f64,
    /// Up to how many radians per second a turn counts for nothing (0x143bbe788, at 0x142b3ddbc in Aimbeast).
    pub slowest_turn: f64,
}

/// The numbers of `zones::glide`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZonesGlide {
    /// Smallest and largest factor for a way that begins anew because a floor or a ceiling is too close.
    pub renewed: [f64; 2],
    /// The base of a curve with the time as its exponent, and the factor of that.
    pub growth: [f64; 2],
    /// How many heights a way in steps has.
    pub stairs: f64,
    /// The time that the first change of the size of a new bot takes for that of a frame (`Reset Bot Variables` 915 in `AB_M_BOT`).
    pub first: f64,
}

/// The numbers of `arena`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Arena {
    /// How many degrees a 16:9 screen shows from left to right while a player has told nothing else (`FOV` in
    /// `DefaultUserSettings.json` of KovaaKs).
    pub field: f64,
    /// How many times as wide as high such a screen is.
    pub wide: f64,
    /// How often the last group of a frame takes in what is new at most (0x14304e390 in KovaaKs): once after the timers, and then as often as the engine does.
    pub rounds: usize,
}

/// The numbers of `arena::score`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArenaScore {
    /// After how many seconds the game looks again how far the player went (0x141131fd0 in KovaaKs).
    pub every: f64,
    /// What is added to a key before it is rounded down.
    pub half: f64,
    /// Up to which part of a key the first strafe does not begin (0x143baf33c in KovaaKs).
    pub dead: f64,
    /// Up to which number a limit is none (0x143bb29a8 in KovaaKs).
    pub least: f64,
}

/// The numbers of `arena::adapting`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArenaAdapting {
    /// The least size of bots and the least speed of their time (0x143d69588 in KovaaKs).
    pub least: f64,
    /// The slowest and the fastest speed of a run (0x1430d6520 in KovaaKs, by the settings of its engine).
    pub speeds: [f64; 2],
}

/// The numbers of `arena::aim`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArenaAim {
    /// How steep the curve of a move is at its end (`StartAimAtTargetCurve` in KovaaKs).
    pub tangent: f64,
    /// Which part of the last move one that goes too far adds to it (0x143baf334).
    pub beyond: f64,
    /// How much faster than others such a move is (0x143c16740).
    pub beyond_rate: f64,
    /// Seconds after such a move until the next one can begin (0x143ddeab8).
    pub settling: f64,
    /// The time on an expected way that stands for none (0x1410376b0).
    pub unset: f64,
    /// How far up or down a sniper looks at most while it looks around, in degrees.
    pub steepest: f64,
}

/// The numbers of `arena::bodies`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArenaBodies {
    /// The corners of the pillar of a cylinder ahead, to the right and up, as shares of its width and of its height. They are those of the
    /// collision body in the mesh `SM_CylinderBody` of KovaaKs.
    pub pillar: [[f64; 3]; 16],
    /// The longest way between the middles of two balls that counts as none (0x180038d10 in the library `PhysX3Common_x64` of KovaaKs).
    pub level: f64,
    /// The width and height of the meshes of the shapes without a scale.
    pub mesh: f64,
    /// The scale of shapes that are not used (0x14106fba0 in KovaaKs).
    pub shrunk: f64,
    /// The largest scale of a character that counts as none (0x143bb29a8 in 0x142b9bb20 of KovaaKs).
    pub nothing: f64,
    /// The scale of the body, the head, the upper and the lower ball of a cylinder that never got a size, and how far each of them is above the
    /// middle of the character (0x14105d270 in KovaaKs). The pieces of all other shapes are like that body.
    pub cylinder: [[f64; 2]; 4],
    /// How far the head of a ball is above the middle then, if it is not only there for projectiles (0x14105e6bd in KovaaKs).
    pub crown: f64,
}

/// The numbers of `arena::bodies::depths`. All of them are in the library `PhysX3Common_x64` of KovaaKs.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArenaDepths {
    /// The size of a convex body that decides how close the library looks, as a share of the shortest half side of the box within it (0x18015fc20).
    pub least: f64,
    /// How close it looks, as a share of that size or of the radius of the ball if that is less (0x180161240).
    pub near: f64,
    /// By which share a way can still get shorter when the library stops looking for a shorter one (0x180161238).
    pub same: f64,
    /// The square of a length or of an area that counts as none (0x180161234).
    pub flat: f64,
    /// The height of four corners that counts as none, in centimetres (0x1801601b0).
    pub thin: f64,
    /// How little a place may be on the other side of a triangle to count as outside, as a product of two distances and the square of its area (0x1801618a8).
    pub outside: f64,
}

/// The numbers of `growth`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Growth {
    /// How far the scale of a body has to change along an axis at least for the body to follow (0x143be1610 in 0x142e8a520 of KovaaKs).
    pub least: f64,
}

/// The numbers of `arena::health`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArenaHealth {
    /// The time between two changes of health that come by themselves (0x143baf330 in KovaaKs).
    pub step: f64,
    /// The least change in a second that counts (0x143be1610 in KovaaKs).
    pub least: f64,
}

/// The numbers of `arena::cells`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArenaCells {
    /// How far from the player the view starts out of which bots appear (0x144d56ddc in KovaaKs).
    pub near: f64,
    /// Half of the length of a cell up to which it is not split along that axis (0x144d05730 in KovaaKs).
    pub least: f64,
}

/// The numbers of `arena::lives`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArenaLives {
    /// How long the body lies there that a character leaves behind (0x143bb2a18, 0x14106b440).
    pub husk: f64,
    /// Whether no body stays there at all (`HideGibs` in the `DefaultUserSettings.json` of KovaaKs, 0x14106b440).
    pub hides_husks: bool,
    /// Where the player's character is until it gets its first place, in centimetres (the `PlayerStart` of the level `KovaaKSandbox`).
    pub start: [f64; 3],
    /// Where a new bot is until it gets its first place, in centimetres (0x143ddead0, 0x141034450).
    pub birth: [f64; 3],
    /// How long a character that has a place again keeps its speed (offset 4781 of the Blueprint `FPSCharacter` of KovaaKs).
    pub settling: f64,
    /// The shortest time for which it appears after that (offset 1930 there).
    pub shortest: f64,
    /// How long it waits if its place is no longer free when it should be there (offset 5782 there).
    pub retry: f64,
    /// How long its jump key still does nothing after it is there and has waited as long as it kept its speed (offset 363 there).
    pub jumping: f64,
    /// How long the abilities of the last bot of a rotation are still there (0x141052e30 there).
    pub relics: f64,
    /// How long the sky of a level has a step (offset 26 of the Blueprint `BP_GoodSky` there).
    pub sky: f64,
}

/// The numbers of `arena::sight`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArenaSight {
    /// How far away the top of a body still counts if its middle is hidden (0x143357940 in KovaaKs).
    pub near: f64,
    /// How far the eyes with which a bot looks around are above its middle (0x1433c10a0 there).
    pub eyes: f64,
}

/// The numbers of `arena::arms`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArenaArms {
    /// The least damage that counts, and the least step between two distances with their own damage (0x143bb29a8 in KovaaKs).
    pub least: f64,
}

/// The numbers of `arena::shots`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArenaShots {
    /// The widest spread in degrees (0x143cf9158 in KovaaKs).
    pub widest: f64,
    /// The largest radius of a bullet that is only a line (0x143be1610 there, asked at 0x142b28520 and 0x142b28ba0).
    pub thin: f64,
    /// How far the ball of an explosion goes up while it looks for characters (0x14108aca0 there).
    pub rise: f64,
    /// How far below its middle an explosion pushes from (0x14108aca0 there).
    pub sink: f64,
    /// How far away the point is at which a camera behind a character looks: for the start of its rays, and for the way of its projectiles
    /// (0x14108dc20 and 0x14108d5a0 there).
    pub sights: [f64; 2],
    /// The radius of the ball that a camera behind a character needs (0x142c6f3f0 there).
    pub camera: f64,
}

/// The numbers of `arena::jolts`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArenaJolts {
    /// Up to how many degrees a kick does not turn the view (0x143bb29a8 in 0x1410851c0 of KovaaKs).
    pub least: f64,
    /// The points of the curve by which a view goes down and up again after a landing: the time, the value, and the slopes before and after it
    /// (`CameraViewBob` of the Blueprint `FPSCharacter` in KovaaKs).
    pub sway: [[f64; 4]; 3],
}

/// The numbers of `zones::figure::hands`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArenaHands {
    /// How much a step of the mouse counts for `TurnAxis` (`Sensitivity` of `MouseX` in `DefaultInput.ini` of KovaaKs).
    pub step: f64,
    /// How far up and down a player can look, in degrees (0x142ebd620 in KovaaKs).
    pub steepest: f64,
}

/// The numbers of `arena::help`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArenaHelp {
    /// What a target has to be less aside or less far away than, before another one was found (0x141132d50 in KovaaKs).
    pub farthest: f64,
    /// How far the trigger bot looks ahead (0x141132b00).
    pub reach: f64,
    /// How often the time until a projectile meets its target is reckoned, each time from the place before (0x141075b90).
    pub reckonings: usize,
}

/// The numbers of `arena::fate`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArenaPlace {
    /// How many times its own radius a place has to be free around a character (0x141068ac0 and 0x141064600 in KovaaKs).
    pub apart: f64,
    /// The square of a way from a hit that is so short that its length counts for the push (0x141063480 there).
    pub short: f64,
    /// The part of the damage that a character with `LifeStealPercent` of 1 gets (0x14106bbf0 there).
    pub share: f64,
    /// How far what kills below the map is below its lowest corner (0x1411129d0 there).
    pub depth: f64,
    /// How large that is (the Blueprint `TriggerRespawner` there).
    pub pit: [f64; 3],
}

/// The numbers of `arena::recall`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArenaRecall {
    /// From which cosine on two turns are so close that one between them needs no angle (0x143cbdad8 in KovaaKs).
    pub straight: f64,
    /// Least time between two points of a curve (0x143be1610 there).
    pub least: f64,
}

/// The numbers of `arena::skins`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArenaSkins {
    /// For how many seconds after the game has drawn a character its bones still move (0x142bc6630).
    pub fresh: f64,
    /// How many seconds after its last step a character that shows a model notes something for its looks (0x141062590).
    pub looks: f64,
    /// How far ahead of the camera the picture begins, in centimetres (`NearClipPlane` in `DefaultEngine.ini`, 0x142aeeef0).
    pub near: f64,
    /// The least width of the box around the capsules of a model along each axis, in centimetres (0x142ea3960).
    pub narrowest: f64,
    /// The least radius and length of a capsule, and the scale of one that is too small in all directions (0x142e93a10).
    pub least: f64,
    /// The biggest scale in all directions with which that happens (0x142e93a10).
    pub tiny: f64,
    /// The biggest difference between the directions of a scale that counts as the same in all of them (0x142e9ea40).
    pub even: f64,
    /// What somebody reads who plays a scenario in which that is missing.
    pub unplayed: String,
}

/// The numbers of `arena::darts`. Those of the engine's movement of projectiles are set in 0x142b80440 in KovaaKs.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArenaDarts {
    /// The radius of a projectile.
    pub radius: f64,
    /// For how long a projectile is still there after it has ended (0x141077280).
    pub after: f64,
    /// How far above the projectile the place is from which it pushes who it hits (0x141078a10).
    pub below: f64,
    /// The longest time in which it moves straight ahead if it falls.
    pub longest: f64,
    /// Into how many ways its movement in a frame is split at most.
    pub rounds: u32,
    /// After how many hits in a frame its next way still does not count as one of these.
    pub bounces: u32,
    /// Slower than this, it stops at a hit.
    pub slowest: f64,
    /// The shortest time for which it still moves (0x143d69634).
    pub instant: f64,
    /// The part of a way up to which it has not moved at all (0x143be1610).
    pub least_part: f64,
    /// The square of the shortest way that it moves (0x1443f7ec0).
    pub least_way: f64,
    /// From which cosine of the angle between them two sides are the same (0x1444013ac).
    pub nearly_same: f64,
    /// Up to which part of its speed away from what it hit it slides along it instead of bouncing off (0x142b8fa60).
    pub flat: f64,
    /// How far before what it hits it stops, as a part of its way: that part, the least and the most length of it, and the part on top of
    /// that (0x142b6e5d0).
    pub back: [f64; 4],
    /// How far it is moved away from what it was in (0x144da484c).
    pub apart: f64,
    /// How deep it counts as in something if nothing says how deep it is (0x143cb5870, asked at 0x142b664b0).
    pub unknown_depth: f64,
    /// How much room it needs around it there (0x144da4850).
    pub room: f64,
}

/// The numbers of `zones::figure`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZonesFigure {
    /// The numbers of the ways of moving in which a character walks in the engine (UE4's EMovementMode, 0x142b39c90 in KovaaKs).
    pub walking: Vec<u8>,
    /// How long a character that has no room to stand up waits until it tries again (0x143be1614 there).
    pub rising: f64,
    /// The radius and half of the height that a capsule has at first (the Blueprint `FPSCharacter`).
    pub first_size: [f64; 2],
    /// How far the eyes of a character are above its middle at first (`FirstPersonCamera` of that Blueprint).
    pub first_eyes: f64,
    /// The speed of the first jump of a character that never gets a profile (`JumpZVelocity` of the engine, 0x142b2c560).
    pub first_jump: f64,
    /// How a character jumps off another one: with which part of its highest speed (0x143e1f1a4), how far up its direction leads for each
    /// part to the side (0x142b37a70), and with which part of the speed of its jumps (+0x15c, 0x142b2c560).
    pub leaving: [f64; 3],
    /// Longest step of the physics in seconds (`MaxPhysicsDeltaTime` in the settings of KovaaKs, 0x142eda420 and 0x142ede310).
    pub step: f64,
    /// How far apart two turns are at most along each axis if they are the same (0x143babb30 in 0x142b6e5d0 there).
    pub same_turn: f64,
    /// The least square of the length of the axis of a turn that the physics notices (0x1801b2d00 in `PhysX3_x64.dll` there).
    pub no_turn: f64,
}

/// The numbers of `zones::pilot`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZonesPilot {
    /// How many habits a bot takes at most at one moment. With habits that take no time, KovaaKs takes one after the other without an
    /// end, so what it does then cannot be followed.
    pub most: usize,
    /// Cosine of half the angle from which on two views count as the same (0x143cbdad8 in KovaaKs).
    pub nearly_same: f64,
}

/// The numbers of `zones::figure::practice`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZonesPractice {
    /// Speed in cm/s that a dash leaves in each direction of the map if it leaves no part of its own (0x14103d940).
    pub least: f64,
    /// Largest angle in degrees between the way back and the direction out of something at which that ends a dash (0x14103deb0).
    pub blunt: f64,
    /// Longest time in seconds in which no key for an ability works (0x141053ef0).
    pub longest_rest: f64,
}

/// The numbers of `zones::tick`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZonesTick {
    /// How far in cm something else has to move a character so that its own frames go on from there. 0x141042480 compares the
    /// square of the way with 0.0001 cm².
    pub moved: f64,
    /// How many of its own frames a character lives through in one of its game at most (+0xb38, 0x141040e70).
    pub most: usize,
}

/// The numbers of `zones::habits`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZonesHabits {
    /// Number of runs of each version.
    pub played: u64,
    /// Length of a run in seconds.
    pub length: f64,
    /// Number of frames between two places that count.
    pub every: usize,
}

/// The numbers of `zones::rebounds`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZonesRebounds {
    /// By how many cm/s a wall changes the speed at least if it throws somebody back.
    pub least: f64,
}

/// The numbers of `zones::hero`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZonesHero {
    /// The height in centimetres below which the world ends (0x142a32bd0 in Aimbeast, with the usual height from 0x1430eb621).
    pub deepest: f64,
    /// How far from the origin the world ends in each direction (0x142a32dd1).
    pub widest: f64,
    /// How many times in a frame the highest point of a jump divides the fall of the player (`MaxJumpApexAttemptsPerSimulation` in
    /// `AB_C_Trainer`).
    pub peaks: usize,
    /// How many jumps the player has until they walk again (`JumpMaxCount`, which `AB_C_Trainer` leaves as the engine has it).
    pub jumps: u32,
    /// For how many seconds the body of the player is still there after it has left the world to a side (0x142e9b72e).
    pub fade: f64,
    /// How far in centimetres the floor can be below the player at the begin of a run so that they stand on it (`Toggle Freeze Character` 280 in
    /// `AB_C_Trainer`).
    pub close: f64,
    /// The square of an acceleration in cm/s² below which it has no direction for a leap (18294 in `AB_C_Trainer`).
    pub still: f64,
}

/// The numbers of `zones::reins`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZonesReins {
    /// How far in centimetres from the middle of the body the places are up to which it looks for walls, and how far above that (`Left`, `Right` and `Back` below
    /// `Movement` in the templates of `AB_C_Trainer`: 500 cm at a quarter of the usual size).
    pub mark: [f64; 2],
}

/// The numbers of `poses`. All of them are in the program of KovaaKs.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Poses {
    /// A part of a pose up to this counts as nothing (0x143bb29ac).
    pub nothing: f64,
    /// A part of a pose from this on counts as all of it (0x143db5478).
    pub whole: f64,
    /// The square of a length below which there is no direction or no way left (0x143babb30, 0x143bb29a8 and 0x144188d64).
    pub flat: f64,
    /// The first number of the cubic formula that is slow at both ends (0x143baf344).
    pub cubic: f64,
    /// How often a way by a power of 2 doubles (0x143baf354 and 0x143dce9d4).
    pub doublings: f64,
    /// What the missing part of a cubic change, its square and its cube are multiplied by for its time (0x142a65530).
    pub shortened: [f64; 3],
    /// How near two places are the same for an arm, and how little more length counts as none (0x143be1610).
    pub near: f64,
    /// Up to how many seconds a frame is too short for the values of a grid of sequences to change (0x143be1610 in 0x142a52ed0).
    pub moment: f64,
    /// How near to opposite two directions are if any half turn will do (0x143d69634).
    pub opposite: f64,
}
