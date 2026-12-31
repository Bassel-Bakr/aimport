//! Puts the bots of a scenario together (docs/kovaaks-sce-format.md, sections 3.4 and 4.2 to 4.6).

#[cfg(test)]
mod tests;

use crate::body::read::{HEALING, heals};
use crate::common::fuse::AT_ONCE;
use crate::common::teams::Roster;
use crate::common::times::{STOPS, hidden, times};
use crate::crouch::read as crouching;
use crate::dash::{drifts, read as dashes, sprints};
use crate::file::header::limit;
use crate::file::kinds::{ABILITIES, BOT, DASH, DODGE, SPRINT};
use crate::file::names::weighted;
use crate::file::profiles::Profiles;
use crate::flight::boosts;
use crate::movement::patterns::{pattern, stops, vertical_caveat};
use crate::movement::{cooldowns, patterns};
use crate::reaction::{pushes, read as reactions};
use crate::read::{abilities, characters, player};
use crate::session::read as sessions;
use crate::session::teams::{has_enemies, is_mate};
use crate::spawn::room::{free_radius, player_radius};
use crate::spawn::{groups, read as slots, respawns};
use crate::weapon::{fuses, gunfire, hits};
use contracts::scenario::profiles::{Bot, Change, Character, Pattern, Renewal, Weapon};
use contracts::scenario::{BotKind, Bots, Scenario, Sourced};
use support::settings::{MissingKey, Settings};

/// Reads the bot in each slot.
pub(crate) fn read(profiles: &Profiles, top: &Settings) -> Result<Sourced<Bots>, MissingKey> {
    let named_by = top.describe(&["AddedBots"]);
    let roster = Roster::read(top, profiles);
    let mut bots = slots::read(profiles, top, |name| {
        is_mate(top, &roster, name) || gives_nothing(profiles, top, name)
    })?;
    let names: Vec<_> = bots
        .value
        .kinds
        .iter()
        .map(|kind| kind.name.clone())
        .collect();
    let player = profiles.character(top.text("PlayerProfile"));
    let width = player.number("MainBBRadius").unwrap_or_default();
    for kind in &mut bots.value.kinds {
        let is_mate = is_mate(top, &roster, &kind.name);
        let team = roster.shared(&kind.name);
        let mut bot = bot(profiles, &kind.name, &named_by, top, is_mate, team);
        let body = profiles.character(&bot.value.character.name);
        bot.value.player_radius = player_radius(&body, width);
        let others = names.iter().filter(|name| **name != kind.name);
        let foes = gunfire::Foes {
            player: !is_mate,
            bots: has_enemies(&roster, &kind.name, others.map(String::as_str)),
        };
        if foes.player {
            let profile = profiles.section(&BOT, &kind.name);
            let profile = BOT.read(profile);
            bot.value.shove = pushes::shove(profiles, &profile, &body);
            [bot.value.bite, bot.value.jaw] = pushes::bite(profiles, &profile, &body);
            bot.value.is_helper &= !bites_to_death(profiles, top, &kind.name);
        }
        if !foes.bots {
            bot.value.pushes.clear();
        }
        arm(profiles, &mut bot, &kind.name, top, foes);
        kind.profile = Some(bot);
    }
    groups::apply(&mut bots.value, &groups::read(profiles, top));
    keep_targets(&mut bots.value.kinds);
    Ok(bots)
}

/// Tells whether nobody can hurt a bot, its hits give no points, and it does not end the run with a bite.
fn gives_nothing(profiles: &Profiles, top: &Settings, name: &str) -> bool {
    let profile = BOT.read(profiles.section(&BOT, name));
    let body = profiles.character(profile.text("CharacterProfile"));
    profile.flag("DisableScoring")
        && sessions::invincible(top, &body, "InvincibleBots").value
        && !bites_to_death(profiles, top, name)
}

/// Tells whether the bite of a bot takes the only life of the player (docs/porting-followup.md, C-020).
fn bites_to_death(profiles: &Profiles, top: &Settings, name: &str) -> bool {
    let profile = BOT.read(profiles.section(&BOT, name));
    let body = profiles.character(profile.text("CharacterProfile"));
    let player = profiles.character(top.text("PlayerProfile"));
    let [bite, _] = pushes::bite(profiles, &profile, &body);
    let health = player.number("MaxHealth").unwrap_or_default();
    limit(top, "PlayerMaxLives")
        .value
        .is_some_and(|lives| lives <= 1.0)
        && !sessions::invincible(top, &player, "InvinciblePlayer").value
        && bite >= health.max(f64::MIN_POSITIVE)
}

