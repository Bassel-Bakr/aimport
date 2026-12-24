//! Tests for the colours.

use super::*;

/// Only flat materials have a colour, and each section of a mesh has that of its own surface.
#[test]
fn sections_have_the_colour_of_their_surface() {
    let map = r#"{"materialSets":[
        {"wall":{"material":"MI_WA_PureColor","properties":[{"name":"Tint","value":"ff8800ff"}]}},
        {"wall":{"material":"Bricks","properties":[{"name":"Tint","value":"0088ffff"}]},
         "ramp":{"material":"MI_WA_PureColor","properties":[{"name":"Tint","value":"0088ffff"}]}}]}"#;
    let map: Value = serde_json::from_str(map).expect("it is JSON");
    let colours = Colours::of(&map);
    let surfaces = r#"[{"group":1,"surface":"ramp"},{"group":0,"surface":"wall"},{"group":1,"surface":"wall"}]"#;
    let surfaces: Value = serde_json::from_str(surfaces).expect("it is JSON");
    let found = [0, 1, 2, 3].map(|section| colours.find(&surfaces, section));
    let expected = [Some([0, 0x88, 0xff]), Some([0xff, 0x88, 0]), None, None];
    assert_eq!(found, expected);
}
