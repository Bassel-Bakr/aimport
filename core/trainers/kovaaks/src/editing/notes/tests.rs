//! Tests for the comments with the settings of shapes.

use crate::editing::edit;
use crate::file::format::{Document, Line};
use crate::map::write::show_map;
use contracts::draft::{Change, Coat, Item, Order};

/// Settings with everything that could break a line.
const NOTE: &str = "{\"text\":\"a = b\\n[Map Data]\",\"picture\":\"data:image/png;base64,AA==\"}";

/// Changes a scenario, and returns its new text and what is in its map.
fn change(text: &str, changes: &[Change]) -> (String, Vec<Item>) {
    let mut document = Document::parse(text).expect("the text is valid");
    let order = Order {
        name: "New",
        changes,
    };
    let draft = edit(&mut document, order).expect("the changes are valid");
    let text = String::from_utf8(draft.files.content).expect("it is text");
    (text, draft.sheet.items)
}

/// A shape keeps its settings in the file, in a line that the game skips, until somebody removes it.
#[test]
fn shapes_keep_their_settings() {
    let head = "Name=New\r\nMapScale=1.0\r\n[Character Profile]\r\nName=Me\r\nMaxHealth=1.0\r\n\r\n\
        [Character Profile]\r\nName=b\r\n[Map Data]\r\n";
    let empty = head.to_owned() + &show_map(&[]);
    let coat = Coat {
        colour: "ff8800".to_owned(),
        corners: vec![[500.0, 0.0, 0.0], [500.0, 90.0, 0.0], [500.0, 0.0, 60.0]],
        triangles: vec![[0, 1, 2]],
        light: Vec::new(),
    };
    let shape = Change::Shape {
        coats: vec![coat],
        place: None,
        note: Some(NOTE.to_owned()),
    };
    let (saved, _) = change(&empty, &[shape]);
    let document = Document::parse(&saved).expect("the text is valid");
    let lines = &document.sections[0].lines;
    assert!(matches!(&lines[2], Line::Other(text) if text.starts_with("// AimPort shape ")));
    assert_eq!((lines.len(), document.sections[1].lines.len()), (4, 1));
    let (again, items) = change(&saved, &[]);
    assert_eq!(again, saved);
    let mesh = items[0].mesh.as_ref().expect("it is a mesh");
    assert_eq!(mesh.note.as_deref(), Some(NOTE));
    let item = items[0].id.clone();
    let (gone, _) = change(&saved, &[Change::Remove { item }]);
    assert!(!gone.contains("AimPort"));
}