/// Reads a bot, which may be in the player's team. Hits on one that is do not count. It may also have the same team as others.
fn bot(
    profiles: &Profiles,
    name: &str,
    named_by: &[String],
    top: &Settings,
    is_mate: bool,
    team: Option<i32>,
) -> Sourced<Bot> {
    let found = profiles.find(&BOT, name, named_by);
    let profile = &found.value;
    let body_name = profile.text("CharacterProfile");
    let body = characters::find(profiles, body_name, &found.sources);
    let invincible = sessions::invincible(top, &body.value, "InvincibleBots");
    let mut character = characters::read(body_name, &body.value, invincible.value);
    let sprints = abilities::of_kind(profiles, &found, &body.value, &SPRINT, "abilsprint");
    let stream = hits::stream(profiles, top);
    let sprints = sprints::apply(&sprints, profile, &mut character, stream);
    let abilities = abilities::of_kind(profiles, &found, &body.value, &DASH, "abilmov");
    let needs_keys = dashes::needs_keys(&abilities, profile)
        || !character.movement.floats() && boosts::needs_keys(&abilities, profile);
    let mut patterns = patterns(profiles, &found, &body.value, &mut character, needs_keys);
    let finds_late = profile.flag("NoAiming");
    if finds_late && team.is_some() {
        keep_to_mates(&mut patterns);
    }
    if finds_late && !invincible.value && hits::kills_at_once(profiles, top, character.health) {
        forget_distances(&mut patterns);
    }
    let run = top.number("Timelimit").unwrap_or_default();
    let side = patterns::only_side(profiles, &patterns, &found.sources, run);
    let teams = ["PlayerTeam", "BotTeams"];
    let teams = top.sourced((), if is_mate { &teams } else { &[] });
    let scores = !is_mate && !profile.flag("DisableScoring");
    let mut bot = Bot {
        patterns,
        character,
        patterns_in_order: !profile.flag("RandomizeDodgeProfiles"),
        patterns_once: Vec::new(),
        pattern_time: times(
            profile,
            "DodgeProfileMinChangeTime",
            "DodgeProfileMaxChangeTime",
        ),
        waits: profile.flag("StandStillUntilHurt"),
        keeps_view: profile.flag("NoAiming"),
        finds_late,
        team,
        blocks: !body.value.flag("DisableCharacterCollision"),
        respawn_delay: respawns::read(profile, &body.value),
        hidden: hidden(&body.value),
        group: Some(profile.signed("SpawnGroup") as i32).filter(|group| *group != 0),
        free_radius: free_radius(&body.value),
        free_box: None,
        player_radius: 0.0,
        is_helper: is_mate || (!scores && invincible.value),
        pushes: pushes::pushes(profiles, profile, &body.value),
        shove: None,
        boost: None,
        dash: None,
        freeze: None,
        approach: None,
        gun: None,
        blast: 0.0,
        bite: 0.0,
        jaw: 0.0,
        scores,
    };
    let dodges = dodges(profiles, profile);
    cooldowns::apply(&mut bot, profile, &dodges);
    let guns = abilities::guns(profiles, &found, &body.value);
    let fuse = fuses::read(guns, profile, &bot.character)
        .or_else(|| fuses::drain(&abilities, profile, &bot.character))
        .or_else(|| reactions::fuse(&dodges, &bot.character));
    if let Some(fuse) = &fuse {
        let fuse = &fuse.value;
        bot.character.health = fuse.health;
        bot.character.regeneration = -fuse.health / fuse.life;
        bot.blast = fuse.blast;
    }
    bot.boost = boosts::read(&abilities, profile, &bot, side);
    let drift = drifts::read(&abilities, profile, &mut bot);
    bot.dash = drift.or_else(|| dashes::read(abilities, profile, &bot, stream));
    let heals = !invincible.value && heals(&body.value) && shoots(profiles, profile, &body.value);
    let boost = bot.boost.as_ref().map(|it| &it.sources);
    let dash = bot.dash.as_ref().map(|it| &it.sources);
    let fuse_sources = fuse.as_ref().map(|it| &it.sources);
    let converted = [boost, dash, fuse_sources].into_iter().flatten().flatten();
    let converted: Vec<_> = converted.cloned().collect();
    let lost = abilities::lost(profiles, &bot, [profile, &body.value], &converted);
    let mut bot = found.map(|_| bot).with(&body).with(&invincible);
    if let Some(fuse) = &fuse {
        bot = bot.with(fuse);
    }
    if let Some(sprints) = &sprints {
        bot = bot.with(sprints);
    }
    bot.caveats.retain(|caveat| *caveat != ABILITIES);
    for (ability, reason) in lost {
        bot = bot.with(&ability);
        if let Some(reason) = reason.filter(|it| !bot.caveats.contains(it)) {
            bot = bot.caveat(reason);
        }
    }
    let bot = bot.with(&teams);
    if heals { bot.caveat(HEALING) } else { bot }
}

/// Reads the settings of the movement profiles of a bot.
fn dodges<'a>(profiles: &Profiles<'a>, bot: &Settings) -> Vec<Settings<'a>> {
    if bot.flag("NoDodging") {
        return Vec::new();
    }
    let entries = weighted(bot, "DodgeProfileNames", "DodgeProfileWeights").into_iter();
    let profiles = entries.map(|(name, _)| profiles.find(&DODGE, name, &[]).value);
    profiles.collect()
}

