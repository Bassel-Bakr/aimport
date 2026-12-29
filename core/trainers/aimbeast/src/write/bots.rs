//! Writes the bots as `.bot` files, with a `.lmp` file for each movement profile
//! (docs/aimbeast-sgo-format.md, section 6).
//!
//! Distances and speeds are the same numbers in every Unreal Engine game. Sizes
//! are factors of shapes whose real size comes from the game's own bot and its
//! meshes.

#[cfg(test)]
mod tests;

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
use crate::movement::write::Life;
use crate::reaction::hits::{Hits, Shots};
use crate::reaction::knockback::bot_records;
use crate::reaction::pushes::Pushes;
use crate::reaction::replacement::Effect;
use crate::reaction::slowing;
use crate::reaction::slowing::is_used;
use crate::score::penalties::{penalty, touch};
use crate::score::write::SCORE_MULTIPLIERS;
use crate::session::write::ends_by_kills;
use crate::spawn::once::appear_once;
use crate::spawn::waves::TARGET;
use crate::spawn::{lives, sides, waves};
use crate::wall::rebounds::{self, Rebounds};
use crate::wall::slopes;
use crate::wall::turns::NewTurns;
use crate::wall::write::Turns;
use crate::weapon::guns;
use crate::write::movement;
use crate::write::movement::Influences;
use crate::write::overhead;
use crate::write::settled;
use crate::write::trials::{Candidate, Trials};
use crate::zone::write::ends_run;
use contracts::Effort;
use contracts::report::Report;
use contracts::scenario::profiles::{Bot, Range, Rebound, Touch};
use contracts::scenario::{BotKind, Order, Scenario, Sourced};
use contracts::trainer::Search;
use simulation::zones::Fate;
use std::sync::{Arc, OnceLock};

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

/// Reason for several bots of which each one was hidden for a moment.
const HIDDEN: &str = "the bots are there as soon as they come back, but in the source nobody sees or hits them for a moment then";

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

/// How the settings of the new bots are chosen.
#[derive(Clone, Copy)]
pub(crate) struct Choosing<'a> {
    /// How long searches may take.
    pub effort: Effort,
    /// How some bots make up for walls that do not throw them back.
    pub rebounds: &'a Rebounds,
    /// How long searches for their movement may take. Nothing is searched for on a stage for trials.
    pub movement: Effort,
    /// Plays the new bots by the rules of the game, if that may take long.
    pub trials: Option<&'a Trials>,
    /// Whether each kind of bots has places of its own.
    pub is_tied: bool,
}

/// What a new bot gets with every way to turn around at walls and to keep its distance.
#[derive(Clone)]
pub(crate) struct Fixtures {
    /// Whether hits on the body of any bot do nothing.
    only_headshots: bool,
    /// The shots that hit it, if it survives one.
    shots: Option<Shots>,
    /// Whether a single hit can leave it alive.
    can_hurt: bool,
    /// Whether hits slow it down for a time.
    is_slowed: bool,
    /// How long it lives.
    life: Life,
    /// Points that the player loses when it dies by itself.
    penalty: f64,
    /// Free height between the floor and the ceiling where it appears, if there are both.
    height: Option<f64>,
    /// How many times as strong it brakes, if it waits at that floor and that ceiling.
    stays: Option<f64>,
    /// How it makes up for walls that do not throw it back, if it does.
    rebound: Option<Rebound>,
    /// Whether a hit on it ends the run.
    ends: bool,
    /// What happens when the player touches it, with the points of the new scenario.
    touch: Option<Touch>,
    /// Records for what others do to it, and what is lost of that.
    effect: Effect,
}

