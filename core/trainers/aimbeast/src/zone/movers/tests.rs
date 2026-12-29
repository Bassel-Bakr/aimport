//! Tests for moving blocks that end the run (docs/porting-followup.md, C-118).

use super::*;
use crate::file::format::TagValue;

/// A box whose place is a corner of it.
const BOX: Kind = Kind::corner("End_Game_Block", 100.0);

/// The body of the player is a capsule whose lower end is 2.15 cm above the floor, with a radius of 26 cm. At 20 cm, it is √(26² − 8.15²) = 24.7 cm wide. So a block up to there that the axis of the player touches 52 cm from its middle reaches 27.3 cm to each side. It looks as wide as that, so there is no plate. The block goes to its second end first, after the wait and one end of its timer.
#[test]
fn movers_are_blocks_that_end_the_run() {
    let mover = Mover {
        ends: [Point::new(100.0, 0.0, 50.0), Point::new(-300.0, 0.0, 50.0)],
        wait: 0.5,
        time: 2.0,
        reach: 52.0,
        look: 26.0,
        power: 1.0,
    };
    let shuttles: Vec<_> = Shuttle::all(&mover, &BOX).collect();
    let [shuttle] = shuttles.as_slice() else {
        panic!("there is one: {shuttles:?}");
    };
    let [first, second] = shuttle.blocks;
    let half = 52.0 - (26.0_f64 * 26.0 - 8.15 * 8.15).sqrt();
    assert!(
        (first.scale.x - 2.0 * half / 100.0).abs() < 1e-9,
        "{first:?}"
    );
    assert!((first.scale.z - 0.19).abs() < 1e-9);
    assert!((first.position - second.position - Point::new(400.0, 0.0, 0.0)).length() < 1e-9);
    let fields = shuttle.fields();
    let value = |start: &str| {
        let mut fields = fields.iter();
        let found = fields.find(|tag| tag.name.to_string().starts_with(start));
        found.expect("it has the field").value.clone()
    };
    assert_eq!(value("BlockIndex_"), TagValue::Int(30));
    assert_eq!(value("ShowinGame?_"), TagValue::Bool(true));
    assert_eq!(value("EventTrigger_"), TagValue::Str("TIMER".into()));
    let cycle = TagValue::Str("CHANGE TRANSFORM (CYCLE)".into());
    assert_eq!(value("EventTriggered_"), cycle);
    assert_eq!(value("OnTransformsEndCycle_"), TagValue::Str("LOOP".into()));
    assert_eq!(value("TransformsAmount_"), TagValue::Int(2));
    assert_eq!(value("TransformsInterpolationSpeed_"), TagValue::Float(2.0));
    let [TagValue::Float(every), TagValue::Float(wait)] =
        [value("EventTimer_"), value("InitialStartDelay_")]
    else {
        panic!("they are numbers");
    };
    assert!((every + wait - 0.5).abs() < 1e-6);
    let TagValue::Structs(places) = value("Locations_") else {
        panic!("it is a list");
    };
    let to = second.position.axes().map(|axis| axis as f32);
    assert_eq!(places.elements.len(), 2);
    assert_eq!(places.elements[0][0].value, TagValue::Vector(to));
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
    let shuttles: Vec<_> = Shuttle::all(&mover, &BOX).collect();
    let [core, plate] = shuttles.as_slice() else {
        panic!("there are two: {shuttles:?}");
    };
    assert!(core.blocks[0].scale.x < 0.08, "{core:?}");
    let size = plate.blocks[0].scale;
    assert!(
        (size - Point::new(0.52, 0.52, 0.01)).length() < 1e-9,
        "{size:?}"
    );
    assert_eq!((plate.wait, plate.time), (core.wait, core.time));
}
