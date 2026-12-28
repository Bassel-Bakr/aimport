//! Writes the bots as `.bot` files, with a `.lmp` file for each movement profile
//! (docs/aimbeast-sgo-format.md, section 6).
//!
//! Distances and speeds are the same numbers in every Unreal Engine game. Sizes
//! are factors of shapes whose real size comes from the game's own bot and its
//! meshes.

use crate::AIMBEAST;
use std::error::Error;

use crate::body::growth;
use crate::body::growth::IN_PLACE;
use crate::body::write::{body_records, gain_loss, health_records, physics_records};

use crate::common::kinds::shared;
use crate::common::steering as drag;
use crate::common::steering::Steering;
use crate::common::weapons::first_weapon;
use crate::dash;
use crate::distance::write::NewDistance;
use crate::file::format::Value;
use crate::file::parts::{Parts, number};
use crate::file::presets::BOT_RECORDS;
use crate::file::schema::BOT;
use crate::jump::air::time_in_air;
use crate::jump::{boosts, leaps};
use crate::movement::freezes;
use crate::movement::limits;
use crate::movement::write::Life;
use crate::reaction::hits::Hits;
use crate::reaction::knockback::bot_records;
use crate::reaction::pushes::Pushes;
use crate::reaction::replacement::Effect;
use crate::reaction::slowing;
use crate::reaction::slowing::is_used;
use crate::score::penalties::penalty;
use crate::score::write::SCORE_MULTIPLIERS;
use crate::session::write::ends_by_kills;
use crate::spawn::waves::TARGET;
use crate::spawn::{lives, waves};
use crate::wall::slopes;
use crate::wall::turns::NewTurns;
use crate::weapon::guns;
use crate::write::movement;
use crate::write::movement::Influences;
use contracts::Effort;
use contracts::report::Report;
use contracts::scenario::profiles::{Bot, Range};
use contracts::scenario::{BotKind, Order, Scenario, Sourced};
use contracts::trainer::Search;
use simulation::zones::Fate;

/// Reason for bots that only help others.
const HELPER: &str =
    "it is no target but would take the place of one in Aimbeast, so this helper is left out";

/// Reason for a helper whose pushes to the side a look for walls replaces (docs/porting-followup.md, C-099).
const LOOKS: &str = "instead of its pushes to the side, the bots that it pushed look for walls and turn away from them";

/// Reason for a helper whose pushes to the side are better replaced by nothing.
const NO_LOOKS: &str = "the bots that it pushed to the side do not look for walls instead, because they move about more like before without that";

/// Reason for places that each go through all bots by themselves.
const ONE_ROUND: &str = "Aimbeast goes through all bots once before one comes back for all places together, not \
                         for each place by itself";

/// Reason for rounds in which some bots tend to come earlier.
const EVEN_ROUND: &str = "each bot appears once in a round, but Aimbeast ignores the weights that make some of \
                          them tend to come earlier in it";

/// The bots of a new scenario.
pub(crate) struct NewBots<'a> {
    /// The kinds that are kept. The lists below are in the same order.
    pub kinds: Vec<&'a BotKind>,
    /// Name of each kind.
    pub names: Vec<String>,
    /// How often each kind appears compared to the others.
    pub weights: Vec<f32>,
    /// How many bots there are at the same time.
    pub count: i32,
    /// What decides which kind appears next.
    pub order: Order,
    /// Whether all bots appear at once, as soon as all of them are dead.
    pub together: bool,
    /// Whether hits on the body of any bot do nothing.
    pub only_headshots: bool,
    /// Time before a bot appears, if there is any.
    pub delay: Option<Range>,
    /// Radius around each bot in which no other one appears.
    pub free_radius: f64,
    /// Whether there are several bots that all pass through each other.
    pub meet: bool,
    /// What the zones of the map do to each kind.
    pub fates: Vec<Option<Fate>>,
}

