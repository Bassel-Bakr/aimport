//! Checks what somebody sees of text labels.

use super::*;
use crate::KOVAAKS;
use geometry::space::Rotation;

/// Builds a label with letters of 26, whose signs are 6 apart, for somebody who looks along the axis forward.
fn label(text: &str, [y, z]: [f64; 2]) -> Label {
    Label {
        place: Placement {
            position: Point::new(100.0, y, z),
            rotation: Rotation::from_degrees(0.0, 0.0, 180.0),
            scale: Point::new(1.0, 1.0, 1.0),
        },
        group: Some(3),
        size: 26.0,
        colour: [1, 2, 3],
        text: text.to_owned(),
    }
}

/// The game takes the light of a colour, and all colours come back from it nearly as they were.
#[test]
fn colours_become_light() {
    assert_eq!([0, 128, 255].map(dimmed), [0, 55, 255]);
    for part in 60..=255 {
        assert!(lit(dimmed(part)).abs_diff(part) <= 2, "{part}");
    }
    assert_eq!(parse("ff8000ff"), Some([255, 128, 0]));
    assert_eq!(parse("red"), None);
}

/// A label is read with its letters, and nothing else is one.
#[test]
fn labels_are_read() {
    let text = r#"{"name":"TextLabel","location":"1, 2, 3","rotation":"0, 0, 180","scale":"1, 1, 2","group":7,
        "properties":[{"name":"Text","value":"| |"},{"name":"TextColor","value":"ff0000ff"},{"name":"FontSize","value":13.0}]}"#;
    let read = |text: &str| read(&serde_json::from_str(text).expect("it is JSON"));
    let label = read(text).expect("it is a label");
    assert_eq!(
        (label.group, label.size, label.colour),
        (Some(7), 13.0, [255, 0, 0])
    );
    assert_eq!((label.text.as_str(), label.steps()), ("| |", [3.0, 26.0]));
    assert_eq!(read(&text.replace("TextLabel", "Waypoint")), None);
}

/// The first sign of a line is on the left of somebody who reads it, and the first line is at the top.
#[test]
fn signs_are_where_somebody_reads_them() {
    let label = label("| \n |", [0.0, 0.0]);
    let bars = label.bars();
    let middles = bars
        .iter()
        .map(|[left, right, low, high]| [left + right, low + high]);
    let middles: Vec<_> = middles
        .map(|it| it.map(|end| (end / 2.0).round()))
        .collect();
    assert_eq!(middles, [[-3.0, 13.0], [3.0, -13.0]]);
    let other = Placement {
        position: Point::default(),
        ..label.place
    };
    let corners = label.corners(&other).into_iter();
    let corners = corners.map(|corner| other.rotation.apply(corner));
    let leftmost = corners.fold(0.0, |least: f64, corner| least.min(corner.y));
    assert!(
        (leftmost + 3.0 + 6.0 * KOVAAKS.map_labels.wide / 2.0).abs() < 1e-9,
        "{leftmost}"
    );
}

/// Letters count as large as their text.
#[test]
fn letters_have_a_size() {
    assert_eq!(
        label("ab\nc", [0.0, 0.0]).filled(),
        [[-6.0, 6.0, -26.0, 26.0]]
    );
}

/// Labels that fill the gaps of each other are seen as one rectangle.
#[test]
fn cells_become_one_rectangle() {
    let row = |z: f64| [-2.0, 0.0, 2.0].map(|y| label("|||\n|||", [y, z]));
    let labels = [row(0.0), row(13.0)].concat();
    let look = look(&labels).expect("somebody sees it");
    assert!(look.solids.is_empty());
    let [part] = &look.parts[..] else {
        panic!("one colour: {:?}", look.parts);
    };
    assert_eq!((part.colour, part.triangles.len()), (Some([1, 2, 3]), 2));
    let corners = part.triangles.as_flattened();
    let (low, high) = geometry::space::bounds(corners);
    assert!((low.x - 100.0).abs() < 1e-9 && (high.x - 100.0).abs() < 1e-9);
    assert!(
        (high.y - low.y - (3.0 * 6.0 + 0.4)).abs() < 0.01,
        "{low:?} {high:?}"
    );
    assert!(
        (high.z - low.z - (4.0 * 13.0 + 0.38 * 13.0)).abs() < 0.01,
        "{low:?} {high:?}"
    );
}

/// Usual texts are not shown.
#[test]
fn letters_are_not_seen() {
    assert_eq!(look(&[label("Hello", [0.0, 0.0])]), None);
}
