//! Writes the bots as `.bot` files, with a `.lmp` file for each movement profile
//! (docs/aimbeast-sgo-format.md, section 6), and reads such files.
//!
//! Distances and speeds are the same numbers in every Unreal Engine game. Sizes
//! are factors of shapes whose real size comes from the game's own bot and its
//! meshes.

use std::error::Error;

use crate::body::write::first_weapon;
use crate::common::steering as drag;
use crate::common::steering::Steering;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::Parts;
use crate::file::parts::number;
use crate::file::parts::text;
use crate::file::presets::BOT_RECORDS;
use crate::file::schema::BOT;
use crate::reaction::hits::Hits;
use crate::reaction::pushes::Effect;
use crate::reaction::pushes::Pushes;
use crate::wall::slopes;
use crate::write::movement;
use crate::write::movement::Influences;
use crate::write::movement::Life;
use crate::write::movement::NewDistance;
use crate::write::movement::NewTurns;
use crate::write::penalty;
use contracts::Effort;
use contracts::model::BotKind;
use contracts::model::Order;
use contracts::model::Scenario;
use contracts::model::Sourced;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Character;
use contracts::model::profiles::Hitbox;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Range;
use contracts::model::profiles::Shape;
use contracts::report::Report;
use contracts::trainer::Search;
use simulation::zones::Fate;

pub(crate) use crate::dash::write::mean_pause as blink_pause;
pub(crate) use crate::reaction::hits::Shots;

/// Radius in centimetres of a ball with the size 1, and half the length of such a
/// box.
pub(crate) const BODY_RADIUS: f64 = 25.0;

/// Radius of the body of a capsule with the size 1.
pub(crate) const CAPSULE_RADIUS: f64 = 35.0;

/// Height of the straight part of a capsule with the size 1.
const CAPSULE_LENGTH: f64 = 100.0;

/// Radius of a head with the size 1.
pub(crate) const HEAD_RADIUS: f64 = 17.5;

/// Distance between the top of a capsule and the bottom of its head for each size 1
/// of the body, if the offset of the head is 1 (docs/porting-open-questions.md,
/// question 7).
pub(crate) const HEAD_STEP: f64 = 0.35;

/// Smallest size of a capsule's straight part that a known file has.
pub(crate) const SHORTEST: f64 = 0.02;

/// Delay in seconds from which a bot never comes back within a run.
const NEVER: f64 = 100.0;

/// Delay in seconds that nobody notices, because it is about one frame long.
pub(crate) const FRAME: f64 = 0.02;

/// Time in seconds after which a bot regains health again. It is so short that the health changes
/// evenly.
const HEALTH_INTERVAL: f64 = 0.1;

/// Time in seconds after a hit in which a bot gains no health.
pub(crate) const HIT_PAUSE: f64 = 0.25;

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
    let is_slowed = crate::reaction::slowing::is_used(model);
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
                    penalty: penalty(model, &bot.value),
                    height: pushes.free_height(kind),
                };
                let mut effect = pushes.effect(kind, &kinds);
                if let Some(fate) = fate {
                    crate::spawn::lives::add(fate, &mut effect);
                }
                let blocks = meet && bot.value.blocks;
                let blocks = ("EnableBotCollisions?", Value::Bool(blocks));
                effect.records.push(blocks);
                let map = model.geometry.as_ref().map(|map| &map.value);
                let ends = slopes::records(map, &kind.name, &bot.value);
                effect.records.extend(ends);
                let lifted =
                    crate::reaction::knockback::bot_records(&bot.value, model, &mut effect.reasons);
                effect.records.extend(lifted);
                effect
                    .reasons
                    .extend(crate::reaction::slowing::loss(&bot.value, model));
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
        reasons.extend(crate::spawn::waves::loss(&kinds));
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
        target.push_str(crate::spawn::waves::TARGET);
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

