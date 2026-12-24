//! Writes the bots as `.bot` files, with a `.lmp` file for each movement profile
//! (docs/aimbeast-sgo-format.md, section 6), and reads such files.
//!
//! Distances and speeds are the same numbers in every Unreal Engine game. Sizes
//! are factors of shapes whose real size comes from the game's own bot and its
//! meshes.

use crate::body::growth;
use crate::body::growth::IN_PLACE;
use crate::body::write::body_records;
use crate::body::write::gain_loss;
use crate::body::write::health_records;
use crate::body::write::physics_records;
use crate::common::engine::FRAME;
use crate::common::kinds::shared;
use crate::common::steering as drag;
use crate::common::steering::Steering;
use crate::common::weapons::first_weapon;
use crate::dash;
use crate::distance::write::NewDistance;
use crate::file::format::Value;
use crate::file::parts::Parts;
use crate::file::parts::number;
use crate::file::presets::BOT_RECORDS;
use crate::file::schema::BOT;
use crate::jump::boosts;
use crate::jump::leaps;
use crate::movement::freezes;
use crate::movement::write::Life;
use crate::reaction::hits::Hits;
use crate::reaction::knockback::bot_records;
use crate::reaction::pushes::Effect;
use crate::reaction::pushes::Pushes;
use crate::reaction::slowing;
use crate::reaction::slowing::is_used;
use crate::spawn::lives;
use crate::spawn::waves;
use crate::spawn::waves::TARGET;
use crate::wall::slopes;
use crate::wall::write::NewTurns;
use crate::weapon::guns;
use crate::write::ends_by_kills;
use crate::write::movement;
use crate::write::movement::Influences;
use crate::write::penalty;
use contracts::Effort;
use contracts::model::BotKind;
use contracts::model::Order;
use contracts::model::Scenario;
use contracts::model::Sourced;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Range;
use contracts::report::Report;
use contracts::trainer::Search;
use simulation::zones::Fate;
use std::error::Error;

/// Delay in seconds from which a bot never comes back within a run.
const NEVER: f64 = 100.0;

/// Records with the factors of the points for a kill, a hit on the body and a hit
/// on the head.
pub(crate) const SCORE_MULTIPLIERS: [&str; 3] = [
    "KillScoreMultiplier",
    "BodyHitScoreMultiplier",
    "HeadshotScoreMultiplier",
];

/// Reason for bots that only help others.
const HELPER: &str =
    "it is no target but would take the place of one in Aimbeast, so this helper is left out";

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
    /// Whether the kinds appear in their order.
    pub in_turn: bool,
    /// Whether all bots appear at once, as soon as all of them are dead.
    pub together: bool,
    /// Whether hits on the body of any bot do nothing.
    pub only_headshots: bool,
    /// Time before a bot appears, if there is any.
    pub delay: Option<Range>,
    /// Radius around each bot in which no other one appears.
    pub free_radius: f64,
    /// What the zones of the map do to each kind.
    pub fates: Vec<Option<Fate>>,
}

