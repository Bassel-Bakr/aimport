//! Tests for the names and the order of sections.

use crate::file::templates::AIM;
use crate::file::templates::BOT;
use crate::file::templates::CHARACTER;
use crate::file::templates::DASH;
use crate::file::templates::DODGE;
use crate::file::templates::ROTATION;
use crate::file::templates::WEAPON;
use super::*;
use crate::file::kinds;

/// Profiles that differ get different names, and equal ones share theirs.
#[test]
fn names_are_unique() {
    let mut sections = Sections::default();
    let mut add = |name: &str, health: &str| {
        sections.add(&CHARACTER, name, vec![("MaxHealth", health.to_owned())])
    };
    assert_eq!(add(" A;b,c\n", "1.0"), "A_b_c_");
    assert_eq!(add("a_B_C_", "1.0"), "A_b_c_");
    assert_eq!(add("a_B_C_", "2.0"), "a_B_C_ (2)");
    assert_eq!(add("", "1.0"), "Unnamed");
    assert_eq!(sections.add(&DODGE, "A_b_c_", Vec::new()), "A_b_c_");
    assert_eq!(sections.add(&BOT, "x", Vec::new()), "x");
    let sections = sections.into_sections();
    let kinds: Vec<_> = sections.iter().map(|section| &section.name).collect();
    let body = "Character Profile";
    assert_eq!(kinds, ["Bot Profile", body, body, body, "Dodge Profile"]);
    let name = Line::Pair {
        key: "Name".into(),
        value: "x".into(),
    };
    assert_eq!(sections[0].lines[0], name);
    assert_eq!(sections[0].lines.last(), Some(&Line::Other("".into())));
}

/// The reader knows every key of a template, and nothing in one is lost.
#[test]
fn templates_have_no_losses() {
    for (template, kind) in [
        (&BOT, &kinds::BOT),
        (&ROTATION, &kinds::ROTATION),
        (&CHARACTER, &kinds::CHARACTER),
        (&DODGE, &kinds::DODGE),
        (&WEAPON, &kinds::WEAPON),
        (&DASH, &kinds::DASH),
    ] {
        assert_eq!(template.name, kind.name);
        let mut sections = Sections::default();
        sections.add(template, "a", Vec::new());
        let sections = sections.into_sections();
        let losses = kind.read(Some(&sections[0])).losses();
        assert_eq!(losses, Vec::<&str>::new(), "{}", kind.name);
    }
    assert_eq!(AIM.pairs[0].0, "Name");
    assert_eq!(AIM.pairs.len(), 29);
}
