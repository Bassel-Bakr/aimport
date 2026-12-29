//! Reads how bots react to hits, and to the strafes and the sight of the player.
//!
//! No other setting of the neutral scenario stands for the reactions to the player. A bot that follows the strafes of
//! the player has its own ones whenever the player has none, so nothing is lost with a player who
//! cannot move. A bot that dies at the sight of the player gets a life time, and one that goes back to
//! its spawn point for less than a frame shows nothing of it (docs/porting-followup.md, C-054).

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::common::fuse::Fuse;
use crate::common::times::times;
use contracts::scenario::profiles::{Change, Character, Pattern, Reaction};
use contracts::scenario::{Scenario, Sourced};
use support::settings::Settings;

/// Reason for a reaction whose cooldown never ends.
const ONCE: &str = "it reacts to a hit only once in a whole run, which is left out";

/// Reason for a bot that follows the strafes of the player.
const FOLLOWS: &str = "it goes on with its own strafes while the player strafes, instead of following \
                       the player or moving against that";

/// Reason for a bot that goes back when it sees the player.
const RETURNS: &str = "it does not go back to its spawn point when it sees the player";

/// Reads after which time a bot kills itself because it sees the player, if it does that with one of its
/// movement profiles. It counts as seen at once.
pub(crate) fn fuse(profiles: &[Settings], character: &Character) -> Option<Sourced<Fuse>> {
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
pub(crate) fn forget_short_ways(profile: &mut Sourced<Settings>) {
    if profile.value.signed("LOSReactDurationMax") < KOVAAKS.reaction_read.frame {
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
pub(crate) fn settle_followers(scenario: &mut Scenario) {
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

/// Reads how a bot reacts to hits, if it does that more than once and it can show
/// (docs/porting-followup.md, C-014).
pub(crate) fn to_hits(profile: &Settings) -> Option<Reaction> {
    any_to_hits(profile).filter(|reaction| reaction.cooldown > 0.0)
}

/// Returns the reason for a bot that only reacts to hits once, because its cooldown never ends. A bot may
/// have other movement profiles to change to.
pub(crate) fn only_once(profile: &Settings, changes: bool) -> Option<&'static str> {
    let reaction = any_to_hits(profile)?;
    let shows = changes || reaction.change != Change::Pattern;
    (shows && reaction.cooldown <= 0.0).then_some(ONCE)
}

/// Reads how a bot reacts to hits, even if it does that only once.
fn any_to_hits(profile: &Settings) -> Option<Reaction> {
    let number = |key| profile.number(key).unwrap_or_default();
    let reaction = Reaction {
        change: change_by_hits(profile)?,
        chance: (1.0 - number("DamageReactionChanceToIgnore")).clamp(0.0, 1.0),
        delay: times(
            profile,
            "DamageReactionMinimumDelay",
            "DamageReactionMaximumDelay",
        ),
        cooldown: number("DamageReactionCooldown"),
        damage: number("DamageReactionThreshold"),
        memory: number("DamageReactionResetTimer").max(0.0),
    };
    (reaction.chance > 0.0).then_some(reaction)
}

/// Reads what hits make a bot do. Only the first of several switches counts, and a change of the
/// profile needs the one for the direction too.
fn change_by_hits(profile: &Settings) -> Option<Change> {
    let switch = |end| profile.flag(&format!("DamageReaction{end}"));
    let strafes = profile.text("TargetStrafeOverride");
    let follows = ["Mimic", "Oppose"]
        .into_iter()
        .any(|name| strafes.eq_ignore_ascii_case(name));
    match (switch("ChangesDirection"), switch("ChangesFB")) {
        (true, _) if follows => Some(Change::Unfollow),
        (true, _) if switch("TriggersProfileChange") => Some(Change::Pattern),
        (true, _) => profile.flag("ToggleLeftRight").then_some(Change::Sideways),
        (false, true) => profile.flag("ToggleForwardBack").then_some(Change::Forward),
        (false, false) => None,
    }
}
