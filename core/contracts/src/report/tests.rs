//! Tests of the report.

use super::{Chapter, Note, Report};

/// Returns a note with two of its parts.
fn note(key: &'static str) -> Note {
    Note {
        key,
        chapter: Chapter::Bots,
        title: "Walls that throw bots up".to_owned(),
        summary: "Events do that now.".to_owned(),
        before: vec!["The walls lean.".to_owned()],
        after: Vec::new(),
        differences: Vec::new(),
        changes: vec![
            "Keep the event.".to_owned(),
            "Its power is the speed.".to_owned(),
        ],
    }
}

/// Notes come before all that a conversion has lost, with the parts that they have.
#[test]
fn notes_come_first() {
    let mut report = Report::default();
    report.add(&["A=1".to_owned()], None, &["the game has nothing like it"]);
    report.note(note("wall-pushes"));
    let expected = "Good to know:\n  Walls that throw bots up: Events do that now.\n      In the original:\n        - The walls lean.\n      \
                    If you change it:\n        - Keep the event.\n        - Its power is the speed.\nNot converted:\n  A=1\n      \
                    the game has nothing like it\n0 settings are at their defaults.\n";
    assert_eq!(report.to_string(), expected);
}

/// A note that several bots give is there once, with the texts of all of them.
#[test]
fn notes_are_there_once() {
    let mut report = Report::default();
    report.note(note("wall-pushes"));
    report.note(note("one-list"));
    report.note(Note {
        before: vec!["The walls lean.".to_owned(), "The roof leans.".to_owned()],
        ..note("wall-pushes")
    });
    let keys: Vec<_> = report.notes.iter().map(|note| note.key).collect();
    assert_eq!(keys, ["wall-pushes", "one-list"]);
    assert_eq!(
        report.notes[0].before,
        ["The walls lean.", "The roof leans."]
    );
    assert_eq!(report.notes[0].changes, note("").changes);
}