impl Fixtures {
    /// Writes a bot with these, and with a way to turn around and to keep its distance. Returns its new name.
    pub fn write(
        self,
        (name, bot): (&str, &Sourced<Bot>),
        (turns, distance): (Turns, Option<Arc<NewDistance>>),
        parts: &mut Parts,
        report: &mut Report,
    ) -> Result<String, Box<dyn Error>> {
        let influences = Influences {
            turns,
            distance,
            shots: self.shots,
            can_hurt: self.can_hurt,
            is_slowed: self.is_slowed,
            life: self.life,
            penalty: self.penalty,
            height: self.height,
            stays: self.stays,
            rebound: self.rebound,
            ends: self.ends,
            touch: self.touch,
        };
        write_bot(
            name,
            bot,
            self.only_headshots,
            influences,
            self.effect,
            parts,
            report,
        )
    }
}

/// The bots of a scenario that are kept.
struct Cast<'a> {
    /// The scenario.
    scenario: &'a Scenario,
    /// The scenario as it was read.
    source: &'a Scenario,
    /// What bots do to others.
    pushes: Pushes<'a>,
    /// The bots.
    kinds: Vec<&'a BotKind>,
    /// Whether hits on the body of any of them do nothing.
    only_headshots: bool,
    /// How some of them make up for walls that do not throw them back.
    rebounds: &'a Rebounds,
}

impl Cast<'_> {
    /// Tells whether a bot with a fate gets into a zone that ends the run, so that it never dies there.
    fn ends_run(&self, fate: &Fate) -> bool {
        let map = self.scenario.geometry.as_ref().map(|map| &map.value);
        let zones = map.into_iter().flat_map(|map| map.zones.iter().enumerate());
        let limit = self.scenario.damage_limit.value;
        zones
            .filter(|(index, _)| fate.touched.contains_key(index))
            .any(|(_, zone)| ends_run(zone, limit))
    }

    /// Returns what a bot gets with every way to turn around at walls and to keep its distance.
    fn fixtures(&self, kind: &BotKind, bot: &Bot, fate: Option<&Fate>) -> Fixtures {
        let Self {
            scenario,
            pushes,
            kinds,
            ..
        } = self;
        let life = life(scenario, bot);
        let hits = first_weapon(scenario).map(|weapon| Hits::new(weapon, scenario));
        let mut effect = pushes.effect(kind, kinds);
        let fate = fate.filter(|fate| !self.ends_run(fate));
        if let Some(fate) = fate {
            lives::add(fate, &mut effect.records, &mut effect.reasons);
        }
        let meet = scenario.bots.value.count > 1 && kinds.iter().any(|kind| moves(kind));
        let blocks = (
            "EnableBotCollisions?",
            Value::Bool(meet && bot.blocks || bot.touch.is_some()),
        );
        effect.records.push(blocks);
        let map = scenario.geometry.as_ref().map(|map| &map.value);
        effect.records.extend(slopes::records(map, &kind.name, bot));
        let lifted = bot_records(bot, scenario, time_in_air, &mut effect.reasons);
        effect.records.extend(lifted);
        effect.reasons.extend(slowing::loss(bot, scenario));
        Fixtures {
            only_headshots: self.only_headshots,
            shots: hits.as_ref().and_then(|hits| hits.shots(bot)),
            can_hurt: hits.as_ref().is_none_or(|hits| hits.is_survivor(bot)),
            is_slowed: is_used(scenario),
            life: Life {
                can_end: life.can_end || fate.is_some_and(|fate| fate.life().is_some()),
                ..life
            },
            penalty: penalty(scenario, ends_by_kills(scenario), bot),
            height: pushes.free_height(kind),
            stays: bot
                .character
                .movement
                .tuning
                .wait
                .filter(|_| pushes.is_flat(kind)),
            rebound: self.rebounds.get(&kind.name).copied(),
            ends: bot.touch.is_none() && overhead::ends_run(self.source, bot),
            touch: touch(scenario, ends_by_kills(scenario), bot),
            effect,
        }
    }

    /// Returns how a bot turns around at walls, and the distance from the player that it gets, if it keeps one. Both are chosen by what the
    /// bot does in its new files.
    fn chosen(
        &self,
        (kind, bot): (&BotKind, &Sourced<Bot>),
        choosing: Choosing,
        fate: Option<&Fate>,
    ) -> (NewTurns, Option<Arc<NewDistance>>) {
        let (name, effort) = (&kind.name, choosing.movement);
        let room = self.pushes.surroundings(name);
        let mut turns = movement::new_turns(name, &bot.value, room.as_ref(), effort);
        let mut distance = distance(self.scenario, &self.pushes, name, &bot.value, effort);
        let is_searched =
            turns.is_searched() || distance.as_ref().is_some_and(NewDistance::is_searched);
        if let Some(trials) = choosing.trials.filter(|_| is_searched) {
            let moves = (turns.usual(), distance.as_ref());
            let candidate = Arc::new(self.candidate((kind, bot), moves, fate));
            if let Some(distance) = &mut distance {
                distance.try_with(|| trials.distance(&candidate));
            }
            turns.try_with(|| trials.turns(&candidate));
        }
        let distance = distance.map(Arc::new);
        turns.keep(distance.clone().map(movement::keeping));
        (turns, distance)
    }

    /// Returns a bot as it is tried, with what it does if nothing better is found. It never makes up for walls that do not throw it back, because that comes
    /// after its settings.
    fn candidate(
        &self,
        (kind, bot): (&BotKind, &Sourced<Bot>),
        (turns, distance): (Turns, Option<&NewDistance>),
        fate: Option<&Fate>,
    ) -> Candidate {
        Candidate {
            name: kind.name.clone(),
            bot: bot.clone(),
            fixtures: Fixtures {
                rebound: None,
                ..self.fixtures(kind, &bot.value, fate)
            },
            turns,
            distance: distance.map(NewDistance::usual),
            main: movement::main(&bot.value),
            place: OnceLock::new(),
        }
    }

    /// Returns the names of the bots that look for walls instead of the pushes to the side that a helper gives
    /// them. There is nothing if it gives none, or if these are only lost.
    fn looking(&self, helper: &BotKind, choosing: Choosing) -> Option<Vec<&str>> {
        let pushed = self.pushes.pushed_aside(helper, &self.kinds);
        let looks = |kind: &&BotKind| {
            let bot = kind.profile.as_ref();
            bot.is_some_and(|bot| {
                let fate = self.pushes.fate(kind);
                let (turns, _) = self.chosen((kind, bot), choosing, fate.as_ref());
                turns.settle().looks()
            })
        };
        let names = pushed.iter().copied().filter(looks);
        let names = names.map(|kind| kind.name.as_str()).collect();
        (!pushed.is_empty()).then_some(names)
    }
}

