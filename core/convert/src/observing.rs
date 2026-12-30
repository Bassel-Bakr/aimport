//! Lets the bots of a source move by the rules of their own game, so that a new bot can be compared with what is seen of them
//! (docs/porting-followup.md, C-084).

use crate::rebounds::{PARTS, Played};
use contracts::Effort;
use contracts::scenario::Scenario;
use contracts::scenario::profiles::{Bot, Observed, Pattern};
use contracts::scene::{Scene, Show, Wish};
use contracts::trainer::{Alone, FileName};
use geometry::maths::Maths;
use physics::PHYSICS;
use simulation::SIMULATION;
use simulation::session::finish;
use std::cell::RefCell;
use support::parallel::in_parallel;

/// A run in which a bot is alone.
struct Run {
    /// The number of the bot, and that of its pattern.
    who: [usize; 2],
    /// The number from which all chance comes.
    seed: u64,
    /// For how many seconds of the game it lasts.
    time: f64,
    /// Whether it tells how far from the player the bot is, and not in which direction.
    is_long: bool,
}

/// What such a run tells.
enum Told {
    /// The angle in degrees at each look until the bot dies.
    Angles(Vec<f64>),
    /// The distance at fixed times.
    Distances(Vec<f32>),
}

/// Files that a game has asked for, by their names.
type Files = Vec<(String, Option<Vec<u8>>)>;

/// Tells whether something is searched for a pattern that depends on how the bot moves in its map. A bot that counts as slow below its whole speed does so
/// because its game rounds, and only the neutral rules know how often that is.
fn is_judged(pattern: &Pattern) -> bool {
    let turns = pattern.walls.is_some() && pattern.sideways.is_some();
    let least = pattern.walls.and_then(|walls| walls.speed);
    let is_known = least.is_none_or(|share| share < 1.0) && pattern.recording.is_none();
    is_known && (turns || pattern.distance.is_some())
}

/// Tells whether a bot goes from one end of a distance to the other with a pattern by its own times.
fn keeps(pattern: &Pattern) -> bool {
    pattern.distance.is_some() && pattern.forward.is_some()
}

/// Returns the number of the pattern that a bot uses most. A new bot has only one distance, which comes from that one.
fn most_used(bot: &Bot) -> Option<usize> {
    let shares = bot.patterns.iter().map(|pattern| bot.share(&pattern.value));
    let longer = |one: (usize, f64), other: (usize, f64)| if other.1 > one.1 { other } else { one };
    shares.enumerate().reduce(longer).map(|(number, _)| number)
}

/// Lists the runs that a scenario needs. The place of the player has to be known, so there is only one.
fn runs(scenario: &Scenario) -> Vec<Run> {
    let judge = &SIMULATION.judge;
    let map = scenario.geometry.as_ref().map(|map| &map.value);
    let is_known = map.is_some_and(|map| map.player_spawns.len() == 1);
    let kinds = scenario.bots.value.kinds.iter().enumerate();
    let kinds = kinds.filter(|_| is_known && scenario.player.is_some());
    let runs = kinds.flat_map(|(kind, own)| {
        let bot = own.profile.iter().filter(|bot| !bot.value.is_helper);
        let patterns = bot.flat_map(|bot| bot.value.patterns.iter().enumerate());
        let patterns = patterns.filter(|(_, pattern)| is_judged(&pattern.value));
        let main = own.profile.as_ref().and_then(|bot| most_used(&bot.value));
        patterns.flat_map(move |(number, pattern)| {
            let (who, is_kept) = ([kind, number], main == Some(number));
            let short = judge.runs.clone().map(move |seed| Run {
                who,
                seed,
                time: judge.time,
                is_long: false,
            });
            let long = judge.long_runs.clone();
            let long = long.filter(move |_| is_kept && keeps(&pattern.value));
            let long = long.map(move |seed| Run {
                who,
                seed,
                time: PHYSICS.clock.frames as f64 * PHYSICS.clock.frame,
                is_long: true,
            });
            short.chain(long)
        })
    });
    runs.collect()
}

/// Returns how many pictures of a scene are between two looks, if that is a whole number.
fn pictures(scene: &Scene, speed: f64, pause: f64) -> Option<usize> {
    let count = pause * scene.rate / speed;
    let whole = count.round();
    let is_whole = (count - whole).abs() < SIMULATION.judge.least && whole >= 1.0;
    is_whole.then_some(whole as usize)
}