/// Returns the searches that the bots need that are no helpers.
pub(crate) fn searches(scenario: &Scenario, effort: Effort) -> Vec<Search> {
    let limited = limits::settle(scenario);
    let scenario = limited.as_ref().unwrap_or(scenario);
    let pushes = Pushes::new(scenario, effort, time_in_air);
    let [_, kinds] = without_helpers(&scenario.bots.value.kinds);
    let searches = kinds.iter().flat_map(|kind| {
        let bot = kind.profile.as_ref();
        let kept = bot.and_then(|bot| distance(scenario, &pushes, &kind.name, &bot.value, effort));
        let turns = bot.map(|bot| turns(scenario, &pushes, &kind.name, &bot.value, effort));
        [
            pushes.search(kind),
            kept.and_then(NewDistance::search),
            turns.and_then(NewTurns::search),
        ]
    });
    searches.flatten().collect()
}

/// Writes every bot that is no helper, and returns what the scenario must say
/// about them.
pub(crate) fn write<'a>(
    scenario: &'a Scenario,
    effort: Effort,
    parts: &mut Parts,
    report: &mut Report,
) -> Result<NewBots<'a>, Box<dyn Error>> {
    let bots = &scenario.bots.value;
    let pushes = Pushes::new(scenario, effort, time_in_air);
    let [helpers, kinds] = without_helpers(&bots.kinds);
    for helper in helpers {
        let looking = looking(scenario, &pushes, helper, &kinds, effort);
        let losses = pushes.losses(helper, &kinds);
        report_helper(helper, looking.as_deref(), losses, report);
    }
    let mut profiles = kinds.iter().filter_map(|kind| kind.profile.as_ref());
    let is_known = profiles.clone().next().is_some();
    let only_headshots = is_known && profiles.all(|bot| bot.value.character.hitbox.only_headshots);
    let mut names: Vec<String> = Vec::new();
    let hits = first_weapon(scenario).map(|weapon| Hits::new(weapon, scenario));
    let is_slowed = is_used(scenario);
    let fates: Vec<_> = kinds.iter().map(|kind| pushes.fate(kind)).collect();
    let meet = bots.count > 1 && kinds.iter().any(|kind| moves(kind));
    for (kind, fate) in kinds.iter().zip(&fates) {
        names.push(match &kind.profile {
            Some(bot) => {
                let life = life(scenario, &bot.value);
                let influences = Influences {
                    turns: turns(scenario, &pushes, &kind.name, &bot.value, effort).settle(),
                    distance: distance(scenario, &pushes, &kind.name, &bot.value, effort),
                    shots: hits.as_ref().and_then(|hits| hits.shots(&bot.value)),
                    can_hurt: hits
                        .as_ref()
                        .is_none_or(|hits| hits.is_survivor(&bot.value)),
                    is_slowed,
                    life: Life {
                        can_end: life.can_end
                            || fate.as_ref().is_some_and(|fate| fate.life().is_some()),
                        ..life
                    },
                    penalty: penalty(scenario, ends_by_kills(scenario), &bot.value),
                    height: pushes.free_height(kind),
                };
                let mut effect = pushes.effect(kind, &kinds);
                if let Some(fate) = fate {
                    lives::add(fate, &mut effect.records, &mut effect.reasons);
                }
                let blocks = meet && bot.value.blocks;
                let blocks = ("EnableBotCollisions?", Value::Bool(blocks));
                effect.records.push(blocks);
                let map = scenario.geometry.as_ref().map(|map| &map.value);
                let ends = slopes::records(map, &kind.name, &bot.value);
                effect.records.extend(ends);
                let lifted = bot_records(&bot.value, scenario, time_in_air, &mut effect.reasons);
                effect.records.extend(lifted);
                effect.reasons.extend(slowing::loss(&bot.value, scenario));
                write_bot(
                    &kind.name,
                    bot,
                    only_headshots,
                    influences,
                    effect,
                    parts,
                    report,
                )?
            }
            None => kind.name.clone(),
        });
    }
    let share = total_weight(&kinds) / total_weight(&bots.kinds.iter().collect::<Vec<_>>());
    let count = (f64::from(bots.count) * share).round().max(1.0) as i32;
    let mut reasons = Vec::new();
    if !is_known {
        reasons.push("bots are not converted yet, so Aimbeast needs ones with these names");
    } else if bots.order == Order::Rounds {
        reasons.extend(rounds_loss(&kinds, count));
    } else if kinds.len() > 1 && count > 1 && (bots.order != Order::Random || differ(&kinds)) {
        reasons.push("Aimbeast chooses a bot for every spawn, so the number of each bot varies");
    }
    let delay = if bots.together {
        reasons.extend(waves::loss(&kinds));
        None
    } else {
        spawn_delay(&kinds, count, &mut reasons)
    };
    let (free_radius, differs) = shared(&kinds, |bot| bot.free_radius).unwrap_or_default();
    if differs {
        reasons.push("all Aimbeast bots share one blocked area, so the most common one is used");
    }
    let mut target = format!("BotNumber = {count}, Bots = {}", names.join(", "));
    if let Some(delay) = delay {
        target.push_str(&format!(", CustomSpawnDelay = {}", delay.min));
    }
    if bots.together {
        target.push_str(TARGET);
    }
    report.add_value(&scenario.bots, Some(target), &reasons);
    Ok(NewBots {
        names,
        weights: kinds.iter().map(|kind| kind.weight as f32).collect(),
        count,
        order: bots.order,
        together: bots.together,
        only_headshots,
        delay,
        free_radius,
        meet: count > 1 && !kinds.iter().any(|kind| blocks(kind)),
        fates,
        kinds,
    })
}

