//! Tests for moving blocks that end the run (docs/porting-followup.md, C-118).

use super::*;
use crate::file::format::TagValue;

/// A box whose place is a corner of it.
const BOX: Kind = Kind::corner("End_Game_Block", 100.0);

/// Something that the axis of the player touches 52 cm from its middle is a cube of 52 cm, because the body of the player has a radius of 26 cm. It ends the run, and goes to its second end first, after the wait and one end of its timer.
#[test]
fn movers_are_blocks_that_end_the_run() {
    let mover = Mover {
        ends: [Point::new(100.0, 0.0, 50.0), Point::new(-300.0, 0.0, 50.0)],
        wait: 0.5,
        time: 2.0,
        reach: 52.0,
    };
    let shuttle = Shuttle::new(&mover, &BOX);
    let [first, second] = shuttle.blocks;
    assert!((first.scale - Point::new(0.52, 0.52, 0.52)).length() < 1e-9);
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
