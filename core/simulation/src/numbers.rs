//! The numbers of this crate, which are in `constants/simulation.json` (docs/constants.md).

use std::ops;

use constants::Numbers;
use serde::Deserialize;

/// All numbers of this crate.
pub static SIMULATION: Numbers<Simulation> = Numbers::new("simulation");

/// All numbers of this crate, by the module that uses them.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Simulation {
    /// Those of `judge`.
    pub judge: Judge,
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
    /// Those of `session::fire`.
    pub session_fire: SessionFire,
    /// Those of `stage`.
    pub stage: Stage,
    /// Those of `traits`.
    pub traits: Traits,
    /// Those of `zones`.
    pub zones: Zones,
    /// Those of `zones::actor`.
    pub zones_actor: ZonesActor,
    /// Those of `zones::acts`.
    pub zones_acts: ZonesActs,
    /// Those of `zones::crowd`.
    pub zones_crowd: ZonesCrowd,
    /// Those of `zones::glide`.
    pub zones_glide: ZonesGlide,
    /// Those of `zones::habits`.
    pub zones_habits: ZonesHabits,
    /// Those of `zones::hero`.
    pub zones_hero: ZonesHero,
    /// Those of `zones::reins`.
    pub zones_reins: ZonesReins,
}

/// The numbers of `judge`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Judge {
    /// The numbers of the runs. The app does not use them.
    pub runs: ops::Range<u64>,
    /// The numbers of the runs in which its distance to the player is compared, which last longer.
    pub long_runs: ops::Range<u64>,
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

/// The numbers of `session`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Session {
    /// Most real seconds that are played at once.
    pub longest: f64,
}

/// The numbers of `session::fire`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionFire {
    /// Chance of a shot to hit if nobody knows it.
    pub usual: f64,
    /// How far in centimetres a miss is off along each axis.
    pub miss: [f64; 2],
}

/// The numbers of `stage`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    /// Number of places that are tried for a bot until one is free.
    pub tries: u64,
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

/// The numbers of `zones::acts`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZonesActs {
    /// How long nothing more comes from a wall that a bot touches after something did, in seconds.
    pub touch_pause: f64,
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
}

/// The numbers of `zones::glide`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZonesGlide {
    /// Number of frames of the game in each one of the simulation. How long a target stays close to a ceiling depends
    /// on them.
    pub steps: usize,
    /// Smallest and largest factor for a way that begins anew because a floor or a ceiling is too close.
    pub renewed: [f64; 2],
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

/// The numbers of `zones::hero`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZonesHero {
    /// How far in centimetres a player can fall below the spawn point before a new life begins.
    pub deepest: f64,
}

/// The numbers of `zones::reins`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZonesReins {
    /// How near in centimetres a wall is that the next direction leads away from.
    pub near: f64,
}