/// Tells whether a bot blocks others, or may do so because it is not known.
fn blocks(kind: &BotKind) -> bool {
    kind.profile.as_ref().is_none_or(|bot| bot.value.blocks)
}

/// Tells whether a kind of bots moves to a side, ahead or back.
fn moves(kind: &BotKind) -> bool {
    let bot = kind.profile.as_ref();
    bot.is_some_and(|bot| bot.value.moves_level())
}

/// Tells whether some places have other bots than the rest, or have them more often.
fn differ(kinds: &[&BotKind]) -> bool {
    let places = kinds.iter().map(|kind| kind.places.len()).max();
    let weights = |place| kinds.iter().map(move |kind| kind.weight_at(place));
    let mut used =
        (0..places.unwrap_or_default()).filter(|place| weights(*place).any(|it| it > 0.0));
    let first = used.next();
    first.is_some_and(|first| used.any(|place| !weights(place).eq(weights(first))))
}

/// Says how the rounds of Aimbeast differ from those of these bots. It has one for all places, and draws each
/// bot in it alike.
fn rounds_loss(kinds: &[&BotKind], count: i32) -> Vec<&'static str> {
    let has_own = count > 1 && kinds.iter().any(|kind| !kind.places.is_empty());
    let is_even = kinds
        .windows(2)
        .all(|both| both[0].weight == both[1].weight);
    let mut reasons = Vec::new();
    reasons.extend(has_own.then_some(ONE_ROUND));
    reasons.extend((!is_even).then_some(EVEN_ROUND));
    reasons
}

/// Adds up how often some bots appear.
fn total_weight(kinds: &[&BotKind]) -> f64 {
    kinds.iter().map(|kind| kind.weight).sum()
}

/// Returns the helpers that are left out, and the bots that are kept. If there are only helpers, all of them
/// are kept.
fn without_helpers(kinds: &[BotKind]) -> [Vec<&BotKind>; 2] {
    let is_helper = |kind: &&BotKind| {
        let bot = kind.profile.as_ref();
        bot.is_some_and(|bot| bot.value.is_helper)
    };
    let (helpers, others): (Vec<_>, Vec<_>) = kinds.iter().partition(is_helper);
    if others.is_empty() {
        [others, helpers]
    } else {
        [helpers, others]
    }
}

