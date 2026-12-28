//! Tests for the list of classes.

use std::collections::HashSet;

use super::*;
use crate::Aimbeast;
use contracts::trainer::extensions;

/// No class has two types for a property, also if only the case of its name differs.
#[test]
fn properties_have_one_type() {
    for class in CLASSES {
        let names = class.properties.iter().flat_map(|(_, names)| *names);
        let names = names.map(|name| name.to_ascii_lowercase());
        let unique: HashSet<_> = names.clone().collect();
        assert_eq!(unique.len(), names.count(), "{}", class.path);
    }
}

/// A name with another case is the same property.
#[test]
fn names_ignore_their_case() {
    assert_eq!(WEAPON.kind("FireRate"), Some(Kind::Float));
    assert_eq!(WEAPON.kind("Firerate"), Some(Kind::Float));
    assert_eq!(WEAPON.kind("Firerates"), None);
}

/// The game lists the files of every class.
#[test]
fn the_game_knows_every_class() {
    let known = CLASSES.map(|class| class.extension);
    assert_eq!(extensions(&Aimbeast), known);
}
