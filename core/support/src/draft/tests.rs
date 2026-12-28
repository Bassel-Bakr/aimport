//! Tests for the places of items.

use super::*;
use contracts::draft::Change;

/// Asserts that two lists have nearly the same numbers.
#[track_caller]
fn assert_near(found: [f64; 3], expected: [f64; 3]) {
    let mut pairs = found.iter().zip(&expected);
    assert!(
        pairs.all(|(one, other)| (one - other).abs() < 1e-6),
        "{found:?} instead of {expected:?}"
    );
}

/// A block whose place is one of its corners, in a map at the scale 2.
fn block() -> Body {
    let place = Placement {
        position: Point::new(10.0, 20.0, 30.0),
        rotation: Rotation::from_degrees(0.0, 0.0, 90.0),
        scale: Point::new(1.0, 2.0, 4.0),
    };
    Body::new(place, &[Point::default(), Point::new(100.0, 100.0, 100.0)])
}

/// A box around a block is where the block is.
#[test]
fn items_are_around_blocks() {
    let item = block().item("1".to_owned(), "block", String::new(), 2.0);
    assert_near(item.middle, [-180.0, 140.0, 460.0]);
    assert_near(item.size, [200.0, 400.0, 800.0]);
    assert_near(item.turn, [0.0, 0.0, 90.0]);
    assert_near(item.axes[0], [0.0, 1.0, 0.0]);
}

/// Something is where somebody puts it, whatever its pivot is, and stays there without a change.
#[test]
fn items_are_where_they_are_put() {
    let same = block().item(String::new(), "block", String::new(), 2.0);
    let other = [[1.0, 2.0, 3.0], [50.0, 60.0, 70.0], [10.0, 20.0, 30.0]];
    for wanted in [[same.middle, same.size, same.turn], other] {
        let place = block().put(wanted, 2.0).expect("the place is usable");
        let found = Body { place, ..block() }.item(String::new(), "block", String::new(), 2.0);
        let [middle, size, turn] = wanted;
        assert_near(found.middle, middle);
        assert_near(found.size, size);
        assert_near(found.turn, turn);
    }
    assert!(block().put([[f64::NAN; 3]; 3], 2.0).is_err());
}

/// A mirrored block has a usual size, and stays mirrored where somebody puts it.
#[test]
fn mirrored_items_stay_mirrored() {
    let mut mirrored = block();
    mirrored.place.scale = Point::new(-1.0, 2.0, 4.0);
    let item = mirrored.item(String::new(), "block", String::new(), 1.0);
    assert_near(item.middle, [-90.0, -30.0, 230.0]);
    assert_near(item.size, [100.0, 200.0, 400.0]);
    let place = mirrored.put([item.middle, item.size, item.turn], 1.0);
    let place = place.expect("the place is usable");
    assert_near(place.position.axes(), mirrored.place.position.axes());
    assert_near(place.scale.axes(), mirrored.place.scale.axes());
}

/// A flat block stays flat where somebody puts it, but no other block gets as thin.
#[test]
fn flat_items_stay_flat() {
    let mut flat = block();
    flat.place.scale = Point::new(0.0, 2.0, 4.0);
    let item = flat.item(String::new(), "block", String::new(), 2.0);
    let place = flat.put([item.middle, item.size, item.turn], 2.0);
    let place = place.expect("the place is usable");
    assert_near(place.scale.axes(), [0.0, 2.0, 4.0]);
    let place = block().put([[0.0; 3]; 3], 1.0);
    let place = place.expect("the place is usable");
    assert_near(place.scale.axes(), [SUPPORT.draft.smallest / 100.0; 3]);
}

/// A mark keeps its size.
#[test]
fn marks_have_no_size() {
    let mark = Body::mark(block().place);
    let place = mark.put([[1.0; 3], [500.0; 3], [0.0; 3]], 1.0);
    let place = place.expect("the place is usable");
    assert_eq!(place.position, Point::new(1.0, 1.0, 1.0));
    assert_eq!(place.scale, Point::new(1.0, 1.0, 1.0));
}

/// Changes come from a page as JSON.
#[test]
fn changes_are_read() {
    let text = r#"[{"do":"set","group":"top","key":"A","value":"1"},{"do":"copy","item":"3"}]"#;
    let changes: Vec<Change> = serde_json::from_str(text).expect("the changes are valid");
    let expected = Change::Copy {
        item: "3".to_owned(),
    };
    assert_eq!(changes[1], expected);
    assert!(serde_json::from_str::<Change>(r#"{"do":"delete all"}"#).is_err());
}

/// Values must fit to what a setting takes.
#[test]
fn values_are_checked() {
    for (kind, value, is_valid) in [
        ("number", "1.5", true),
        ("number", "inf", false),
        ("number", "x", false),
        ("switch", "true", true),
        ("switch", "yes", false),
        ("text", "a;b", true),
        ("text", "a\nb=c", false),
    ] {
        assert_eq!(check(kind, value).is_ok(), is_valid, "{kind} {value}");
    }
}
