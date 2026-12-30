//! Compares the line of a bot that glides on blocks with the one of its source, for a whole run.

use crate::lines::strays;
use contracts::Effort;
use contracts::scene::{Scene, Show, Wish};
use contracts::trainer::{FileName, Trainer};
use physics::PHYSICS;
use simulation::SIMULATION;
use simulation::session::finish;
use std::collections::BTreeSet;

/// How the report calls the blocks.
const BLOCKS: &str = "blocks that glide";

/// Plays a whole run of a scenario as the converter does.
fn play(
    game: &dyn Trainer,
    file: &[u8],
    find: &dyn Fn(&FileName) -> Option<Vec<u8>>,
    time: f64,
) -> Option<Scene> {
    let wish = Wish {
        time,
        life: None,
        seed: SIMULATION.judge.runs.start,
        frames: None,
        is_plain: true,
        is_uneven: false,
    };
    finish(game.play(file, "File", find, Show::Watch(wish)))?.ok()
}

/// Returns for how many moments a bot is on the other side of the middle of its way than in the source, as a share of all.
fn away(old: &Scene, new: &Scene) -> f64 {
    let sides = [old, new].map(|scene| {
        let track = scene.tracks[0].as_chunks::<6>().0;
        let axis = 1 + widest(track);
        let there = track.iter().filter(|it| it[0] >= 0.0);
        let ends = there.fold([f32::MAX, f32::MIN], |[low, high], it| {
            [low.min(it[axis]), high.max(it[axis])]
        });
        let middle = f32::midpoint(ends[0], ends[1]);
        track.iter().map(move |it| it[axis] > middle)
    });
    let [old, new] = sides;
    let pairs: Vec<_> = old.zip(new).map(|(old, new)| old != new).collect();
    pairs.iter().filter(|differs| **differs).count() as f64 / pairs.len() as f64
}

/// Returns along which of the three axes a bot gets around the most.
fn widest(track: &[[f32; 6]]) -> usize {
    let there = || track.iter().filter(|it| it[0] >= 0.0);
    let span = |axis: usize| {
        let all = there().map(|it| it[axis + 1]);
        all.clone().fold(f32::MIN, f32::max) - all.fold(f32::MAX, f32::min)
    };
    let best = (0..3).max_by(|one, other| span(*one).total_cmp(&span(*other)));
    best.unwrap_or_default()
}

/// Checks the bot of a scenario, if it glides in the conversion.
pub fn check(
    [source, target]: [&dyn Trainer; 2],
    file: &[u8],
    find: &dyn Fn(&FileName) -> Option<Vec<u8>>,
) -> Result<BTreeSet<String>, String> {
    let converted = convert::convert(source, target, file, "File", "File", find, Effort::Quick);
    let gliding = converted
        .ok()
        .filter(|(_, report)| report.to_string().contains(BLOCKS));
    let Some((new, _)) = gliding else {
        return Ok(BTreeSet::from(["do not glide".to_owned()]));
    };
    let parts = |name: &FileName| {
        let mut parts = new.parts.iter();
        let part = parts.find(|part| part.file_name().eq_ignore_ascii_case(&name.to_string()));
        part.map(|part| part.content.clone())
    };
    let whole = PHYSICS.clock.frames as f64 * PHYSICS.clock.frame;
    let old = play(source, file, find, whole).ok_or("the source cannot be played")?;
    let time = old.time_limit.unwrap_or(whole).min(whole);
    let new = play(target, &new.content, &parts, time).ok_or("it cannot be played")?;
    let [least, _, most] = PHYSICS.ground.heights;
    let (beside, turns) = strays(&new, true);
    let away = away(&old, &new);
    if beside > most - least || turns == 0 {
        return Err(format!(
            "BLOCKED: its bot is {beside:.1} cm beside its line after {turns} turns. FIX: something throws it off its block (core/trainers/aimbeast/src/path/shuttles.rs)."
        ));
    }
    if away > 0.5 {
        return Err(format!(
            "BLOCKED: its bot is at the other end of its line for {away:.2} of the run. FIX: its blocks do not turn around with the source."
        ));
    }
    Ok(BTreeSet::from(["stay on their lines".to_owned()]))
}
