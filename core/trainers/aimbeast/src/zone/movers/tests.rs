//! Tests for moving blocks that end the run (docs/porting-followup.md, C-118).

use super::*;
use crate::file::format::TagValue;
use geometry::mesh::Placement;

/// A box whose place is a corner of it.
const BOX: Kind = Kind::corner("End_Game_Block", 100.0);

/// Returns something that goes back and forth over 4 m in 2 s, and turns for the first time after some seconds.
fn mover(wait: f64) -> Mover {
    Mover {
        ends: [Point::new(100.0, 0.0, 50.0), Point::new(-300.0, 0.0, 50.0)],
        wait,
        time: 2.0,
        reach: 52.0,
        look: 26.0,
        power: 1.0,
    }
}

/// Returns a field of a block by how its name begins.
fn field(shuttle: &Shuttle, start: &str) -> TagValue {
    let fields = shuttle.fields();
    let mut fields = fields.iter();
    let found = fields.find(|tag| tag.name.to_string().starts_with(start));
    found.expect("it has the field").value.clone()
}

/// Returns a number of a block by how its name begins.
fn number(shuttle: &Shuttle, start: &str) -> f64 {
    let TagValue::Float(value) = field(shuttle, start) else {
        panic!("{start} is a number");
    };
    f64::from(value)
}

/// The body of the player is a capsule whose lower end is 2.15 cm above the floor, with a radius of 26 cm. At 20 cm, it is √(26² − 8.15²) = 24.7 cm wide. So a block up to there that the axis of the player touches 52 cm from its middle reaches 27.3 cm to each side. It looks as wide as that, so there is no plate. Its way takes 1.96 s, and begins 0.02 s after that of the source.
#[test]
fn movers_are_blocks_that_end_the_run() {
    let shuttles = Shuttle::all(&mover(0.2), &BOX);
    let [shuttle] = shuttles.as_slice() else {
        panic!("there is one: {shuttles:?}");
    };
    let [first, second] = [shuttle.first, shuttle.turning.places[0]];
    let half = 52.0 - (26.0_f64 * 26.0 - 8.15 * 8.15).sqrt();
    assert!(
        (first.scale.x - 2.0 * half / 100.0).abs() < 1e-9,
        "{first:?}"
    );
    assert!((first.scale.z - 0.19).abs() < 1e-9);
    assert!((first.position - second.position - Point::new(400.0, 0.0, 0.0)).length() < 1e-9);
    assert_eq!(field(shuttle, "BlockIndex_"), TagValue::Int(30));
    assert_eq!(field(shuttle, "ShowinGame?_"), TagValue::Bool(true));
    let texts = [
        ("EventTrigger_", "TIMER"),
        ("EventTriggered_", "CHANGE TRANSFORM (CYCLE)"),
        ("OnTransformsEndCycle_", "LOOP"),
    ];
    for (name, text) in texts {
        assert_eq!(field(shuttle, name), TagValue::Str(text.into()));
    }
    assert_eq!(field(shuttle, "TransformsAmount_"), TagValue::Int(2));
    assert!((number(shuttle, "TransformsInterpolationSpeed_") - 1.96).abs() < 1e-6);
    let every = number(shuttle, "EventTimer_");
    assert!((every + number(shuttle, "InitialStartDelay_") - 0.22).abs() < 1e-6);
    let TagValue::Structs(places) = field(shuttle, "Locations_") else {
        panic!("it is a list");
    };
    let to = second.position.axes().map(|axis| axis as f32);
    assert_eq!(places.elements.len(), 2);
    assert_eq!(places.elements[0][0].value, TagValue::Vector(to));
}

/// The timer of a block goes on while the block moves. A whole number of its ends takes as long as a way of the source, so the blocks never get out of step, and the end before that comes while the block still moves: at least 0.04 s before it arrives, which are two frames at 50 Hz.
#[test]
fn ways_keep_the_time_of_the_source() {
    for time in [0.1, 0.72, 1.74, 2.77, 9.0] {
        let shuttles = Shuttle::all(&Mover { time, ..mover(0.2) }, &BOX);
        let turning = &shuttles[0].turning;
        let ends = time / turning.every;
        assert!((ends - ends.round()).abs() < 1e-9, "{time}: {turning:?}");
        assert!(turning.time < time - 0.039, "{time}: {turning:?}");
        let before = turning.time - (time - turning.every);
        assert!(before > 0.039 || ends < 1.5, "{time}: {turning:?}");
    }
}

/// The source first turns after 1.4 s, so it begins 280 cm before that. One block begins there and is at the first end after 1.4 s and at the second one after 3.4 s, or at most 0.1 s beside that, and then goes below the floor. Another one comes up at the second end in that moment. Until 2026-12-30, the only one began at the second end.
#[test]
fn blocks_begin_where_the_source_does() {
    let mover = mover(1.4);
    let shuttles = Shuttle::all(&mover, &BOX);
    let [opening, steady] = shuttles.as_slice() else {
        panic!("there are two: {shuttles:?}");
    };
    let middle = |block: &Block| {
        let Block {
            position,
            rotation,
            scale,
            ..
        } = *block;
        BOX.filled(&Placement {
            position,
            rotation,
            scale,
        })
        .0
    };
    let [turn, end] = mover.ends;
    assert!((middle(&opening.first).x - (turn.x - 280.0)).abs() < 1e-9);
    let places = &opening.turning.places;
    let when = |place: Point| {
        let near = |block: &Block| (middle(block).x - place.x).abs() < 1e-9;
        let step = places.iter().position(near);
        (step.expect("it is there") + 1) as f64 * opening.turning.time
    };
    assert!((when(turn) - 1.4).abs() < 1e-9);
    assert!((when(end) - 3.4).abs() <= 0.1, "{opening:?}");
    assert!(!opening.turning.repeats && steady.turning.repeats);
    let sunk = [places[places.len() - 1], steady.first];
    assert!(sunk.iter().all(|block| middle(block).z < -1000.0));
    assert!((steady.turning.wait + steady.turning.every - 1.42).abs() < 1e-9);
    assert!(
        (middle(&steady.turning.places[0]) - middle(&places[places.len() - 2])).length() < 1e-9
    );
}

/// If a hit of the source needs the middle of the player, the block is thinner than what everybody saw. A plate of 1 cm on the floor shows that, below the body of the player.
#[test]
fn plates_show_how_wide_something_looks() {
    let mover = Mover {
        ends: [Point::default(), Point::new(500.0, 0.0, 0.0)],
        wait: 0.0,
        time: 1.0,
        reach: 28.0,
        look: 26.0,
        power: 1.0,
    };
    let shuttles = Shuttle::all(&mover, &BOX);
    let [core, plate] = shuttles.as_slice() else {
        panic!("there are two: {shuttles:?}");
    };
    assert!(core.first.scale.x < 0.08, "{core:?}");
    let size = plate.first.scale;
    assert!(
        (size - Point::new(0.52, 0.52, 0.01)).length() < 1e-9,
        "{size:?}"
    );
    assert_eq!(plate.turning.time, core.turning.time);
    assert_eq!(plate.turning.wait, core.turning.wait);
}
