//! Tests for what somebody can choose (docs/porting-followup.md, C-123).

use super::*;

/// A change of one choice leaves all others as they are, also if several are changed one after the other.
#[test]
fn choices_do_not_depend_on_each_other() {
    for choice in Choice::ALL {
        let is_on = !choice.is_recommended();
        let choices = Choices::default().with(choice, is_on);
        for other in Choice::ALL {
            let expected = other.is_recommended() != (other == choice);
            assert_eq!(choices.has(other), expected, "{choice:?} {other:?}");
        }
    }
    let all = Choice::ALL
        .into_iter()
        .fold(Choices::default(), |all, choice| {
            all.with(choice, !choice.is_recommended())
        });
    assert!(
        Choice::ALL
            .iter()
            .all(|it| all.has(*it) != it.is_recommended())
    );
}

/// What a page does not send is as recommended.
#[test]
fn missing_choices_are_as_recommended() {
    assert_eq!(Choices::read(|_| None), Choices::default());
    let sent = |key: &str| match key {
        "carried" => Some(0.0),
        "recordings" => Some(1.0),
        _ => None,
    };
    let expected = Choices::default().with(Choice::Carried, false);
    let expected = expected.with(Choice::Recordings, true);
    assert_eq!(Choices::read(sent), expected);
}