/// Returns the searches that the bots need that are no helpers.
pub(crate) fn searches(model: &Scenario, effort: Effort) -> Vec<Search> {
    let pushes = Pushes::new(model, effort);
    let kinds = without_helpers(&model.bots.value.kinds, &pushes, &mut Report::default());
    let searches = kinds.iter().flat_map(|kind| {
        let bot = kind.profile.as_ref();
        let kept = bot.and_then(|bot| distance(model, &kind.name, &bot.value, effort));
        let turns = bot.map(|bot| turns(model, &pushes, &kind.name, &bot.value, effort));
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
    model: &'a Scenario,
    effort: Effort,
    parts: &mut Parts,
    report: &mut Report,
) -> Result<NewBots<'a>, Box<dyn Error>> {
    let bots = &model.bots.value;
    let pushes = Pushes::new(model, effort);
    let kinds = without_helpers(&bots.kinds, &pushes, report);
    let mut profiles = kinds.iter().filter_map(|kind| kind.profile.as_ref());
    let is_known = profiles.clone().next().is_some();
    let only_headshots = is_known && profiles.all(|bot| bot.value.character.hitbox.only_headshots);
    let mut names: Vec<String> = Vec::new();
    let hits = first_weapon(model).map(|weapon| Hits::new(weapon, model));
    let is_slowed = is_used(model);
    let fates: Vec<_> = kinds.iter().map(|kind| pushes.fate(kind)).collect();
    let meet = bots.count > 1 && kinds.iter().any(|kind| moves(kind));
    for (kind, fate) in kinds.iter().zip(&fates) {
        names.push(match &kind.profile {
            Some(bot) => {
                let life = life(model, &bot.value);
                let influences = Influences {
                    turns: turns(model, &pushes, &kind.name, &bot.value, effort).settle(),
                    distance: distance(model, &kind.name, &bot.value, effort),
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
                    penalty: penalty(model, ends_by_kills(model), &bot.value),
                    height: pushes.free_height(kind),
                };
                let mut effect = pushes.effect(kind, &kinds);
                if let Some(fate) = fate {
                    lives::add(fate, &mut effect);
                }
                let blocks = meet && bot.value.blocks;
                let blocks = ("EnableBotCollisions?", Value::Bool(blocks));
                effect.records.push(blocks);
                let map = model.geometry.as_ref().map(|map| &map.value);
                let ends = slopes::records(map, &kind.name, &bot.value);
                effect.records.extend(ends);
                let lifted = bot_records(&bot.value, model, &mut effect.reasons);
                effect.records.extend(lifted);
                effect.reasons.extend(slowing::loss(&bot.value, model));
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
    } else if kinds.len() > 1 && count > 1 && bots.order != Order::Random {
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
    report.add_value(&model.bots, Some(target), &reasons);
    Ok(NewBots {
        names,
        weights: kinds.iter().map(|kind| kind.weight as f32).collect(),
        count,
        in_turn: bots.order == Order::InTurn,
        together: bots.together,
        only_headshots,
        delay,
        free_radius,
        fates,
        kinds,
    })
}

/// Tells whether a kind of bots moves to a side, ahead or back.
fn moves(kind: &BotKind) -> bool {
    let bot = kind.profile.as_ref();
    bot.is_some_and(|bot| bot.value.moves_level())
}

/// Adds up how often some bots appear.
fn total_weight(kinds: &[&BotKind]) -> f64 {
    kinds.iter().map(|kind| kind.weight).sum()
}

/// Leaves out the helpers, unless there are no others.
fn without_helpers<'a>(
    kinds: &'a [BotKind],
    pushes: &Pushes,
    report: &mut Report,
) -> Vec<&'a BotKind> {
    let is_helper = |kind: &&BotKind| {
        let bot = kind.profile.as_ref();
        bot.is_some_and(|bot| bot.value.is_helper)
    };
    let (helpers, others): (Vec<_>, Vec<_>) = kinds.iter().partition(is_helper);
    if others.is_empty() {
        return helpers;
    }
    for helper in helpers {
        let Some(bot) = &helper.profile else {
            continue;
        };
        let mut reasons = vec![HELPER];
        reasons.extend(pushes.losses(helper, &others));
        report.add_value(bot, None, &reasons);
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
    others
}

/// Returns the time before each spawn, which all bots share. The most common
/// bot decides it.
fn spawn_delay(kinds: &[&BotKind], count: i32, reasons: &mut Vec<&'static str>) -> Option<Range> {
    let (delay, differs) = shared(kinds, |bot| bot.respawn_delay)?;
    if differs {
        reasons.push("all Aimbeast bots share one spawn delay, so the most common one is used");
    }
    if delay.max >= NEVER {
        reasons.push("Aimbeast bots always come back, but these never do");
        return None;
    }
    if delay.max == 0.0 {
        return None;
    }
    if count > 1 && delay.max > FRAME {
        reasons.push("Aimbeast waits for the delay before every spawn, one bot after the other");
    }
    Some(delay)
}

/// Returns the distance from the player that a bot gets, if it keeps one.
fn distance(model: &Scenario, name: &str, bot: &Bot, effort: Effort) -> Option<NewDistance> {
    movement::new_distance(bot, start(model, name), life(model, bot), effort)
}

/// Returns how long a bot lives if only the player can kill it.
pub(crate) fn life(model: &Scenario, bot: &Bot) -> Life {
    let time_scale = model.time_scale.value;
    let run = model.time_limit.value * time_scale;
    let hits = first_weapon(model).map(|weapon| Hits::new(weapon, model));
    Life {
        time: hits
            .as_ref()
            .map_or(run, |hits| hits.life(bot, run, time_scale)),
        can_end: hits.is_none_or(|hits| hits.may_kill(bot, run)),
    }
}

/// Returns how a bot turns around at walls.
fn turns(model: &Scenario, pushes: &Pushes, name: &str, bot: &Bot, effort: Effort) -> NewTurns {
    let distance = distance(model, name, bot, effort);
    movement::new_turns(
        name,
        bot,
        pushes.surroundings(name).as_ref(),
        distance,
        effort,
    )
}

/// Returns how far from the player a bot starts, unless the player can move.
fn start(model: &Scenario, bot: &str) -> Option<Range> {
    let player = &model.player.as_ref()?.value;
    let map = &model.geometry.as_ref()?.value;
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