/// Tells whether a bot with this character ever shoots one of its weapons.
pub(crate) fn shoots(profiles: &Profiles, bot: &Settings, body: &Settings) -> bool {
    gunfire::read(profiles, bot, body).is_some()
}

/// Reads what a bot shoots at others, and adds it to the bot.
fn arm(
    profiles: &Profiles,
    bot: &mut Sourced<Bot>,
    name: &str,
    top: &Settings,
    foes: gunfire::Foes,
) {
    let settings = BOT.read(profiles.section(&BOT, name));
    let body = profiles.character(settings.text("CharacterProfile"));
    let gun = gunfire::read(profiles, &settings, &body);
    let costs_points = top.signed("ScoreLossPerDamageTaken") != 0.0;
    gunfire::arm(
        bot,
        gun,
        &player::read(profiles, top).value,
        costs_points,
        foes,
    );
}

/// Lets a bot that has not found the player keep its distances to another one of its team (docs/porting-followup.md, C-071).
fn keep_to_mates(patterns: &mut [Sourced<Pattern>]) {
    for pattern in patterns {
        pattern.value.mate_distance = pattern.value.distance;
    }
}

/// Takes the distances away from a bot that only finds the player once a hit hurts it, and dies by that hit
/// (docs/porting-followup.md, C-071). Those to others of its team stay.
fn forget_distances(patterns: &mut [Sourced<Pattern>]) {
    for pattern in patterns {
        pattern.value.distance = None;
    }
}

/// Reads the movement patterns of a bot, or none if it neither moves nor crouches, unless
/// something else needs their directions. One that crouches with all of them always has the speed
/// for that.
fn patterns(
    profiles: &Profiles,
    bot: &Sourced<Settings>,
    body: &Settings,
    character: &mut Character,
    needs_keys: bool,
) -> Vec<Sourced<Pattern>> {
    if bot.value.flag("NoDodging") {
        return Vec::new();
    }
    let entries = weighted(&bot.value, "DodgeProfileNames", "DodgeProfileWeights");
    let changes = entries.len() > 1;
    let patterns = entries.into_iter().map(|(name, weight)| {
        let mut found = profiles.find(&DODGE, name, &bot.sources);
        reactions::forget_short_ways(&mut found);
        let reaction = reactions::to_hits(&found.value);
        let pattern = pattern(name, weight, &found.value, &character.movement, reaction);
        (found, pattern)
    });
    let patterns: Vec<_> = patterns.collect();
    let patterns = patterns.into_iter().map(|(found, pattern)| {
        let jumps = pattern.jumps.is_some();
        let crouching = crouching::read(&found.value, character, jumps);
        let pattern = Pattern {
            crouching,
            renewal: pattern.renewal.map(|renewal| Renewal {
                at_spawn: bot.value.flag("RestartDodgeProfileTimerOnRespawn"),
                ..renewal
            }),
            reaction: pattern
                .reaction
                .filter(|it| changes || it.change != Change::Pattern),
            ..pattern
        };
        let caveats = vertical_caveat(&found.value, body)
            .into_iter()
            .chain(stops(&found.value).then_some(STOPS))
            .chain(reactions::only_once(&found.value, changes));
        let found = found.map(|_| pattern);
        caveats.fold(found, Sourced::caveat)
    });
    let mut patterns: Vec<_> = patterns.collect();
    let mut others = patterns.iter().map(|pattern| &pattern.value);
    let is_still = |it: &Pattern| {
        let has_keys = needs_keys && it.has_direction();
        !has_keys && it.jumps.is_none() && it.upward.is_none() && it.crouching.is_none()
    };
    if character.movement.speed == 0.0 && others.all(is_still) {
        patterns.clear();
    }
    patterns
}

/// Makes all bots targets if every one is a helper, because then they help nobody.
fn keep_targets(kinds: &mut [BotKind]) {
    let bots = kinds.iter_mut().filter_map(|kind| kind.profile.as_mut());
    let mut bots: Vec<_> = bots.map(|bot| &mut bot.value).collect();
    if bots.iter().all(|bot| bot.is_helper) {
        bots.iter_mut().for_each(|bot| bot.is_helper = false);
    }
}

/// Forgets for each bot that it hurts itself before it dies, if the player kills it with any hit anyway
/// and the points for its damage, if there are any, do not depend on the health that is left.
pub(crate) fn forget_steps(scenario: &mut Scenario) {
    let player = scenario.player.iter();
    let weapons = player.flat_map(|player| &player.value.weapons);
    let damages = weapons.map(|weapon| match &weapon.value {
        Weapon {
            damage,
            falloff: None,
            ..
        } => damage.body.min(damage.head),
        _ => 0.0,
    });
    let damage = damages.reduce(f64::min).unwrap_or_default();
    let points = &scenario.points;
    if points.per_damage.value != 0.0 && points.capped_damage.value {
        return;
    }
    let bots = &mut scenario.bots.value.kinds;
    for bot in bots.iter_mut().filter_map(|kind| kind.profile.as_mut()) {
        if bot.value.character.health <= damage {
            bot.caveats.retain(|caveat| *caveat != AT_ONCE);
        }
    }
}
