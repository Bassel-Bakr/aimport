//! Checks that a picture of text labels is one item.

use super::*;
use crate::file::format::Map;
use crate::map::write::show_map;
use crate::read::map as maps;
use contracts::draft::{Item, Label as Text};

/// An empty map.
fn empty() -> Map<'static> {
    Map::Json(show_map(&[]).into())
}

/// Two labels of 200 cm that are 100 cm apart, 500 cm ahead of the origin.
fn writing() -> Writing {
    let label = |y: f64, colour: &str| Text {
        colour: colour.to_owned(),
        text: "|".to_owned(),
        size: 260.0,
        tall: 0.5,
        middle: [500.0, y, 100.0],
    };
    Writing {
        labels: vec![label(-50.0, "ff0000"), label(50.0, "0000ff")],
        turn: [0.0, 0.0, 180.0],
    }
}

/// Returns the only item of a map.
fn only(pieces: &Pieces) -> Item {
    let mut items = pieces.items();
    assert_eq!(items.len(), 1);
    items.remove(0)
}

/// Returns the whole text of a map after it was read once more.
fn read_again(text: &str, scale: f64) -> (usize, String) {
    let map = Map::Json(text.into());
    let pieces = Pieces::read(&map, scale);
    (pieces.items().len(), pieces.text())
}

/// The labels are one item in any map, also after it was saved, and it keeps its settings.
#[test]
fn labels_are_one_item() {
    for scale in [1.0, 2.5] {
        let map = empty();
        let mut pieces = Pieces::read(&map, scale);
        assert_eq!(pieces.write(&writing(), Some("note")), Ok(()));
        let item = only(&pieces);
        let mesh = item.mesh.expect("it is a shape");
        assert_eq!((mesh.labels, mesh.corners), (2, 0));
        assert_eq!(mesh.note.as_deref(), Some("note"));
        let near = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.01);
        assert!(near(item.middle, [500.0, 0.0, 100.0]), "{:?}", item.middle);
        assert!(
            near(item.size, [0.0, 100.0 + 24.0, 130.0 * 0.69]),
            "{:?}",
            item.size
        );
        assert_eq!(read_again(&pieces.text(), scale), (1, pieces.text()));
        assert_eq!(pieces.marks().len(), 1);
    }
}

/// All labels move, turn and grow together, so the colours stay beside each other.
#[test]
fn labels_move_together() {
    let map = empty();
    let mut pieces = Pieces::read(&map, 2.0);
    pieces.write(&writing(), None).expect("there is room");
    let size = only(&pieces).size;
    let wanted = [
        [0.0, 700.0, 300.0],
        [size[0], size[1] * 2.0, size[2] * 3.0],
        [0.0, 0.0, -90.0],
    ];
    assert_eq!(pieces.place("0", wanted), Ok(()));
    let item = only(&pieces);
    for (own, wanted) in [item.middle, item.size].iter().zip(wanted) {
        assert!(
            own.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 0.01),
            "{own:?} {wanted:?}"
        );
    }
    let labels = labels(&pieces.all[0].text).expect("they are labels");
    let places = labels
        .iter()
        .map(|it| (it.place.position * 2.0).axes().map(f64::round));
    assert_eq!(
        places.collect::<Vec<_>>(),
        [[100.0, 700.0, 300.0], [-100.0, 700.0, 300.0]]
    );
    let label = &labels[0];
    assert!((label.size() * 2.0 - 520.0).abs() < 0.01);
    assert!((label.place.scale.z - 0.75).abs() < 1e-5);
}

/// A copy has a number of its own, so the game does not take it for a part of the first one.
#[test]
fn copies_are_apart() {
    let map = empty();
    let mut pieces = Pieces::read(&map, 1.0);
    pieces.write(&writing(), None).expect("there is room");
    pieces.copy("0").expect("it can be copied");
    pieces.write(&writing(), None).expect("there is room");
    let groups: Vec<_> = pieces.all.iter().map(|it| group(&it.text)).collect();
    assert_eq!(groups, [Some(0), Some(1), Some(2)]);
    assert_eq!(read_again(&pieces.text(), 1.0).0, 3);
    pieces.remove("1").expect("it can be removed");
    assert_eq!(pieces.text().matches(LABEL).count(), 4);
}

/// A picture can have large and small labels, which keep their sizes beside each other.
#[test]
fn labels_have_sizes() {
    let map = empty();
    let mut pieces = Pieces::read(&map, 1.0);
    let mut writing = writing();
    writing.labels[1].size = 130.0;
    pieces.write(&writing, None).expect("there is room");
    let size = only(&pieces).size;
    let wanted = [
        [500.0, 0.0, 100.0],
        size.map(|it| it * 2.0),
        [0.0, 0.0, 0.0],
    ];
    assert_eq!(pieces.place("0", wanted), Ok(()));
    let labels = labels(&pieces.all[0].text).expect("they are labels");
    let sizes = labels.iter().map(|it| it.size().round());
    assert_eq!(sizes.collect::<Vec<_>>(), [520.0, 260.0]);
}

/// Labels without a group stay as they were.
#[test]
fn other_labels_stay_alone() {
    let map = empty();
    let mut pieces = Pieces::read(&map, 1.0);
    pieces.write(&writing(), None).expect("there is room");
    let text = pieces.text().replace("\"group\": 0,", "");
    assert_eq!(read_again(&text, 1.0), (2, text));
}

/// The pictures show the cells in their colours, and the conversion says that they are left out.
#[test]
fn labels_are_seen_and_reported() {
    let map = empty();
    let mut pieces = Pieces::read(&map, 1.0);
    pieces.write(&writing(), None).expect("there is room");
    let layout = maps::read_json(&pieces.text(), 1.0);
    assert!(layout.solids.is_empty());
    let colours = layout.looks.iter().flat_map(|look| &look.parts);
    let colours: Vec<_> = colours.map(|part| part.colour).collect();
    assert_eq!(colours, [Some([0, 0, 255]), Some([255, 0, 0])]);
    assert_eq!(layout.left_out.values().sum::<usize>(), 2);
}

/// Labels that make no sense are refused, and so are those in an old map.
#[test]
fn unusable_labels_are_refused() {
    let old = Map::Reflex("reflex map version 8\r\nglobal\r\n".into());
    let refused = Pieces::read(&old, 1.0).write(&writing(), None);
    assert_eq!(refused, Err(NO_LABELS.to_owned()));
    let map = empty();
    let mut pieces = Pieces::read(&map, 1.0);
    let [mut flat, mut odd] = [writing(), writing()];
    flat.labels[1].size = 0.0;
    odd.labels[0].tall = f64::NAN;
    let wrong = [
        flat,
        odd,
        Writing {
            labels: Vec::new(),
            ..writing()
        },
    ];
    for writing in wrong {
        assert_eq!(pieces.write(&writing, None), Err(EMPTY.to_owned()));
    }
}
