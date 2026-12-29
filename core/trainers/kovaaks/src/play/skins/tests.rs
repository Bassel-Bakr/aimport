//! Tests of which model a character gets by its name, against the code of the game (docs/porting-followup.md, C-110 and "The body after a death").

use super::*;
use crate::file::format::Document;
use crate::file::kinds::CHARACTER;
use crate::file::profiles::Profiles;
use crate::play::plain;

/// Hands the profile of a character with a model to a test. Without one, the profile says nothing about it.
fn with<T>(model: Option<&str>, look: impl FnOnce(&Settings) -> T) -> T {
    let line = model.map_or_else(String::new, |model| format!("CharacterModel={model}\n"));
    let text = format!("[Character Profile]\nName=Me\nMeshHitDetection=true\n{line}");
    let document = Document::loaded(&text).expect("the scenario is valid");
    let profiles = Profiles::new(&document.sections);
    look(&plain::find(&profiles, &CHARACTER, "Me").expect("the profile is there"))
}

/// Models that are made of shapes leave no body, also the usual one that a profile without a name has. One whose mesh has nothing for the physics leaves a
/// body that stays where it is. A name that the game does not know changes nothing (`Set_AllowGibbing`, 0x14104b5b0 and 0x14106b440).
#[test]
fn only_models_with_bones_leave_bodies() {
    for (model, expected) in [
        (None, Some(Corpse::Nothing)),
        (Some(""), Some(Corpse::Nothing)),
        (Some("None"), Some(Corpse::Nothing)),
        (Some("stylized shape"), Some(Corpse::Nothing)),
        (Some("Anime Girl"), Some(Corpse::Nothing)),
        (Some("Pumpkin"), Some(Corpse::Stiff)),
        (Some("Ecto"), Some(Corpse::Loose)),
        (Some("Nobody"), None),
    ] {
        assert_eq!(with(model, corpse), expected, "{model:?}");
    }
}

/// Only a name that is in no list of the game keeps the mesh that a character had (0x14104b5b0). An empty one is that of `None` (0x1415d0e00).
#[test]
fn unknown_names_keep_the_last_mesh() {
    for (name, expected) in [
        ("Nobody", true),
        ("", false),
        ("None", false),
        ("Pumpkin", false),
        ("Ecto", false),
    ] {
        let model = with(Some(name), |body| {
            model(body, (Shape::Cylinder, [30.0, 200.0]), None)
        });
        assert_eq!(model.is_foreign, expected, "{name}");
    }
}
