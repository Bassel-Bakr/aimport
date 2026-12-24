//! Compares which bots and players can be hit with the game.

use crate::recorded::{Finding, Table, bot, compare_equal, scenario};

/// Hits on a bot count unless it is in the player's team or says no.
#[test]
fn hits_on_mates_do_not_count() {
    Table::read("c020_scoring").check(&[], 0, |row| {
        let [player, bots] = ["team of the shooter", "team of the bot"].map(|key| row.text(key));
        let top = format!("PlayerTeam={player}\nBotTeams={bots}");
        let keys = ["DisableScoring", "Untargetable"].map(|key| format!("{key}={}", row.text(key)));
        let scenario = scenario(&top, &keys.join("\n"), "");
        compare_equal(bot(&scenario).scores, row.number("hits counted") == 1.0)
    });
}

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