/// Returns what the most common bot says about something that all bots share, and
/// whether others say something else.
pub(crate) fn shared<T: Copy + PartialEq>(
    kinds: &[&BotKind],
    get: impl Fn(&Bot) -> T,
) -> Option<(T, bool)> {
    let known = kinds
        .iter()
        .filter_map(|kind| Some((kind.weight, get(&kind.profile.as_ref()?.value))));
    let known: Vec<_> = known.collect();
    let heavier = |best: (f64, T), next: (f64, T)| if next.0 > best.0 { next } else { best };
    let (_, best) = known.iter().copied().reduce(heavier)?;
    Some((best, known.iter().any(|(_, other)| *other != best)))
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
fn life(model: &Scenario, bot: &Bot) -> Life {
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
        crate::jump::leaps::records(boost, along, character)
    }));
    if let Some(approach) = &bot.value.approach {
        records.extend(crate::body::growth::records(approach));
        reasons.push(crate::body::growth::IN_PLACE);
    }
    let dash = bot.value.dash.as_ref();
    records.extend(dash.map_or(Vec::new(), |dash| crate::dash::write::records(&dash.value)));
    if let Some(gun) = &bot.value.gun {
        records.extend(crate::weapon::guns::write(gun, parts, report)?);
    }
    if !bot.value.scores {
        records.extend(SCORE_MULTIPLIERS.map(|name| (name, number(0.0))));
    }
    let name = parts.add(&BOT, name, &BOT_RECORDS, records)?;
    let target = format!("{name}.{}", BOT.extension);
    if let Some(boost) = &bot.value.boost {
        let losses: Vec<_> = match leap {
            Some((boost, along)) => crate::jump::leaps::losses(boost, along, &bot.value).collect(),
            None => movement::boost_losses(&boost.value, &bot.value).collect(),
        };
        report.add_value(boost, Some(target.clone()), &losses);
    }
    if let Some(dash) = dash {
        let losses: Vec<_> = crate::dash::write::losses(&dash.value, &bot.value).collect();
        report.add_value(dash, Some(target.clone()), &losses);
    }
    if let Some(freeze) = &bot.value.freeze {
        let losses = movement::freeze_losses(&freeze.value);
        report.add_value(freeze, Some(target.clone()), &losses);
    }
    report.add_value(bot, Some(target), &reasons);
    Ok(name)
}

/// Tells whether a body becomes a capsule. With a head, every one does, because only capsules have
/// heads.
pub(crate) fn is_capsule(hitbox: &Hitbox) -> bool {
    hitbox.shape == Shape::Cylinder || hitbox.head.is_some()
}

/// Returns the records for the shape and size of a bot.
fn body_records(hitbox: &Hitbox, reasons: &mut Vec<&'static str>) -> Vec<NamedValue> {
    let radius = number(hitbox.radius / BODY_RADIUS);
    match hitbox.shape {
        Shape::Sphere if !is_capsule(hitbox) => vec![
            ("BotType", text("SPHERE")),
            ("SphereRadiusMin", radius.clone()),
            ("SphereRadiusMax", radius),
        ],
        Shape::Box if !is_capsule(hitbox) => {
            let height = number(hitbox.height / 2.0 / BODY_RADIUS);
            vec![
                ("BotType", text("BOX")),
                ("BoxWidthMin", radius.clone()),
                ("BoxWidthMax", radius.clone()),
                ("BoxLengthMin", radius.clone()),
                ("BoxLengthMax", radius),
                ("BoxHeightMin", height.clone()),
                ("BoxHeightMax", height),
            ]
        }
        _ => capsule_records(hitbox, reasons),
    }
}

/// Returns the height of a capsule with this radius and size of its straight part.
pub(crate) fn capsule_height(radius: f64, length: f64) -> f64 {
    2.0 * radius + CAPSULE_LENGTH * length
}