/// Tells whether hits on the body of any of some bots do nothing.
fn only_headshots(kinds: &[&BotKind]) -> bool {
    let mut profiles = kinds.iter().filter_map(|kind| kind.profile.as_ref());
    let is_known = profiles.clone().next().is_some();
    is_known && profiles.all(|bot| bot.value.character.hitbox.only_headshots)
}

/// Returns the searches that the bots need that are no helpers.
pub(crate) fn searches(scenario: &Scenario, effort: Effort) -> Vec<Search> {
    let trials = Trials::new(scenario, effort);
    let limited = settled::settle(scenario);
    let source = scenario;
    let scenario = limited.as_ref().unwrap_or(scenario);
    let [_, kinds] = without_helpers(&scenario.bots.value.kinds);
    let rebounds = Rebounds::default();
    let choosing = Choosing {
        effort,
        movement: effort,
        rebounds: &rebounds,
        trials: trials.as_ref(),
        is_tied: false,
    };
    let cast = Cast {
        scenario,
        source,
        pushes: Pushes::new([scenario, source], effort, time_in_air),
        only_headshots: only_headshots(&kinds),
        kinds,
        rebounds: &rebounds,
    };
    let searches = cast.kinds.iter().flat_map(|kind| {
        let bot = kind.profile.as_ref();
        let chosen = bot.map(|bot| {
            let fate = cast.pushes.fate(kind);
            cast.chosen((kind, bot), choosing, fate.as_ref())
        });
        let (turns, kept) = chosen.unzip();
        [
            cast.pushes.search(kind),
            kept.flatten().and_then(NewDistance::search),
            turns.and_then(NewTurns::search),
        ]
    });
    searches.flatten().collect()
}

