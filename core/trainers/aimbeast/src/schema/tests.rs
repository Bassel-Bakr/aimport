//! Tests for the list of classes.

use std::collections::HashSet;

use super::*;
use crate::Aimbeast;
use contracts::trainer::extensions;

/// No class has two types for a property.
#[test]
fn properties_have_one_type() {
    for class in CLASSES {
        let names = class.properties.iter().flat_map(|(_, names)| *names);
        let unique: HashSet<_> = names.clone().collect();
        assert_eq!(unique.len(), names.count(), "{}", class.path);
    }
}

/// The game lists the files of every class.
#[test]
fn the_game_knows_every_class() {
    let known = CLASSES.map(|class| class.extension);
    assert_eq!(extensions(&Aimbeast), known);
}
