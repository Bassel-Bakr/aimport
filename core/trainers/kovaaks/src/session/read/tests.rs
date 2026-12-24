//! Compares who can be hurt with the game.

use crate::recorded::{Finding, Table, bot, compare_equal, scenario};

/// A switch of the scenario or of the character makes the player or a bot invincible. Nothing is
/// known here about the switches for damage by the own team, or about negative damage.
#[test]
fn switches_make_invincible() {
    Table::read("damage").check(&[], 40, |row| {
        let switch = row.text("switch of the target");
        if row.number("damage") < 0.0 || switch.starts_with("Block") {
            return Finding::NoRule;
        }
        let is_player = row.text("target") == "player";
        let key = if is_player {
            "InvinciblePlayer"
        } else {
            "InvincibleBots"
        };
        let top = match row.text("InvinciblePlayer or InvincibleBots of the scenario") {
            "on" => format!("{key}=true"),
            _ => String::new(),
        };
        let scenario = scenario(&top, "", &format!("{switch}=true"));
        let player = scenario.player.as_ref().expect("the player is there");
        let found = if is_player {
            player.value.character.invincible
        } else {
            bot(&scenario).character.invincible
        };
        compare_equal(
            found,
            row.number("health after") == row.number("health before"),
        )
    });
}
