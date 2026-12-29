//! Compares which bots can be hit with the game.

use crate::Kovaaks;
use crate::recorded::{Table, bot, compare_equal, scenario};
use contracts::scenario::Order;
use contracts::scenario::profiles::Range;
use contracts::trainer::{Trainer, find_nothing};

/// Returns the team that the bot in the first slot shares with others, and its distances to the player and to those. All slots
/// have the same bot.
fn distances(teams: &str, bot: &str, damage: i32) -> (Option<i32>, [Option<Range>; 2]) {
    let slots = vec!["A.bot"; teams.split(';').count()].join(";");
    let text = format!(
        "PlayerProfile=Me\nAddedBots={slots}\nMapName=Box.map\nPlayerTeam=1\nBotTeams={teams}\n\
         [Bot Profile]\nName=A\nCharacterProfile=Me\nDodgeProfileNames=D\n{bot}\n\
         [Dodge Profile]\nName=D\nMinTargetDistance=1000\nMaxTargetDistance=3000\nToggleLeftRight=true\n\
         [Character Profile]\nName=Me\nMaxHealth=100\nMaxSpeed=500\nWeaponProfileNames=Gun\n\
         [Weapon Profile]\nName=Gun\nType=Hitscan\nHeadshotCapable=false\nDamagePerShot={damage}\nDamageAtMaxRange={damage}\n[Map Data]\nreflex map version 8"
    );
    let scenario = Kovaaks.read(text.as_bytes(), "File", &find_nothing);
    let scenario = scenario.expect("the scenario is valid").0;
    let bot = scenario.bots.value.kinds[0].profile.as_ref();
    let bot = &bot.expect("the bot is there").value;
    let pattern = &bot.patterns[0].value;
    (bot.team, [pattern.distance, pattern.mate_distance])
}

/// Only a bot that does not aim keeps to others, who have to be in the same team as it, and team 0 is none
/// (`FUN_141038ae0` of KovaaKs 3.9.16). A hit that kills it never gives it the player.
#[test]
fn bots_without_aim_keep_to_their_team() {
    let all = Some(Range::new(1000.0, 3000.0));
    for (teams, bot, damage, team, expected) in [
        ("2;2", "NoAiming=true", 200, Some(2), [None, all]),
        ("2;2", "NoAiming=true", 10, Some(2), [all, all]),
        ("2;2", "NoAiming=false", 200, Some(2), [all, None]),
        ("2", "NoAiming=true", 200, None, [None, None]),
        ("0;0", "NoAiming=true", 200, None, [None, None]),
        ("2;3", "NoAiming=true", 200, None, [None, None]),
    ] {
        let found = distances(teams, bot, damage);
        assert_eq!(found, (team, expected), "{teams}, {bot}, {damage}");
    }
}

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

/// Returns the order of the bots in some slots, and their names. The bots A and B are targets that take turns, and C is in the team of the player.
fn order(slots: &str, teams: &str) -> (Order, Vec<String>) {
    let bots =
        ["A", "B", "C"].map(|name| format!("[Bot Profile]\nName={name}\nCharacterProfile=Me\n"));
    let text = format!(
        "PlayerProfile=Me\nAddedBots={slots}\nMapName=Box.map\nPlayerTeam=1\nBotTeams={teams}\n{}\
         [Bot Rotation Profile]\nName=Both\nProfileNames=A;B\nProfileWeights=1.0;1.0\nRandomized=false\nAllowRepeatEntries=true\n\
         [Character Profile]\nName=Me\nMaxHealth=100\nMaxSpeed=500\n[Map Data]\nreflex map version 8",
        bots.concat()
    );
    let scenario = Kovaaks.read(text.as_bytes(), "File", &find_nothing);
    let bots = scenario.expect("the scenario is valid").0.bots.value;
    let names = bots.kinds.iter().map(|kind| kind.name.clone());
    (bots.order, names.collect())
}

/// A slot goes through its own list (`FUN_14102ad60` of KovaaKs 3.9.16), so bots that help others do not change
/// the order of the targets, wherever their slots are.
#[test]
fn helpers_do_not_change_the_order_of_targets() {
    for (slots, teams) in [
        ("Both.rot", "2"),
        ("Both.rot;C.bot", "2;1"),
        ("C.bot;Both.rot", "1;2"),
        ("Both.rot;C.bot;C.bot", "2;1;1"),
    ] {
        let (order, names) = order(slots, teams);
        assert_eq!(order, Order::InTurn, "{slots}");
        assert_eq!(names[..2], ["A", "B"], "{slots}");
    }
    assert_eq!(order("Both.rot;C.bot", "2;2").0, Order::Random);
}
