//! Plays what goes back and forth and ends the run at a touch (docs/porting-followup.md, C-118).

use aimbeast::Aimbeast;
use contracts::report::Report;
use contracts::scenario::Sourced;
use contracts::scenario::map::{Map, Mover, Spawn};
use contracts::scene::{Block, Scene, Show, Wish};
use contracts::trainer::{FileName, Trainer, find_nothing};
use contracts::{Effort, Options};
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::{Point, Rotation};
use kovaaks::Kovaaks;
use simulation::session::finish;

/// Seconds that are played.
const TIME: f64 = 30.0;

/// How far a mover is from the middle of its way to its second end, as a part of the way, so many seconds after the begin of the run.
fn part(mover: &Mover, now: f64) -> f64 {
    let ways = (now - mover.wait) / mover.time;
    let beside = ways.rem_euclid(2.0);
    if beside < 1.0 { beside } else { 2.0 - beside }
}

/// Plays a wide floor with some movers in the other game.
fn play(movers: &[Mover], frames: u32) -> Scene {
    let text = "PlayerProfile=Me\nAddedBots=A.bot\nMapName=Box.map\nTimelimit=60\n[Character Profile]\nName=Me\nMaxHealth=100\n[Map Data]\nreflex map version 8";
    let read = Kovaaks.read(text.as_bytes(), "File", &find_nothing);
    let mut scenario = read.expect("the scenario is valid").0;
    scenario.geometry = Some(Sourced::unsourced(Map {
        solids: vec![Solid {
            shape: Shape::Box,
            position: Point::new(0.0, 0.0, -50.0),
            rotation: Rotation::default(),
            size: Point::new(9000.0, 9000.0, 100.0),
            surface: Surface::Wall,
        }],
        player_spawns: vec![Spawn {
            position: Point::new(-4000.0, -4000.0, 100.0),
            ..Spawn::default()
        }],
        movers: movers.to_vec(),
        ..Map::default()
    }));
    let options = Options::from(Effort::Quick);
    let new = Aimbeast.write(&scenario, options, &mut Report::default());
    let new = new.expect("it can be written");
    let find_file = |name: &FileName| {
        let mut parts = new.parts.iter();
        let part = parts.find(|part| part.file_name().eq_ignore_ascii_case(&name.to_string()));
        part.map(|part| part.content.clone())
    };
    let wish = Wish {
        time: TIME,
        life: None,
        seed: 1,
        frames: Some(frames),
    };
    let scene = finish(Aimbeast.play(&new.content, "File", &find_file, Show::Watch(wish)));
    scene.expect("it is played").expect("it is valid")
}

/// Returns where the balls are for which blocks stand, at each moment of a scene.
fn balls(scene: &Scene) -> Vec<Vec<Point>> {
    let count = (TIME * scene.rate) as usize;
    let mut moments = vec![Vec::new(); count];
    for block in scene.blocks.iter().filter(|block| block.ball.is_some()) {
        let mut state = block.state;
        let mut changes = block.changes.iter().peekable();
        for (moment, places) in moments.iter_mut().enumerate() {
            while let Some(change) = changes.next_if(|it| it.moment <= moment) {
                state = change.state;
            }
            places.push(middle(block, &state));
        }
    }
    moments
}

/// Returns where the middle of a block is.
fn middle(block: &Block, state: &contracts::scene::BlockState) -> Point {
    let corners = block
        .things
        .iter()
        .flat_map(|thing| thing.sides.iter().flatten());
    let corners: Vec<_> = corners.map(|it| Point::from(it.map(f64::from))).collect();
    let sum = corners.iter().fold(Point::default(), |sum, it| sum + *it);
    let own = (sum * (1.0 / corners.len() as f64)).axes();
    let axes = state.axes.iter().zip(own);
    let place = Point::from(state.place.map(f64::from));
    axes.fold(place, |place, (axis, own)| {
        place + Point::from(axis.map(f64::from)) * own
    })
}

/// Whoever stands still is touched when the source touches them, and whoever learns the ways of the bots finds the same gaps. So a block is where its bot is from the first moment to the last, whether the bot first turns soon or late, at 60, 240 and 960 frames per second. Until 2026-12-30, a block began at the other end of its way: in "The World's Hardest Scenario", one of them ended the run after 0.2 s and not after 2 s.
#[test]
fn blocks_stay_in_step_with_their_bots() {
    let times = [
        [0.12, 0.72],
        [0.63, 0.72],
        [2.23, 2.77],
        [0.56, 2.77],
        [1.71, 1.74],
    ];
    let movers: Vec<_> = times
        .iter()
        .enumerate()
        .map(|(row, [wait, time])| Mover {
            ends: [-1.0, 1.0].map(|end| Point::new(300.0 * end, 500.0 * row as f64, 0.0)),
            wait: *wait,
            time: *time,
            reach: 28.0,
            look: 26.0,
            power: 1.0,
        })
        .collect();
    for frames in [1, 4, 16] {
        let scene = play(&movers, frames);
        for (moment, places) in balls(&scene).iter().enumerate() {
            let now = moment as f64 / scene.rate;
            for mover in &movers {
                let [first, second] = mover.ends;
                let way = second - first;
                let place = first + way * part(mover, now);
                let near = places.iter().map(|it| {
                    let step = *it - place;
                    Point::new(step.x, step.y, 0.0).length()
                });
                let near = near.fold(f64::INFINITY, f64::min);
                let late = near / (way.length() / mover.time);
                let is_opening = now < mover.wait + mover.time + 0.1;
                let limit = if is_opening { 0.2 } else { 0.05 };
                assert!(
                    late < limit,
                    "BLOCKED: after {now:.2} s with {} frames per second, the nearest block is {near:.0} cm from its bot, {late:.2} s of its way (first turn after {} s, {} s per way). A block has to begin where the bot does and to keep its time (`Shuttle::pair`), not to begin at an end.",
                    60 * frames,
                    mover.wait,
                    mover.time
                );
            }
        }
    }
}