/// Returns the names of the bots that look for walls instead of the pushes to the side that a helper gives
/// them. There is nothing if it gives none, or if these are only lost.
fn looking<'a>(
    scenario: &Scenario,
    pushes: &Pushes,
    helper: &BotKind,
    kept: &[&'a BotKind],
    effort: Effort,
) -> Option<Vec<&'a str>> {
    let pushed = pushes.pushed_aside(helper, kept);
    let looks = |kind: &&BotKind| {
        let bot = kind.profile.as_ref();
        bot.is_some_and(|bot| {
            let turns = turns(scenario, pushes, &kind.name, &bot.value, effort);
            turns.settle().looks()
        })
    };
    let names = pushed.iter().copied().filter(looks);
    let names = names.map(|kind| kind.name.as_str()).collect();
    (!pushed.is_empty()).then_some(names)
}

/// Reports a helper that is left out, with the bots that look for walls instead of its pushes to the side, if
/// it has such pushes, and with what is lost.
fn report_helper(
    helper: &BotKind,
    looking: Option<&[&str]>,
    losses: impl Iterator<Item = &'static str>,
    report: &mut Report,
) {
    let Some(bot) = &helper.profile else {
        return;
    };
    let replaced = looking.map(|names| if names.is_empty() { NO_LOOKS } else { LOOKS });
    let reasons: Vec<_> = [HELPER].into_iter().chain(replaced).chain(losses).collect();
    let names = looking.filter(|names| !names.is_empty());
    let target = names.map(|names| format!("Wall Detection Range of {}", names.join(", ")));
    report.add_value(bot, target, &reasons);
    for pattern in &bot.value.patterns {
        report.add_value(pattern, None, &[HELPER]);
    }
    if let Some(boost) = &bot.value.boost {
        report.add_value(boost, None, &[HELPER]);
    }
    if let Some(dash) = &bot.value.dash {
        report.add_value(dash, None, &[HELPER]);
    }
    if let Some(freeze) = &bot.value.freeze {
        report.add_value(freeze, None, &[HELPER]);
    }
    if let Some(gun) = &bot.value.gun {
        report.add_value(gun, None, &[HELPER]);
    }
}

/// Returns the time before each spawn, which all bots share. The most common
/// bot decides it.
fn spawn_delay(kinds: &[&BotKind], count: i32, reasons: &mut Vec<&'static str>) -> Option<Range> {
    let (delay, differs) = shared(kinds, |bot| bot.respawn_delay)?;
    if differs {
        reasons.push("all Aimbeast bots share one spawn delay, so the most common one is used");
    }
    if delay.max >= AIMBEAST.write_bots.never {
        reasons.push("Aimbeast bots always come back, but these never do");
        return None;
    }
    if delay.max == 0.0 {
        return None;
    }
    if count > 1 && delay.max > AIMBEAST.common_engine.frame {
        reasons.push("Aimbeast waits for the delay before every spawn, one bot after the other");
    }
    Some(delay)
}

/// Returns the distance from the player that a bot gets, if it keeps one.
fn distance(
    scenario: &Scenario,
    pushes: &Pushes,
    name: &str,
    bot: &Bot,
    effort: Effort,
) -> Option<NewDistance> {
    let room = pushes.surroundings(name);
    let start = start(scenario, name);
    movement::new_distance(name, bot, room.as_ref(), start, life(scenario, bot), effort)
}

