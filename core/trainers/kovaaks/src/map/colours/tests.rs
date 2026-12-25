//! Tests for the colours.

use super::*;

/// Only flat materials have a colour, and each section of a mesh has that of its own surface.
#[test]
fn sections_have_the_colour_of_their_surface() {
    let map = r#"{"materialSets":[
        {"wall":{"material":"MI_WA_PureColor","properties":[{"name":"Tint","value":"ff8800ff"},{"name":"FullBright","value":0.0}]}},
        {"wall":{"material":"Bricks","properties":[{"name":"Tint","value":"0088ffff"}]},
         "ramp":{"material":"MI_WA_PureColor","properties":[{"name":"Tint","value":"0088ffff"}]}}]}"#;
    let map: Value = serde_json::from_str(map).expect("it is JSON");
    let colours = Colours::of(&map);
    let surfaces = r#"[{"group":1,"surface":"ramp"},{"group":0,"surface":"wall"},{"group":1,"surface":"wall"}]"#;
    let surfaces: Value = serde_json::from_str(surfaces).expect("it is JSON");
    let found = [0, 1, 2, 3].map(|section| colours.find(&surfaces, section));
    let tint = |colour, is_lit| Some(Tint { colour, is_lit });
    let expected = [
        tint([0, 0x88, 0xff], false),
        tint([0xff, 0x88, 0], true),
        None,
        None,
    ];
    assert_eq!(found, expected);
}