impl Run {
    /// Plays it, and returns what it tells about the bot.
    fn play(&self, source: &Played, scenario: &Scenario) -> Option<Told> {
        let [kind, pattern] = self.who;
        let own = scenario.bots.value.kinds.get(kind)?;
        let pattern = &own.profile.as_ref()?.value.patterns.get(pattern)?.value;
        let speed = scenario.time_scale.value;
        let wish = Wish {
            time: self.time / speed,
            life: None,
            seed: self.seed,
            frames: None,
            is_plain: true,
            is_uneven: false,
        };
        let who = Alone {
            bot: &own.name,
            pattern: &pattern.name,
        };
        let playing = source.game.play_alone(
            source.file,
            source.name,
            source.find_file,
            who,
            Show::Watch(wish),
        )?;
        let scene = finish(playing)?.ok()?;
        let (track, _) = scene.tracks.first()?.as_chunks::<PARTS>();
        let track = track.iter();
        let is_it = |moment: &&[f32; PARTS]| {
            let bot = usize::try_from(moment[0] as i64).ok();
            bot.and_then(|bot| scene.bots.get(bot))
                .is_some_and(|bot| bot.name == own.name)
        };
        let clock = &PHYSICS.clock;
        let eyes = scene.eyes.map(f64::from);
        let away = |moment: &[f32]| [0, 1, 2].map(|axis| f64::from(moment[axis + 1]) - eyes[axis]);
        if self.is_long {
            let pause = clock.sample as f64 * clock.frame;
            let looks = track.step_by(pictures(&scene, speed, pause)?);
            let above = scenario.player.as_ref()?.value.character.eye_height;
            let far = looks.filter(is_it).map(|moment| {
                let [x, y, z] = away(moment);
                x.hypotenuse(y).hypotenuse(z + above) as f32
            });
            return Some(Told::Distances(far.collect()));
        }
        let pause = SIMULATION.judge.look as f64 * clock.frame;
        let looks = track.step_by(pictures(&scene, speed, pause)?);
        let life = looks.skip_while(|it| !is_it(it)).take_while(is_it);
        let angles = life.map(|moment| {
            let [x, y, _] = away(moment);
            y.arctangent_over(x).to_degrees()
        });
        Some(Told::Angles(angles.collect()))
    }
}

/// Returns a scenario whose bots know what is seen of them in their own game, if that may take long and the game can play each alone.
pub(crate) fn observed(source: &Played, scenario: &Scenario, effort: Effort) -> Option<Scenario> {
    if effort != Effort::Thorough {
        return None;
    }
    let runs = runs(scenario);
    let (first, others) = runs.split_first()?;
    let asked = RefCell::new(Files::new());
    let find = |wanted: &FileName| {
        let found = (source.find_file)(wanted);
        asked.borrow_mut().push((wanted.to_string(), found.clone()));
        found
    };
    let listening = Played {
        find_file: &find,
        ..*source
    };
    let first = first.play(&listening, scenario)?;
    let files = asked.into_inner();
    let (game, file, name) = (source.game, source.file, source.name);
    let others = in_parallel(others, |run| {
        let find = |wanted: &FileName| {
            let wanted = wanted.to_string();
            let known = files.iter().find(|(name, _)| *name == wanted)?;
            known.1.clone()
        };
        let source = Played {
            game,
            file,
            name,
            find_file: &find,
        };
        run.play(&source, scenario)
    });
    let mut new = scenario.clone();
    let told = [Some(first)].into_iter().chain(others);
    let mut told = runs.iter().zip(told).peekable();
    while let Some((Run { who, .. }, _)) = told.peek() {
        let who = *who;
        let (mut angles, mut distances, mut is_whole) = (Vec::new(), Vec::new(), true);
        while let Some((_, one)) = told.next_if(|(run, _)| run.who == who) {
            match one {
                Some(Told::Angles(run)) => angles.push(run),
                Some(Told::Distances(run)) => distances.push(run),
                None => is_whole = false,
            }
        }
        let bot = new.bots.value.kinds[who[0]].profile.as_mut()?;
        let pattern = &mut bot.value.patterns[who[1]].value;
        pattern.observed = is_whole.then(|| Observed {
            angles: angles.into(),
            distances: distances.into(),
        });
    }
    Some(new)
}

#[cfg(test)]
mod tests;
