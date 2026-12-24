//! Reads how bots react to the strafes and the sight of the player.
//!
//! No other setting of the model stands for these reactions. A bot that follows the strafes of the
//! player has its own ones whenever the player has none, so nothing is lost with a player who
//! cannot move. A bot that dies at the sight of the player gets a life time, and one that goes back to
//! its spawn point for less than a frame shows nothing of it (docs/porting-followup.md, C-054).

use super::fuses::Fuse;
use crate::model::profiles::{Change, Character, Pattern};
use crate::model::{Scenario, Sourced};
use crate::settings::Settings;

/// Reason for a bot that follows the strafes of the player.
const FOLLOWS: &str = "it goes on with its own strafes while the player strafes, instead of following \
                       the player or moving against that";

/// Reason for a bot that goes back when it sees the player.
const RETURNS: &str = "it does not go back to its spawn point when it sees the player";

/// Shortest time in seconds of a way back that shows.
const FRAME: f64 = 1.0 / 60.0;

/// Reads after which time a bot kills itself because it sees the player, if it does that with one of its
/// movement profiles. It counts as seen at once.
pub(super) fn fuse(profiles: &[Settings], character: &Character) -> Option<Sourced<Fuse>> {
    let keys = ["LOSReactKillBotTimerMin", "LOSReactKillBotTimerMax"];
    let kills = profiles.iter().filter(|it| it.flag("LOSReactKillBot"));
    let lives: Vec<_> = kills.map(|it| it.range(keys[0], keys[1]).mean()).collect();
    let life = lives.iter().sum::<f64>() / lives.len() as f64;
    (life > 0.0 && character.health > 0.0).then(|| {
        Sourced::unsourced(Fuse {
            life,
            health: character.health,
            blast: 0.0,
        })
    })
}

/// Forgets the reason for a movement profile with which a bot goes back to its spawn point for less than
/// a frame.
pub(super) fn forget_short_ways(profile: &mut Sourced<Settings>) {
    if profile.value.signed("LOSReactDurationMax") < FRAME {
        profile.caveats.retain(|caveat| *caveat != RETURNS);
    }
}

/// Lets hits only turn a bot around if all its movement profiles follow the player, because none is left
/// then that it could take instead.
fn keep_followers(patterns: &mut [Sourced<Pattern>]) {
    let follows = |it: &Sourced<Pattern>| it.caveats.contains(&FOLLOWS);
    if !patterns.iter().all(follows) {
        return;
    }
    let reactions = patterns
        .iter_mut()
        .filter_map(|it| it.value.reaction.as_mut());
    for reaction in reactions.filter(|it| it.change == Change::Unfollow) {
        reaction.change = Change::Sideways;
    }
}

/// Settles what hits do to bots that follow the strafes of the player. Forgets the reasons for that if
/// there are no strafes, or if the bot has no speed for its own.
pub(super) fn settle_followers(scenario: &mut Scenario) {
    let player = scenario.player.as_ref();
    let is_still = player.is_some_and(|it| it.value.character.movement.speed == 0.0);
    let kinds = scenario.bots.value.kinds.iter_mut();
    for bot in kinds.filter_map(|kind| kind.profile.as_mut()) {
        let bot = &mut bot.value;
        keep_followers(&mut bot.patterns);
        if !is_still && bot.character.movement.speed > 0.0 {
            continue;
        }
        for pattern in &mut bot.patterns {
            pattern.caveats.retain(|caveat| *caveat != FOLLOWS);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{FOLLOWS, RETURNS};
    use crate::contracts::trainer::{Trainer, find_nothing};
    use crate::games::kovaaks::Kovaaks;
    use crate::model::Sourced;
    use crate::model::profiles::{Bot, Change};

    /// Reason for a bot that dies some time after it sees the player.
    const DIES: &str = "it dies a time after it appears, not after it first sees the player";

    /// Reads the bot of a scenario whose player and bot have these speeds, and whose only movement
    /// profile has these settings.
    fn bot(speeds: [f64; 2], dodge: &str) -> Sourced<Bot> {
        let [player, body] = speeds;
        let text = format!(
            "PlayerProfile=Me\nAddedBots=A.bot\nMapName=Box.map\n\
             [Bot Profile]\nName=A\nCharacterProfile=Body\nDodgeProfileNames=Dodge\n\
             DodgeProfileWeights=1\n[Character Profile]\nName=Me\nMaxSpeed={player}\n\
             [Character Profile]\nName=Body\nMaxSpeed={body}\nMaxHealth=50\n\
             [Dodge Profile]\nName=Dodge\n{dodge}\n[Map Data]\nreflex map version 8"
        );
        let found = Kovaaks.read(text.as_bytes(), "File", &find_nothing);
        let mut scenario = found.expect("the scenario is valid").0;
        scenario.bots.value.kinds[0]
            .profile
            .take()
            .expect("the bot is there")
    }

    /// Returns whether the movement profile of a bot has a reason.
    fn has(bot: &Sourced<Bot>, reason: &str) -> bool {
        let mut patterns = bot.value.patterns.iter();
        patterns.any(|pattern| pattern.caveats.contains(&reason))
    }

    /// A bot that follows the player only loses that if both can move.
    #[test]
    fn only_strafes_can_be_followed() {
        for follows in ["Mimic", "Oppose"] {
            let dodge = format!("TargetStrafeOverride={follows}\nJumpFrequency=1");
            for (speeds, is_lost) in [
                ([500.0, 500.0], true),
                ([0.0, 500.0], false),
                ([500.0, 0.0], false),
            ] {
                assert_eq!(has(&bot(speeds, &dodge), FOLLOWS), is_lost, "{speeds:?}");
            }
        }
        assert!(!has(
            &bot([500.0; 2], "TargetStrafeOverride=Ignore"),
            FOLLOWS
        ));
    }

    /// A hit turns a bot around whose only movement profile follows the player.
    #[test]
    fn hits_turn_followers_around() {
        let dodge = "TargetStrafeOverride=Mimic\nDamageReactionChangesDirection=true";
        let reaction = bot([500.0; 2], dodge).value.patterns[0].value.reaction;
        let change = reaction.map(|reaction| reaction.change);
        assert_eq!(change, Some(Change::Sideways));
    }

    /// A bot that dies at the sight of the player has that time to live.
    #[test]
    fn sight_ends_a_life() {
        let times = "LOSReactKillBotTimerMin=0.6\nLOSReactKillBotTimerMax=1";
        let dies = bot([0.0, 500.0], &format!("LOSReactKillBot=true\n{times}"));
        let life = dies.value.character.life().expect("it dies");
        assert!((life - 0.8).abs() < 1e-9, "{life}");
        assert_eq!(dies.value.character.health, 50.0);
        assert!(has(&dies, DIES));
        let lives = bot([0.0, 500.0], times);
        assert_eq!(lives.value.character.life(), None);
        assert!(!has(&lives, DIES));
    }

    /// A way back to the spawn point is only lost if it lasts long enough to show.
    #[test]
    fn short_ways_back_are_no_loss() {
        for (duration, is_lost) in [("0.00001", false), ("1", true)] {
            let dodge = format!(
                "LOSReactType=ReturnToSpawn\nLOSReactDurationMin={duration}\n\
                 LOSReactDurationMax={duration}"
            );
            let bot = bot([0.0, 500.0], &dodge);
            assert_eq!(has(&bot, RETURNS), is_lost, "{duration}");
        }
    }
}
