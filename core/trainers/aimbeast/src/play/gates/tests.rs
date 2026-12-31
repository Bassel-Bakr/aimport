//! Tests for what closes spawn points.

use super::*;
use crate::file::files::{Purpose, parse};
use crate::file::format::{StructArray, Tag, TagValue};
use crate::file::parts::{encode, number};
use crate::file::schema::SCENARIO;
use crate::read::settled;
use contracts::report::Report;
use contracts::trainer::FileName;

/// Any other shape than a ball and a box is a ball too, but not for a bot that appears (`Get Spawns In Disable Range` 0 to 96 and `DisableSpawn` 57 to 170 in `AI_Spawn`). A conversion only knows balls and boxes.
#[test]
fn unknown_shapes_are_balls() {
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
    let other = Reach::Unknown(300.0);
    assert_eq!(shapes, [ball, Reach::Box([1.0; 3]), other, other]);
    assert_eq!(reach(2, Purpose::Trial), ball);
}

/// The box of a spawn point leans to a side like the point itself, here by a quarter around the axis ahead.
#[test]
fn boxes_lean_with_their_point() {
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let tag = |name: &'static str, value| Tag {
        name: name.into(),
        array_index: 0,
        value,
    };
    let places = StructArray {
        name: "AISpawnPointsTransform".into(),
        array_index: 0,
        struct_name: "Transform".into(),
        guid: [0; 16],
        elements: vec![vec![
            tag("Rotation", TagValue::Quat([half, 0.0, 0.0, half])),
            tag("Translation", TagValue::Vector([1.0, 2.0, 3.0])),
            tag("Scale3D", TagValue::Vector([1.0; 3])),
        ]],
    };
    let records = vec![
        ("AISpawnPoints", Value::Strs(vec!["a".into()])),
        ("AISpawnPointsTransform", Value::Structs(places)),
    ];
    let map = encode(&MAP, records).expect("the records are small");
    let mut report = Report::default();
    let find = |_: &FileName| Some(map.clone());
    let mut files = Files::new(&find, &mut report).with(Purpose::Play);
    let points = marked(&files.load(&MAP, &[], "Room"));
    let up = points[0].turn.axes()[2];
    assert!(up.z.abs() < 1e-6 && up.y.abs() > 0.999, "{up:?}");
}
