//! Plays a scenario and tells what a player who stands still sees of its targets.
//!
//! This whole file belongs to what is remembered of a run, so that every run is played again after a change here.

use crate::memory::{Deed, Find, Mark, Memory, Run};
use contracts::scene::{Scene, Show, Wish};
use contracts::trainer::Trainer;
use simulation::session::finish;

/// Seconds of each run.
const TIME: f64 = 30.0;

/// From which speed on a step is a jump to another place, in degrees a second.
const JUMP: f64 = 400.0;

/// From which one on it is one in centimetres a second.
const LEAP: f64 = 12_000.0;

/// How close something may be to the eyes that still counts, in centimetres.
const CLOSE: f64 = 100.0;

/// What the eyes see of a target: its angles to the side and up in degrees, its radius in degrees, and which part of its distance is level.
type Seen = [f64; 4];

/// Returns what the eyes of a scene see of a target at a moment of its track, if one is there.
fn seen(scene: &Scene, moment: &[f32; 6]) -> Option<Seen> {
    let [kind, x, y, z, size, _] = moment.map(f64::from);
    let bot = scene.bots.get(kind as usize);
    let bot = bot.filter(|bot| kind >= 0.0 && !bot.is_helper)?;
    let eyes = scene.eyes.map(f64::from);
    let [x, y, z] = [x - eyes[0], y - eyes[1], z - eyes[2]];
    let level = x.hypot(y);
    let far = level.hypot(z);
    let radius = (f64::from(bot.radius) * size / far).min(1.0).asin();
    let angles = [y.atan2(x), z.atan2(level), radius].map(f64::to_degrees);
    (far > CLOSE).then_some([angles[0], angles[1], angles[2], level / far])
}

/// Returns how fast a target goes to the side and up or down between two moments, unless it jumps to another place.
fn speeds([one, other]: [&[f32; 6]; 2], [from, to]: [Seen; 2], rate: f64) -> Option<[f64; 2]> {
    let step = |axis: usize| f64::from(other[axis] - one[axis]) * rate;
    let turn = (to[0] - from[0] + 540.0).rem_euclid(360.0) - 180.0;
    let speeds = [turn.abs() * from[3] * rate, (to[1] - from[1]).abs() * rate];
    let is_near =
        step(1).hypot(step(2)).hypot(step(3)) <= LEAP && speeds.iter().all(|it| *it <= JUMP);
    (one[0] == other[0] && is_near).then_some(speeds)
}

/// Returns the mean of each of the kinds in which looks are compared, in a scene until its run is over.
fn look(scene: &Scene) -> [f64; 4] {
    let whole = scene.time_limit.unwrap_or(f64::INFINITY) * scene.rate;
    let (mut moving, mut there, mut moments) = (0.0_f64, 0.0_f64, 0_usize);
    let mut sums = [0.0; 3];
    for track in &scene.tracks {
        let track = track.as_chunks::<6>().0;
        let track = &track[..track.len().min(whole as usize)];
        moments = moments.max(track.len());
        for [one, other] in track.array_windows() {
            let Some(from) = seen(scene, one) else {
                continue;
            };
            there += 1.0;
            sums[2] += from[2];
            let speeds =
                seen(scene, other).and_then(|to| speeds([one, other], [from, to], scene.rate));
            if let Some([side, up]) = speeds {
                moving += 1.0;
                sums = [sums[0] + side, sums[1] + up, sums[2]];
            }
        }
    }
    let [side, up, size] = sums;
    let (moving, all) = (moving.max(1.0), there.max(1.0));
    [
        side / moving,
        up / moving,
        size / all,
        there / moments.saturating_sub(1).max(1) as f64,
    ]
}

/// Writes numbers as text, to the last digit.
pub fn text<const N: usize>(numbers: [f64; N]) -> String {
    let numbers = numbers.map(|it| format!("{:016x}", it.to_bits()));
    numbers.join(",")
}

/// Reads numbers from text.
pub fn numbers<const N: usize>(text: &str) -> Option<[f64; N]> {
    let numbers = text.split(',');
    let numbers = numbers.map(|it| u64::from_str_radix(it, 16).map(f64::from_bits));
    let numbers: Vec<_> = numbers.collect::<Result<_, _>>().ok()?;
    numbers.try_into().ok()
}

/// Plays a scenario with targets that live for some time, or remembers that, and returns what somebody sees of them. Something else can return a mark for what the game has read.
pub fn watch(
    memory: &Memory,
    (game, file, name): (&dyn Trainer, &[u8], &str),
    find: Find,
    life: Option<f64>,
    given: &dyn Fn() -> Mark,
) -> Option<[f64; 4]> {
    let wish = Wish {
        time: TIME,
        life,
        seed: 1,
        frames: None,
        is_plain: false,
        is_uneven: false,
    };
    let run = Run {
        game,
        file,
        name,
        find,
        deed: Deed::Play(wish),
        viewer: include_str!("look.rs"),
        given,
    };
    let seen = memory.look(&run, |find| {
        let scene = finish(game.play(file, name, find, Show::Watch(wish)))?.ok()?;
        Some(text(look(&scene)))
    });
    numbers(&seen?)
}
