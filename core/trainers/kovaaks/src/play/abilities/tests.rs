//! Tests of the abilities of a character, against the code of the game.

use super::*;
use crate::file::format::Document;

/// The end of a name counts in any case (0x141053330 and 0x1414b31c0).
#[test]
fn the_end_of_a_name_counts_in_any_case() {
    let text = "[Movement Ability Profile]\nName=Dash\nMaxCharges=3";
    let document = Document::loaded(text).expect("the text is valid");
    let profiles = Profiles::new(&document.sections);
    let charges = ["Dash.abilmov", "Dash.AbilMov", "DASH.ABILMOV", "Dash.wep"].map(|name| {
        let (_, settings) = ability(&profiles, name)?;
        let most = settings.iter().find(|(name, _)| *name == "charge.most");
        most.map(|(_, value)| *value)
    });
    assert_eq!(charges, [Some(3.0), Some(3.0), Some(3.0), None]);
}
