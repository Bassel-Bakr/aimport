//! Puts the bots of a scenario together (docs/kovaaks-sce-format.md, sections 3.4 and 4.2 to 4.6).

use crate::common::fuse::AT_ONCE;
use crate::crouch::read as crouching;
use crate::dash::{drifts, read as dashes, sprints};
use crate::file::kinds::{ABILITIES, BOT, DASH, DODGE, SPRINT};
use crate::file::names::{split_extension, split_names, weighted};
use crate::file::profiles::Profiles;
use crate::flight::boosts;
use crate::map::read::{has_enemies, is_mate};
use crate::movement::cooldowns;
use crate::reaction::read as reactions;
use crate::read::profiles::{
    HEALING, MIXED, ONE_ORDER, air_jump_caveat, character, free_radius, heals, jetpack_caveats,
    pattern, vertical_caveat,
};
use crate::read::{abilities, player, profiles};
use crate::spawn::groups;
use crate::weapon::{fuses, gunfire};
use contracts::model::profiles::{Bot, Change, Character, Pattern, Weapon};
use contracts::model::{BotKind, Bots, Order, Scenario, Sourced};
use support::settings::{MissingKey, Settings};

/// Reads a bot. Hits on one in the player's team do not count.
fn bot(profiles: &Profiles, name: &str, named_by: &[String], top: &Settings) -> Sourced<Bot> {
    let found = profiles.find(&BOT, name, named_by);
    let profile = &found.value;
    let body_name = profile.text("CharacterProfile");
    let body = profiles::body(profiles, body_name, &found.sources);
    let key = "InvincibleBots";
    let invincible = top.sourced(top.flag(key) || body.value.flag(key), &[key]);
    let mut character = character(body_name, &body.value, invincible.value);
    let sprints = abilities::of_kind(profiles, &found, &body.value, &SPRINT, "abilsprint");
    let sprints = sprints::apply(&sprints, profile, &mut character);
    let abilities = abilities::of_kind(profiles, &found, &body.value, &DASH, "abilmov");
    let needs_keys = dashes::needs_keys(&abilities, profile)
        || !character.movement.floats() && boosts::needs_keys(&abilities, profile);
    let patterns = patterns(profiles, &found, &body.value, &mut character, needs_keys);
    let run = top.number("Timelimit").unwrap_or_default();
    let side = profiles::only_side(profiles, &patterns, &found.sources, run);
    let is_mate = is_mate(top, profiles, name);
    let teams = ["PlayerTeam", "BotTeams"];
    let teams = top.sourced((), if is_mate { &teams } else { &[] });
    let scores = !is_mate && !profile.flag("DisableScoring");
    let mut bot = Bot {
        patterns,
        character,
        patterns_in_order: !profile.flag("RandomizeDodgeProfiles"),
        pattern_time: profile.range("DodgeProfileMinChangeTime", "DodgeProfileMaxChangeTime"),
        waits: profile.flag("StandStillUntilHurt"),
        keeps_view: profile.flag("NoAiming"),
        blocks: !body.value.flag("DisableCharacterCollision"),
        respawn_delay: body.value.range("MinRespawnDelay", "MaxRespawnDelay"),
        free_radius: free_radius(&body.value),
        free_box: None,
        is_helper: is_mate || (!scores && invincible.value),
        pushes: profiles::pushes(profiles, profile, &body.value),
        boost: None,
        dash: None,
        freeze: None,
        approach: None,
        gun: None,
        blast: 0.0,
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
    bot.dash = drift.or_else(|| dashes::read(abilities, profile, &bot));
    let heals = !invincible.value && heals(&body.value) && shoots(profiles, profile, &body.value);
    let caveats = jetpack_caveats(&bot, &body.value).chain(air_jump_caveat(&bot, &body.value));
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
    let caveats = caveats.chain(heals.then_some(HEALING));
    caveats.fold(bot, Sourced::caveat)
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

/// Reads what a bot shoots, and adds it to the bot.
fn arm(profiles: &Profiles, bot: &mut Sourced<Bot>, name: &str, top: &Settings, has_enemies: bool) {
    let settings = BOT.read(profiles.section(&BOT, name));
    let body = profiles.character(settings.text("CharacterProfile"));
    let gun = gunfire::read(profiles, &settings, &body);
    let foes = gunfire::Foes {
        player: !is_mate(top, profiles, name),
        bots: has_enemies,
    };
    let costs_points = top.signed("ScoreLossPerDamageTaken") != 0.0;
    gunfire::arm(
        bot,
        gun,
        &player::read(profiles, top).value,
        costs_points,
        foes,
    );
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
        let pattern = pattern(name, weight, &found.value, &character.movement);
        (found, pattern)
    });
    let patterns: Vec<_> = patterns.collect();
    let is_constant = |(found, pattern): &(Sourced<Settings>, Pattern)| {
        crouching::is_constant(&found.value, body, pattern.jumps.is_some())
    };
    if !patterns.is_empty() && patterns.iter().all(is_constant) {
        crouching::slow_down(&mut character.movement, body);
    }
    let patterns = patterns.into_iter().map(|(found, pattern)| {
        let jumps = pattern.jumps.is_some();
        let (crouching, losses) = crouching::read(&found.value, body, character, jumps);
        let pattern = Pattern {
            crouching,
            time: pattern.time.filter(|_| changes),
            reaction: pattern
                .reaction
                .filter(|it| changes || it.change != Change::Pattern),
            ..pattern
        };
        let caveats = vertical_caveat(&found.value, body)
            .into_iter()
            .chain(losses);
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

/// Reads the bot in each slot. The weight of a bot is its number of slots,
/// and the bots of a rotation share theirs.
pub(crate) fn read(profiles: &Profiles, top: &Settings) -> Result<Sourced<Bots>, MissingKey> {
    let key = "AddedBots";
    let slots = split_names(top.text(key));
    let mut bots = top.sourced(Bots::default(), &[key]);
    let named_by = bots.sources.clone();
    let mut groups = Vec::new();
    let are_ordered = profiles::one_order(profiles, &slots).is_some();
    for slot in &slots {
        let (name, extension) = split_extension(slot, &["bot", "rot"]);
        let rotation = extension.eq_ignore_ascii_case("rot");
        let rotation = rotation
            .then(|| profiles::rotation(profiles, name))
            .flatten();
        groups.push(profiles::spawn_groups(profiles, name, rotation.as_ref()));
        match rotation {
            Some(rotation) if rotation.value.order == Order::InTurn && slots.len() == 1 => {
                bots.value = rotation.value.clone();
                bots = bots.with(&rotation);
            }
            Some(rotation) => {
                for kind in &rotation.value.kinds {
                    bots.value.add(&kind.name, kind.weight);
                }
                bots = bots.with(&rotation);
                bots.value.order = Order::Random;
                if rotation.value.order == Order::InTurn && !are_ordered {
                    bots = bots.caveat("bots of a rotation appear at random, not in turn");
                }
            }
            None => bots.value.add(name, 1.0),
        }
        bots.value.count += 1;
    }
    if bots.value.kinds.is_empty() {
        return Err(MissingKey(key));
    }
    let is_mixed = slots
        .iter()
        .any(|slot| !slot.eq_ignore_ascii_case(slots[0]));
    if is_mixed && !are_ordered && bots.value.order == Order::Random {
        bots = bots.caveat(MIXED);
    }
    if let Some(kinds) = profiles::one_order(profiles, &slots) {
        bots.value.kinds = kinds;
        bots.value.order = Order::InTurn;
        bots = bots.caveat(ONE_ORDER);
    }
    let names: Vec<_> = bots
        .value
        .kinds
        .iter()
        .map(|kind| kind.name.clone())
        .collect();
    for kind in &mut bots.value.kinds {
        let mut bot = bot(profiles, &kind.name, &named_by, top);
        let others = names.iter().filter(|name| **name != kind.name);
        let has_enemies = has_enemies(top, profiles, &kind.name, others.map(String::as_str));
        if !has_enemies {
            bot.value.pushes.clear();
        }
        arm(profiles, &mut bot, &kind.name, top, has_enemies);
        kind.profile = Some(bot);
    }
    groups::apply(&mut bots.value, &groups);
    keep_targets(&mut bots.value.kinds);
    Ok(bots)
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
