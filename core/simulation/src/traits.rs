//! What a scenario looks like to the player, for comparing it with others (docs/app.md, "Similar").

use contracts::scene::{Scene, Traits};
use geometry::space::Point;

/// Count of the numbers of a track for each moment.
const NUMBERS: usize = 6;

/// Centimetres of a metre.
const METRE: f64 = 100.0;

/// Shortest distance that is reckoned with.
const NEAREST: f64 = 1.0;

/// Shortest step of a target across the view that has a direction, as a part of its distance.
const STEP: f64 = 1e-5;

/// Share of the targets that the area has.
const MOST: f64 = 0.8;

/// A target at a moment.
#[derive(Debug, Clone, Copy)]
struct Sight {
    /// The direction to it, with the length 1.
    direction: Point,
    /// Centimetres to it.
    distance: f64,
    /// The angle that it covers from side to side, in degrees.
    size: f64,
}

/// How targets move across the view.
#[derive(Debug, Clone, Copy, Default)]
struct Motion {
    /// All angles that they moved by, in degrees.
    way: f64,
    /// The count of steps.
    steps: f64,
    /// How often they turned around.
    turns: f64,
}

/// Returns what a scene looks like, unless nobody sees a target in it.
pub fn traits(scene: &Scene) -> Option<Traits> {
    let tracks: Vec<_> = scene.tracks.iter().map(|it| sights(scene, it)).collect();
    let moments = tracks.iter().map(Vec::len).max()?;
    let all: Vec<_> = (0..moments).flat_map(|at| apart(&tracks, at)).collect();
    let motion = tracks
        .iter()
        .fold(Motion::default(), |all, it| follow(all, it));
    let steps = motion.steps.max(1.0);
    let style = scene.score.as_ref().map(|score| score.style);
    Some(Traits {
        size: among(all.iter().map(|it| it.size), 0.5)?,
        count: all.len() as f64 / moments as f64,
        area: area(&all)?,
        speed: motion.way / steps * scene.rate,
        turns: motion.turns / steps * scene.rate,
        distance: among(all.iter().map(|it| it.distance), 0.5)? / METRE,
        kill_time: style.and_then(|style| style.kill_time),
        kept: style.map(|style| style.kept),
    })
}

/// Returns the target of a track at each moment, if there is one.
fn sights(scene: &Scene, track: &[f32]) -> Vec<Option<Sight>> {
    let moments = track.as_chunks::<NUMBERS>().0.iter().enumerate();
    moments.map(|(at, it)| sight(scene, at, it)).collect()
}

/// Returns what the player sees of a bot at a moment, if it is there and a target.
fn sight(scene: &Scene, at: usize, numbers: &[f32; NUMBERS]) -> Option<Sight> {
    let [kind, x, y, z, width, _] = numbers;
    let kind = (*kind >= 0.0).then_some(*kind as usize)?;
    let bot = scene.bots.get(kind).filter(|bot| !bot.is_helper)?;
    let moved = scene.player.get(at * 3..at * 3 + 3);
    let eyes = moved.unwrap_or(&scene.eyes);
    let [x, y, z] = [x - eyes[0], y - eyes[1], z - eyes[2]].map(f64::from);
    let distance = length([x, y, z]).max(NEAREST);
    let radius = f64::from(bot.radius * width);
    Some(Sight {
        direction: Point::new(x / distance, y / distance, z / distance),
        distance,
        size: 2.0 * (radius / distance).atan().to_degrees(),
    })
}

/// Returns the targets of a moment. Those that cover each other's middle look like one.
fn apart(tracks: &[Vec<Option<Sight>>], at: usize) -> Vec<Sight> {
    let there = tracks.iter().filter_map(|track| *track.get(at)?);
    there.fold(Vec::new(), |mut all, sight| {
        if !all.iter().any(|other| covers(other, &sight)) {
            all.push(sight);
        }
        all
    })
}

/// Tells whether a target covers the middle of another one.
fn covers(target: &Sight, other: &Sight) -> bool {
    let away = length(between(target.direction, other.direction));
    away.to_degrees() < target.size / 2.0
}

/// Returns the length of a line.
fn length(parts: [f64; 3]) -> f64 {
    parts.iter().map(|part| part * part).sum::<f64>().sqrt()
}

/// Returns how two directions differ.
fn between(from: Point, to: Point) -> [f64; 3] {
    [to.x - from.x, to.y - from.y, to.z - from.z]
}

/// Adds the way of a target.
fn follow(mut motion: Motion, track: &[Option<Sight>]) -> Motion {
    let mut before: Option<[f64; 3]> = None;
    for pair in track.windows(2) {
        let [Some(from), Some(to)] = pair else {
            before = None;
            continue;
        };
        let step = between(from.direction, to.direction);
        let way = length(step);
        motion.way += way.to_degrees();
        motion.steps += 1.0;
        if way > STEP {
            let along = before.map_or(0.0, |old| (0..3).map(|axis| old[axis] * step[axis]).sum());
            motion.turns += f64::from(u8::from(along < 0.0));
            before = Some(step);
        }
    }
    motion
}

/// Returns the angle around the middle of all targets that most of them stay within, in degrees.
fn area(all: &[Sight]) -> Option<f64> {
    let sum = |part: fn(&Point) -> f64| all.iter().map(|it| part(&it.direction)).sum::<f64>();
    let middle = [sum(|it| it.x), sum(|it| it.y), sum(|it| it.z)];
    let whole = length(middle).max(f64::EPSILON);
    let angle = |it: &Sight| {
        let Point { x, y, z } = it.direction;
        let along = (x * middle[0] + y * middle[1] + z * middle[2]) / whole;
        along.clamp(-1.0, 1.0).acos().to_degrees()
    };
    among(all.iter().map(angle), MOST)
}

/// Returns the number that this share of all numbers is not above.
fn among(all: impl Iterator<Item = f64>, share: f64) -> Option<f64> {
    let mut all: Vec<_> = all.collect();
    all.sort_by(f64::total_cmp);
    let last = all.len().checked_sub(1)?;
    all.get((last as f64 * share) as usize).copied()
}

#[cfg(test)]
mod tests;
