//! Puts the player of a scenario together (docs/kovaaks-sce-format.md, sections 4.2 to 4.6).

use crate::body::read::{HEALING, heals};
use crate::common::slots;
use crate::file::kinds::{BOT, WEAPON};
use crate::file::names::{split_extension, split_names};
use crate::file::profiles::Profiles;
use crate::reaction::pushes;
use crate::read::{bots, characters};
use crate::session::read as sessions;
use crate::spawn::room::clear_view;
use crate::weapon::backfire::{Shooter, explosion_losses, rocket};
use crate::weapon::read as weapons;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Player, Weapon};
use support::settings::Settings;

/// Tells whether the number of hits or misses changes the score.
fn scores_hits(top: &Settings) -> bool {
    let changes = |key| top.number(key).unwrap_or_default() != 0.0;
    top.flag("ScoreMultAccuracy") || ["ScorePerHit", "ScoreLossPerMiss"].into_iter().any(changes)
}

/// Reads the player.
pub(crate) fn read(profiles: &Profiles, top: &Settings) -> Sourced<Player> {
    let named_by = top.describe(&["PlayerProfile"]);
    let found = characters::find(profiles, top.text("PlayerProfile"), &named_by);
    let profile = &found.value;
    let invincible = sessions::invincible(top, profile, "InvinciblePlayer");
    let character = characters::read(top.text("PlayerProfile"), profile, invincible.value);
    let shooter = Shooter {
        is_invincible: invincible.value,
        knockback: character.knockback,
        scores_hits: scores_hits(top),
    };
    let mut weapons: Vec<Sourced<Weapon>> = Vec::new();
    for name in split_names(profile.text("WeaponProfileNames")) {
        let weapon = weapons::read(profiles, name, &found.sources, profile);
        let losses = explosion_losses(profiles.section(&WEAPON, name), shooter);
        let weapon = losses.fold(weapon, Sourced::caveat);
        if !weapons.contains(&weapon) {
            weapons.push(weapon);
        }
    }
    let first = split_names(profile.text("WeaponProfileNames"));
    let first = first
        .first()
        .and_then(|name| profiles.section(&WEAPON, name));
    let player = Player {
        character,
        weapons,
        clear_view: clear_view(profile),
        possession: None,
        above: None,
        rocket: rocket(first, shooter),
        course: Vec::new(),
        mirrors: Vec::new(),
        touches: false,
        bite: pushes::jaws(profiles, profile)[0],
    };
    let keeps_away = profile.signed("BlockedSpawnRadius") > 0.0;
    let caveat = "nothing keeps other characters away from where the player appears";
    let caveat = keeps_away.then_some(caveat);
    let caveats = caveat.into_iter();
    let heals = !invincible.value && heals(profile) && is_hurt(profiles, top, profile);
    let caveats = caveats.chain(heals.then_some(HEALING));
    let player = found.map(|_| player).with(&invincible);
    caveats.fold(player, Sourced::caveat)
}

/// Tells whether a player with these settings loses health by itself, or because a bot has a weapon
/// or an ability that hurts.
fn is_hurt(profiles: &Profiles, top: &Settings, player: &Settings) -> bool {
    let slots = split_names(top.text("AddedBots"));
    let mut names = slots
        .into_iter()
        .flat_map(|slot| slots::slot_bots(profiles, slot));
    let hurts = |name: String| {
        let bot = BOT.read(profiles.section(&BOT, &name));
        let body = profiles.character(bot.text("CharacterProfile"));
        let abilities = split_names(body.text("AbilityProfileNames")).into_iter();
        let mut abilities =
            abilities.map(|name| split_extension(name, &["abilmelee", "abilwep"]).1);
        bots::shoots(profiles, &bot, &body) || abilities.any(|extension| !extension.is_empty())
    };
    player.signed("HealthRegenPerSec") < 0.0 || names.any(hurts)
}