/// Returns the records for a capsule. One that stands for a ball has no straight
/// part.
fn capsule_records(hitbox: &Hitbox, reasons: &mut Vec<&'static str>) -> Vec<NamedValue> {
    let radius = number(hitbox.radius / CAPSULE_RADIUS);
    match hitbox.shape {
        Shape::Sphere => {}
        Shape::Cylinder => reasons.push("a cylinder gets round ends"),
        Shape::Box => reasons.push("a box becomes a capsule"),
    }
    let length = (hitbox.height - 2.0 * hitbox.radius) / CAPSULE_LENGTH;
    if length < 0.0 {
        reasons.push("a body that is wider than high becomes a ball");
    }
    let length = length.max(SHORTEST);
    let mut records = vec![
        ("BotType", text("CAPSULE")),
        ("CapsuleRadiusMin", radius.clone()),
        ("CapsuleRadiusMax", radius),
        ("CapsuleHeightMin", number(length)),
        ("CapsuleHeightMax", number(length)),
    ];
    if let Some(head) = hitbox.head {
        let longer = capsule_height(hitbox.radius, length) - hitbox.height;
        let gap = head.offset - head.radius - longer / 2.0;
        let size = hitbox.radius.max(f64::EPSILON) / CAPSULE_RADIUS;
        let offset = gap / (size * HEAD_STEP);
        let radius = number(head.radius / HEAD_RADIUS);
        records.extend([
            ("CapsuleHideHead?", Value::Bool(false)),
            ("CapsuleHeadRadiusMin", radius.clone()),
            ("CapsuleHeadRadiusMax", radius),
            ("CapsuleHeadVerticalOffset", number(offset)),
        ]);
    }
    records
}

/// Returns the records for the health of a bot. One that loses its health by
/// itself has a life time instead.
fn health_records(character: &Character) -> Vec<NamedValue> {
    let gain = character.regeneration;
    let mut records = vec![
        ("Invincible?", Value::Bool(character.invincible)),
        ("Health", number(character.health)),
    ];
    if let Some(life) = character.life() {
        records.extend([("LifeTime?", Value::Bool(true)), ("LifeTime", number(life))]);
    }
    if gain > 0.0 {
        records.extend([
            ("EnableHealthRegen?", Value::Bool(true)),
            ("HealthRegenAmount", number(gain * HEALTH_INTERVAL)),
            ("HealthRegenInterval", number(HEALTH_INTERVAL)),
        ]);
    }
    records
}

/// Returns the reason for a bot whose gain of health stops for another time after a hit, if it can
/// survive one. Less than a step of the gain makes no difference.
fn gain_loss(character: &Character, can_hurt: bool) -> Option<&'static str> {
    let gains = character.regeneration > 0.0 && !character.invincible && can_hurt;
    let is_same = (character.hit_pause - HIT_PAUSE).abs() < HEALTH_INTERVAL;
    (gains && !is_same).then_some(if character.hit_pause > 0.0 {
        "each hit stops its gain of health for 0.25 s instead of the time in its profile"
    } else {
        "each hit stops its gain of health for 0.25 s instead of not at all"
    })
}

/// Returns the records for what moves or stops a bot, besides its speed. Nothing pulls
/// down a flying one. Any bot keeps its last direction in the air unless
/// `ForceMaxAirAcceleration?` is on (docs/porting-followup.md, C-012).
fn physics_records(movement: &Movement, steering: Steering) -> Vec<NamedValue> {
    let floats = movement.floats();
    let gravity = if floats { 0.0 } else { movement.gravity };
    let mut records = vec![
        ("JumpVelocity", number(movement.jump_speed)),
        ("MovementAcceleration", number(steering.acceleration)),
        ("GroundFriction", number(steering.friction)),
        ("BrakingFriction", number(steering.braking_friction)),
        ("BrakingDeceleration", number(movement.braking_deceleration)),
        ("MaxStepHeight", number(movement.step_height)),
        ("MaxWalkableFloorAngle", number(movement.steepest_slope)),
        ("AirControl", number(steering.air_control)),
        ("GravityScale", number(gravity)),
        (
            "ForceMaxAirAcceleration?",
            Value::Bool(!movement.keeps_direction),
        ),
    ];
    if let Some(speed) = movement.fall_speed {
        records.extend([
            ("LimitTerminalVelocity?", Value::Bool(true)),
            ("TerminalVelocity", number(speed)),
            ("TerminalVelocityDrag", number(0.0)),
        ]);
    }
    records
}