/// Returns how long a bot lives if only the player can kill it.
fn life(scenario: &Scenario, bot: &Bot) -> Life {
    let time_scale = scenario.time_scale.value;
    let run = scenario.time_limit.value * time_scale;
    let hits = first_weapon(scenario).map(|weapon| Hits::new(weapon, scenario));
    Life {
        time: hits
            .as_ref()
            .map_or(run, |hits| hits.life(bot, run, time_scale)),
        can_end: hits.is_none_or(|hits| hits.may_kill(bot, run)),
    }
}

/// Returns how a bot turns around at walls.
fn turns(scenario: &Scenario, pushes: &Pushes, name: &str, bot: &Bot, effort: Effort) -> NewTurns {
    let distance = distance(scenario, pushes, name, bot, effort);
    movement::new_turns(
        name,
        bot,
        pushes.surroundings(name).as_ref(),
        distance,
        effort,
    )
}

/// Returns how far from the player a bot starts, unless the player can move.
fn start(scenario: &Scenario, bot: &str) -> Option<Range> {
    let player = &scenario.player.as_ref()?.value;
    let map = &scenario.geometry.as_ref()?.value;
    let is_still = player.character.movement.speed == 0.0;
    is_still.then(|| map.distances(bot)).flatten()
}

/// Writes a bot with its movement profiles and what becomes of all pushes for it, and
/// returns its name.
fn write_bot(
    name: &str,
    bot: &Sourced<Bot>,
    only_headshots: bool,
    influences: Influences,
    pushes: Effect,
    parts: &mut Parts,
    report: &mut Report,
) -> Result<String, Box<dyn Error>> {
    let mut reasons = pushes.reasons;
    let character = &bot.value.character;
    let mut records = body_records(&character.hitbox, &mut reasons);
    if character.hitbox.only_headshots && !only_headshots {
        reasons.push("hits on the body count too, because not all bots ignore them");
    }
    records.extend(health_records(character));
    records.push(("LockRotationOnSpawn?", Value::Bool(bot.value.keeps_view)));
    reasons.extend(gain_loss(character, influences.can_hurt));
    records.extend(physics_records(
        &character.movement,
        Steering::of_bot(&bot.value, influences.turns.strength()),
    ));
    reasons.extend(drag::losses(&bot.value));
    records.extend(movement::write(
        &bot.value,
        influences,
        parts,
        report,
        &mut reasons,
    )?);
    records.extend(pushes.records);
    let leap = bot.value.boost.as_ref();
    let leap = leap.and_then(|boost| Some((&boost.value, boost.value.along?)));
    records.extend(leap.map_or(Vec::new(), |(boost, along)| {
        leaps::records(boost, along, character)
    }));
    if let Some(approach) = &bot.value.approach {
        records.extend(growth::records(approach));
        reasons.push(IN_PLACE);
    }
    let dash = bot.value.dash.as_ref();
    records.extend(dash.map_or(Vec::new(), |dash| dash::write::records(&dash.value)));
    if let Some(gun) = &bot.value.gun {
        records.extend(guns::write(gun, parts, report)?);
    }
    if !bot.value.scores {
        records.extend(SCORE_MULTIPLIERS.map(|name| (name, number(0.0))));
    }
    let name = parts.add(&BOT, name, &BOT_RECORDS, records)?;
    let target = format!("{name}.{}", BOT.extension);
    if let Some(boost) = &bot.value.boost {
        let losses: Vec<_> = match leap {
            Some((boost, along)) => leaps::losses(boost, along, &bot.value).collect(),
            None => boosts::losses(&boost.value, &bot.value).collect(),
        };
        report.add_value(boost, Some(target.clone()), &losses);
    }
    if let Some(dash) = dash {
        let losses: Vec<_> = dash::write::losses(&dash.value, &bot.value).collect();
        report.add_value(dash, Some(target.clone()), &losses);
    }
    if let Some(freeze) = &bot.value.freeze {
        let losses = freezes::losses(&freeze.value);
        report.add_value(freeze, Some(target.clone()), &losses);
    }
    report.add_value(bot, Some(target), &reasons);
    Ok(name)
}
