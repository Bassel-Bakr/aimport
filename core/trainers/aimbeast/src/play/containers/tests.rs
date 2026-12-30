//! Tests for how containers change.

use super::*;
use crate::file::format::{StructArray, Tag, TagValue};

/// Builds a field of a container.
fn tag(name: &'static str, value: TagValue) -> Tag {
    Tag {
        name: name.into(),
        array_index: 0,
        value,
    }
}

/// Builds a list of places, sizes or turns.
fn list(name: &'static str, triples: &[[f32; 3]]) -> Tag {
    let triples = triples
        .iter()
        .map(|triple| vec![tag("Vector", TagValue::Vector(*triple))]);
    let list = StructArray {
        name: name.into(),
        array_index: 0,
        struct_name: "Vector".into(),
        guid: [0; 16],
        elements: triples.collect(),
    };
    tag(name, TagValue::Structs(list))
}

/// A container goes to all of its places in a run. For those without a turn or a size in the other lists, the game reads zeros (`Container` 5289 to 5466). A conversion leaves such places out.
#[test]
fn containers_go_to_all_of_their_places() {
    let fields = [
        list(
            "Locations_84_DD51EB474C3F82414D3F6780FB8B71C3",
            &[[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]],
        ),
        list("Rotations_86_526E963E4B905EA05E347DAA37A46ECC", &[[0.0; 3]]),
        list("Scales_83_8E8FD2844124E81E70BCD5B61D6E3105", &[[2.0; 3]]),
    ];
    let container = Thing {
        fields: &fields,
        place: STILL,
        turn: [0.0, 0.0, 0.0, 1.0],
    };
    assert_eq!(places(&container, false).len(), 1);
    let all = places(&container, true);
    let [first, second] = &all[..] else {
        panic!("it has two places, not {}", all.len());
    };
    assert_eq!(first.scale, Point::new(2.0, 2.0, 2.0));
    assert_eq!(second.position, Point::new(4.0, 5.0, 6.0));
    assert_eq!(second.scale, Point::default());
}
