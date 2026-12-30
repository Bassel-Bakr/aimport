//! Tests for what closes spawn points.

use super::*;
use crate::file::files::{Purpose, parse};
use crate::file::parts::{encode, number};
use crate::file::schema::SCENARIO;
use crate::read::settled;

/// Only two shapes close anything around a bot. A run closes nothing for any other number, and a conversion still takes a ball for it (`Get Spawns In Disable Range` 0 to 82 in `AI_Spawn`).
#[test]
fn unknown_shapes_close_nothing() {
    let reach = |shape: i32, purpose: Purpose| {
        let records = vec![
            ("SpawnOverlapProtectionShape", Value::Int(shape)),
            ("SpawnOverlapProtectionRadius", number(300.0)),
        ];
        let file = encode(&SCENARIO, records).expect("the records are small");
        let file = parse(&file, &SCENARIO).expect("the file is right");
        settled(&file, purpose, |settings| reach(settings, [1.0; 3]))
    };
    let ball = Reach::Ball(300.0);
    let shapes = [0, 1, 2, -1].map(|shape| reach(shape, Purpose::Play));
    let nothing = Reach::Ball(f64::NEG_INFINITY);
    assert_eq!(shapes, [ball, Reach::Box([1.0; 3]), nothing, nothing]);
    assert_eq!(reach(2, Purpose::Trial), ball);
}