/// Writes every bot that is no helper, and how walls throw it up and down. The scenario comes with the one that still has all rules of its own game. Returns what
/// the scenario must say about them.
pub(crate) fn write<'a>(
    [scenario, source]: [&'a Scenario; 2],
    choosing: Choosing,
    parts: &mut Parts,
    report: &mut Report,
) -> Result<NewBots<'a>, Box<dyn Error>> {
    let bots = &scenario.bots.value;
    let [helpers, kinds] = without_helpers(&bots.kinds);
    let cast = Cast {
        scenario,
        source,
        pushes: Pushes::new([scenario, source], choosing.effort, time_in_air),
        only_headshots: only_headshots(&kinds),
        kinds: kinds.clone(),
        rebounds: choosing.rebounds,
    };
    for helper in helpers {
        let looking = cast.looking(helper, choosing);
        let losses = cast.pushes.losses(helper, &kinds);
        report_helper(helper, looking.as_deref(), losses, report);
    }
    let is_known = kinds.iter().any(|kind| kind.profile.is_some());
    let mut names: Vec<String> = Vec::new();
    let fates: Vec<_> = kinds.iter().map(|kind| cast.pushes.fate(kind)).collect();
    for (kind, fate) in kinds.iter().zip(&fates) {
        names.push(match &kind.profile {
            Some(bot) => {
                let (turns, distance) = cast.chosen((kind, bot), choosing, fate.as_ref());
                let fixtures = cast.fixtures(kind, &bot.value, fate.as_ref());
                let moves = (turns.settle(), distance);
                fixtures.write((&kind.name, bot), moves, parts, report)?
            }
            None => kind.name.clone(),
        });
    }
    let share = total_weight(&kinds) / total_weight(&bots.kinds.iter().collect::<Vec<_>>());
    let count = (f64::from(bots.count) * share).round().max(1.0) as i32;
    let mut reasons: Vec<_> = sides::loss(&bots.kinds, bots.order).into_iter().collect();
    if !is_known {
        reasons.push("bots are not converted yet, so Aimbeast needs ones with these names");
    } else if bots.order == Order::Rounds {
        reasons.extend(rounds_loss(&kinds, count));
    } else if kinds.len() > 1
        && count > 1
        && !choosing.is_tied
        && reasons.is_empty()
        && !appear_once(kinds.iter().copied())
        && (bots.order != Order::Random || differ(&kinds))
    {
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
        only_headshots: cast.only_headshots,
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

/// Returns the time before each spawn, which all bots share. The most common time decides it. Nobody is hidden after a spawn here, so a bot that is alone comes
/// later by the time in which it was. With several bots, each one would wait for that time of all others too, so it is left out.
fn spawn_delay(kinds: &[&BotKind], count: i32, reasons: &mut Vec<&'static str>) -> Option<Range> {
    let is_later = count == 1 && !appear_once(kinds.iter().copied());
    let wait = |bot: &Bot| {
        let hidden = if is_later { bot.hidden } else { 0.0 };
        Range::new(
            bot.respawn_delay.min + hidden,
            bot.respawn_delay.max + hidden,
        )
    };
    let (delay, differs) = shared(kinds, wait)?;
    let mut bots = kinds.iter().filter_map(|kind| kind.profile.as_ref());
    if count > 1 && bots.any(|bot| bot.value.hidden > AIMBEAST.common_engine.frame) {
        reasons.push(HIDDEN);
    }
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
    let rebound = influences.rebound;
    records.extend(physics_records(
        &character.movement,
        Steering::of_bot(&bot.value, influences.turns.strength()),
    ));
    reasons.extend(drag::losses(&bot.value));
    let moves = movement::write(
        &bot.value,
        influences,
        &mut records,
        parts,
        report,
        &mut reasons,
    )?;
    records.extend(moves);
    records.extend(pushes.records);
    let note = rebound.and_then(|rebound| rebounds::note(name, &rebound, &records));
    note.into_iter().for_each(|note| report.note(note));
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
