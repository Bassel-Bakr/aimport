//! Plays the bots of a scenario by the rules of the game (docs/app.md).

pub(crate) mod bursts;
mod containers;
pub(crate) mod customs;
pub(crate) mod events;
mod fields;
mod firearms;
pub(crate) mod gaits;
pub(crate) mod gates;
pub(crate) mod legs;
pub(crate) mod needs;
pub(crate) mod trails;

use crate::AIMBEAST;
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::common::events::acts::{self, has_times, only_turns};
use crate::common::lifts::Rhythm;
use crate::common::listed::Thing;
use crate::common::looks::HEIGHTS;
use crate::common::places::blocks;
use crate::file::files::{Files, Profile, Purpose};
use crate::file::presets::{BOT_RECORDS, CHARACTER_RECORDS, MOVEMENT_RECORDS};
use crate::file::schema::{BOT, CHARACTER, MAP, MOVEMENT, RECORDING};
use crate::flight::wings;
use crate::jump::hops;
use crate::map::grounds;
use crate::map::read::meshes;
use crate::play::gaits::{Way, gait};
use crate::play::gates::Entering;
use crate::session::read::clock;
use crate::spawn::blocked::Rule;
use crate::spawn::heights::stands_below;
use crate::wall::looking::Looking;
use crate::wall::read::ranges;
use crate::zone::things::{PAD_FIELDS, PADS};
use contracts::report::Report;
use contracts::scenario::profiles::{Bot, Pattern};
use contracts::scenario::{BotKind, Scenario};
use contracts::scene::{Scene, Show};
use contracts::trainer::FindFile;
use physics::distances::crossing::Sweep;
use physics::easing::Following;
use physics::jet::{Hop, Jet};
use simulation::SIMULATION;
use simulation::scene;
use simulation::stage::customs::{Custom, Customs};
use simulation::zones::actor::{Height, Manner};
use simulation::zones::acts::{Act, Ask, Cue, Deed};
use simulation::zones::bursts::Bursts;
use simulation::zones::gait::Gait;
use simulation::zones::glide::{Curve, Form, Glider, Side};
use simulation::zones::growth::{End, Growth};
use simulation::zones::hops::Hops;
use simulation::zones::legs::Legs;
use simulation::zones::wings::Wings;

/// What only the file of a bot tells about it.
#[derive(Default)]
pub(crate) struct Own {
    /// How close a wall has to be until it turns away from it: at its sides, and ahead and back.
    ranges: [f64; 2],
    /// How its height changes, if it says so.
    height: Option<Height>,
    /// How its target flies by its own times, if it does.
    wings: Option<Arc<Wings>>,
    /// How it leaps, if it does.
    bursts: Option<Arc<Bursts>>,
    /// How it changes its size by itself, if it does.
    growth: Option<Growth>,
    /// What its events let it do.
    acts: Arc<[Act]>,
    /// How its target flies the ways that these give it.
    glider: Option<Glider>,
    /// How it tries to jump with each of its movement profiles.
    hops: BTreeMap<String, Hops>,
    /// How it walks with each of its movement profiles.
    legs: BTreeMap<String, Arc<Legs>>,
    /// How it walks to places, stops and crouches, by the names of its movement profiles.
    gaits: BTreeMap<String, Arc<Gait>>,
    /// The same without such a profile.
    still: Option<Arc<Gait>>,
    /// Whether it stands on the ground below its target.
    is_raised: bool,
    /// Its health and its weapon.
    custom: Custom,
    /// How it appears.
    entering: Option<Entering>,
}

/// What a scene says that has a bot whose shots begin at a place that nobody knows.
const SILENT: &str = "Bots with the model HUMAN do not shoot, because the place of the weapon in their hands is not known.";

/// Plays a scenario. The files of its bots tell how those turn around at walls, floors and ceilings, when their
/// jetpacks are on, how they keep their distance, how they change their size, how they get health and how they shoot.
pub(crate) async fn play(
    scenario: &Scenario,
    (mut customs, rule): (Customs, Option<Rule>),
    (find_file, purpose): (FindFile<'_>, Purpose),
    show: Show<'_>,
) -> Scene {
    let mut unused = Report::default();
    let mut files = Files::new(find_file, &mut unused).with(purpose);
    let beat = scene::beat(&show, SIMULATION.play.beat);
    let owns = owns(scenario, rule, &mut files);
    let kinds = scenario.bots.value.kinds.iter();
    let kinds: Vec<_> = kinds.map(|kind| owns.get(name(kind)?)?.entering).collect();
    gates::place(&mut customs.gates, scenario, &kinds, &mut files);
    let map = files.load(&MAP, &[], &scenario.map.value);
    let player = files.load(&CHARACTER, &CHARACTER_RECORDS, &scenario.character.value);
    let version = player.number("GameVersion") as f32;
    let spares_player = version < AIMBEAST.play.blocks_reach as f32;
    customs.has_no_spawn = blocks(&map, "PSpawnPoints").next().is_none();
    customs.fields = fields::fields(&map, spares_player);
    customs.containers = containers::containers(&map, spares_player);
    customs.contained = containers::meshes(&map);
    customs.meshes = meshes(&map);
    customs.grounds = grounds::all(&map);
    let is_endless = scenario.infinite_time.value;
    customs.bots = bots(scenario, &owns);
    customs::arm(&mut customs.arms, &player, &mut files);
    customs.end.limit = (!is_endless).then(|| clock(scenario.time_limit.value));
    let manner = |bot: &Bot, pattern: Option<&Pattern>| Manner {
        beat,
        ..manner(&owns, bot, pattern)
    };
    let mut scene = scene::perform(scenario, &customs, show, manner).await;
    scene.time_limit = customs.end.limit;
    scene.camera = customs.camera;
    hide_pads(&mut scene, &map);
    hide_blocks(&mut scene);
    let casts = scene.bots.iter_mut().zip(&scenario.bots.value.kinds);
    for (cast, kind) in casts {
        let own = name(kind).and_then(|name| owns.get(name));
        cast.is_deadly |= own.is_some_and(|own| ends_run(kind, &own.acts));
    }
    let field = scenario.field_of_view.value;
    scene.fields = field.map(|range| [range.min, range.max].map(|it| it as f32));
    scene.unplayed.extend(grounds::unplayed(&map));
    let mut names = scenario.bots.value.kinds.iter().filter_map(name);
    let is_silent = names.any(|name| customs::is_silent(&files.load(&BOT, &BOT_RECORDS, name)));
    scene.unplayed.extend(is_silent.then(|| SILENT.to_owned()));
    scene
}

/// Tells whether a bot moves and one of its events ends the run at a hit or a touch.
fn ends_run(kind: &BotKind, acts: &[Act]) -> bool {
    let moves = kind.profile.as_ref().is_some_and(|bot| bot.value.moves());
    let is_end = |act: &Act| matches!(act.deed, Deed::Ask(Ask::End, _));
    let is_cue = |act: &Act| matches!(act.cue, Cue::Hit | Cue::Touch);
    moves && acts.iter().any(|act| is_cue(act) && is_end(act))
}

/// Says of the launch pads of a scene that nobody sees them, unless the map shows some of them (`Jump_Pad_Struct`).
fn hide_pads(scene: &mut Scene, map: &Profile) {
    let [place, shown, ..] = PAD_FIELDS;
    let pads = Thing::all(map, PADS.name, place);
    if pads.iter().any(|pad| pad.is_on(shown)) {
        return;
    }
    for thing in scene.zones.iter_mut().filter(|thing| thing.kind == "throw") {
        thing.kind = "pad";
    }
}

/// Says of the blocks of a scene that stop shots without being shown that nobody sees them (`Main_GI` 59088, `Container` 2303).
fn hide_blocks(scene: &mut Scene) {
    let changing = scene.blocks.iter_mut().flat_map(|block| &mut block.things);
    for thing in scene.solids.iter_mut().chain(changing) {
        if thing.kind == "glass" {
            thing.kind = "unseen";
        }
    }
}

/// Returns the health and the weapons of all bots, in their order.
fn bots(scenario: &Scenario, owns: &BTreeMap<String, Own>) -> Vec<Custom> {
    let bots = scenario.bots.value.kinds.iter();
    let own = |kind: &BotKind| owns.get(name(kind)?);
    bots.map(|kind| own(kind).map(|own| own.custom.clone()).unwrap_or_default())
        .collect()
}

/// Returns the name of the character of a kind of bot, which is that of its file.
fn name(kind: &BotKind) -> Option<&str> {
    Some(&kind.profile.as_ref()?.value.character.name)
}

/// Reads what only the files of the bots tell, by the names of their characters.
fn owns(scenario: &Scenario, rule: Option<Rule>, files: &mut Files) -> BTreeMap<String, Own> {
    let bots = scenario.bots.value.kinds.iter();
    let bots = bots.filter_map(|kind| Some(&kind.profile.as_ref()?.value));
    owns_of(bots, rule, files)
}

/// Reads the same for some bots.
pub(crate) fn owns_of<'a>(
    bots: impl IntoIterator<Item = &'a Bot>,
    rule: Option<Rule>,
    files: &mut Files,
) -> BTreeMap<String, Own> {
    let owns = bots.into_iter().map(|bot| {
        let name = bot.character.name.clone();
        let file = files.load(&BOT, &BOT_RECORDS, &name);
        (name, own(bot, &file, rule, files))
    });
    owns.collect()
}

/// Reads what only the file of a bot tells.
fn own(bot: &Bot, file: &Profile, rule: Option<Rule>, files: &mut Files) -> Own {
    let acts = acts(file);
    let has_wings = has_times(file) || only_turns(file);
    let wings = has_wings.then(|| Arc::new(wings::wings(file, &bot.character.hitbox)));
    let mut bound = acts.iter().filter(|act| act.cue != Cue::Never);
    let glides = bound.any(|act| matches!(act.deed, Deed::Glide(_))) && can_glide(file);
    let height = jet(file).filter(|_| !has_wings).map(Height::Lifted);
    Own {
        ranges: ranges(file),
        height,
        wings,
        bursts: bursts::bursts(file).map(Arc::new),
        growth: growth(file),
        acts,
        glider: ((glides || looks_for_blinks(file)) && !has_wings).then(|| glider(file)),
        hops: by_profile(bot, file, files, |way| match way {
            Way::Chosen(profile) => hops::hops(profile, file),
            Way::Recorded(profile) => Some(hops::recorded(profile, file)),
            Way::Still => None,
        }),
        legs: by_profile(bot, file, files, |way| match way {
            Way::Chosen(profile) => legs::legs(profile, file, &bot.character.hitbox).map(Arc::new),
            Way::Recorded(profile) => {
                legs::recorded(profile, file, &bot.character.hitbox).map(Arc::new)
            }
            Way::Still => None,
        }),
        gaits: by_profile(bot, file, files, |way| Some(Arc::new(gait(bot, file, way)))),
        still: Some(Arc::new(gait(bot, file, Way::Still))),
        is_raised: stands_below(file),
        custom: customs::custom(file, &bot.character.hitbox, files),
        entering: Some(Entering::read(file, &bot.character.hitbox, rule)),
    }
}

/// Returns how a bot moves with a pattern.
pub(crate) fn manner(
    owns: &BTreeMap<String, Own>,
    bot: &Bot,
    pattern: Option<&Pattern>,
) -> Manner<Looking> {
    let unknown = Own::default();
    let own = owns.get(&bot.character.name).unwrap_or(&unknown);
    let looks = pattern.is_some_and(|pattern| pattern.walls.is_some());
    let legs = pattern.and_then(|pattern| own.legs.get(&pattern.name).cloned());
    let gait = pattern.and_then(|pattern| own.gaits.get(&pattern.name));
    let rises = pattern.is_some_and(|pattern| pattern.upward.is_some());
    let usual = if rises { Height::Stopped } else { Height::Kept };
    Manner {
        turns: own
            .ranges
            .map(|range| Looking::new(if looks { range } else { 0.0 })),
        height: own.height.unwrap_or(usual),
        wings: own.wings.clone(),
        legs,
        bursts: own.bursts.clone(),
        beat: SIMULATION.play.beat,
        sweep: pattern.and_then(Sweep::of),
        growth: own.growth,
        acts: Arc::clone(&own.acts),
        glider: own.glider,
        hops: pattern.and_then(|pattern| own.hops.get(&pattern.name).copied()),
        is_raised: own.is_raised,
        gait: gait.or(own.still.as_ref()).cloned(),
    }
}

/// Reads what the events of a bot let it do.
fn acts(file: &Profile) -> Arc<[Act]> {
    let room = hops::room(file);
    acts::acts(file).map(|act| minding(act, room)).collect()
}

/// Returns an act of a bot that needs some room above it for a push.
fn minding(act: Act, room: f64) -> Act {
    match act.deed {
        Deed::Push { speed, in_air, .. } => Act {
            deed: Deed::Push {
                speed,
                in_air,
                room,
            },
            ..act
        },
        _ => act,
    }
}

/// Reads something about a bot with each of its movement profiles, which can be recorded ones.
fn by_profile<T>(
    bot: &Bot,
    file: &Profile,
    files: &mut Files,
    read: impl Fn(Way) -> Option<T>,
) -> BTreeMap<String, T> {
    let is_recorded = file
        .text("MovementProfilesType")
        .eq_ignore_ascii_case("TDS");
    let class = if is_recorded { &RECORDING } else { &MOVEMENT };
    let names = bot.patterns.iter().map(|pattern| &pattern.value.name);
    let all = names.filter_map(|name| {
        let profile = files.load(class, &MOVEMENT_RECORDS, name);
        let way = if is_recorded && !profile.is_plain() {
            Way::Recorded(&profile)
        } else {
            Way::Chosen(&profile)
        };
        Some((name.clone(), read(way)?))
    });
    all.collect()
}

/// Returns the curve of the game with a name, if it is one of the 13 that are not even (`Fly_TL_Linear__UpdateFunc` in `AB_M_BOT`).
/// Spaces in the name do not matter.
fn curve(name: &str, power: f64) -> Option<Curve> {
    let name = name.replace(' ', "");
    if name == "STEP" {
        return Some(Curve::Step);
    }
    let forms = [
        ("SINUSOIDAL", Form::Wave),
        ("EASE", Form::Power(power)),
        ("EXPO", Form::Growth),
        ("CIRCULAR", Form::Circle),
    ];
    forms.into_iter().find_map(|(start, form)| {
        let side = match name.strip_prefix(start)? {
            "IN" => Side::Start,
            "OUT" => Side::End,
            "INOUT" => Side::Both,
            _ => return None,
        };
        Some(Curve::Eased(form, side))
    })
}

/// Tells whether events let the target of a bot fly, which has no times of its own for that. The game only knows two flights there, whose names it takes in any letters. With another one,
/// nothing happens (`FlyUp/Down` 73905 to 74005 in `AB_M_BOT`).
fn can_glide(bot: &Profile) -> bool {
    !bot.is_exact() || bot.text("Fly System").eq_ignore_ascii_case("V1")
}

/// Tells whether a bot has a target that only events move, and looks for a floor and a ceiling for its blinks even without such an event (`CheckWallDistance` 52103 and 53296 in `AB_M_BOT`).
fn looks_for_blinks(bot: &Profile) -> bool {
    bot.flag("EnableBlink?") && bot.text("Fly System").eq_ignore_ascii_case("V1")
}

/// The curves of the game that are none of the 13 of its program, by the names that it takes in any letters (`OnRep_ForcingFlying?` 7300 to 7516 in `AB_M_BOT`).
const CURVES: [&str; 4] = ["", "LINEAR", "SMOOTH 1", "SMOOTH 2"];

/// Tells whether a time line begins for the ways of a target. That is so for all of these curves and for the 13 others, but only if their names have their spaces. For `STEP` and for all other
/// names, no time line begins, so nothing moves the target, and its way never ends (8144 to 8204).
fn begins(name: &str) -> bool {
    let is_even = |part: &str| ["IN", "OUT", "IN OUT"].contains(&part);
    let mut forms = ["SINUSOIDAL ", "EASE ", "EXPO ", "CIRCULAR "].into_iter();
    CURVES.contains(&name) || forms.any(|form| name.strip_prefix(form).is_some_and(is_even))
}

/// Tells whether a floor and a ceiling turn around the ways that events give to the target of a bot. They do not if the name of its flight is "V1" in a small letter, which still
/// lets it fly (`ForceNextFlyMovement` 74334 and `FlyUp/Down` 73905 in `AB_M_BOT`).
fn turns_around(bot: &Profile) -> bool {
    let system = bot.text("Fly System");
    system == "V1" || !system.eq_ignore_ascii_case("V1")
}

/// Reads how the target of a bot flies the ways that its events give it. Without any speed, a way never ends.
fn glider(bot: &Profile) -> Glider {
    let speed = bot.number("FlyMovementSpeed");
    let curves = &AIMBEAST.play.curves;
    let name = bot.text("FlyInterpType").to_ascii_uppercase();
    let ends = curves.get(name.as_str());
    let is_blind = wings::is_blind(bot);
    let stays = bot.is_exact() && !begins(&name);
    Glider {
        speed: (!bot.flag("FlyIndipendedSpeed?")).then_some(speed),
        shortest: bot.number("MinimumDistanceThreshold"),
        ends: ends.copied().unwrap_or(AIMBEAST.play.usual_curve),
        curve: if stays {
            Some(Curve::Unknown)
        } else {
            curve(&name, bot.number("FlyEaseBlendExp"))
        },
        is_whole: bot.flag("ForceFullMovement?"),
        ranges: heights(bot).map(|range| if is_blind { f64::NEG_INFINITY } else { range }),
        shares: [wings::share(bot).unwrap_or(f64::INFINITY); 2],
        turns: turns_around(bot),
    }
}

/// Reads how far a bot looks down and up.
fn heights(bot: &Profile) -> [f64; 2] {
    let [up, down] = HEIGHTS.map(|key| match bot.value(key) {
        Some(_) => bot.number(key),
        None => AIMBEAST.play.usual_height,
    });
    [down, up]
}

/// Tells whether a bot goes through three sizes. Its game does that for each type that it does not know (`InitSizeChange` in
/// `AB_M_BOT`).
fn is_sequence(bot: &Profile) -> bool {
    let kind = bot.text("SizeShiftingType");
    let others = ["HEALTH BASED", "SESSION TIME"];
    bot.flag("EnableSizeShifting?") && !others.iter().any(|it| kind.eq_ignore_ascii_case(it))
}

/// Reads how a bot goes through its three sizes, if it does, and what follows at the end of that (AB_M_BOT 87515 to 88218).
fn growth(bot: &Profile) -> Option<Growth> {
    let is = |key: &str, text: &str| bot.text(key).eq_ignore_ascii_case(text);
    let end = match () {
        () if is("SizeShiftEndTrigger", "LOOP") => End::Repeats,
        () if is("SizeShiftEndTrigger", "REVERSE") => End::Returns,
        () if is("SizeShiftEndTrigger", "DESTROY") => End::Asks(Ask::Vanish, 0.0),
        () if is("SizeShiftEndTrigger", "DEAL PLAYER DAMAGE") => {
            End::Asks(Ask::Hurt, bot.number("SizeShiftEndDamage"))
        }
        () if is("SizeShiftEndTrigger", "END SESSION") => End::Asks(Ask::End, 0.0),
        () => End::Stays,
    };
    let numbers =
        |part: &str| ["Initial", "Mid", "End"].map(|time| bot.number(&format!("{time}Size{part}")));
    is_sequence(bot).then(|| Growth {
        sizes: numbers("Multiplier"),
        times: numbers("Duration"),
        end,
    })
}

/// Reads the jetpack of a bot, if it uses one.
fn jet(bot: &Profile) -> Option<Jet> {
    let is_one = bot.text("Fly System").eq_ignore_ascii_case("JETPACK");
    let Rhythm {
        interval,
        duration,
        starts,
        stops,
    } = Rhythm::read(bot);
    let jumps = bot.flag("JetpackJumpBeforeActivation");
    is_one.then(|| Jet {
        interval,
        duration,
        starts,
        stops,
        force: bot.switched_range(
            "JetpackRandomizeForce",
            "JetpackForceMin",
            "JetpackForceMax",
        ),
        ramp: bot.number("JetpackTimeToFullForce"),
        speed: bot.number("JetpackMaxSpeed"),
        braking: Following {
            share: bot.number("JetpackFallingBrakingSpeedSpin"),
            close: 0.0,
        },
        clearances: ["JetpackMinFloorClearance", "JetpackMinCeilingClearance"]
            .map(|key| bot.number(key)),
        grounded: bot.flag("JetpackForceActivateWhenGrounded"),
        jump: jumps.then(|| Hop {
            speed: bot.number("JumpVelocity"),
            room: hops::room(bot),
            in_air: bot.flag("JetpackAllowJumpInAir"),
            delay: bot.range(
                "JetpackActivationDelayAfterJumpMin",
                "JetpackActivationDelayAfterJumpMax",
            ),
        }),
        control: bot
            .flag("JetpackOverrideAirControl")
            .then(|| bot.number("JetpackAirControl")),
    })
}

#[cfg(test)]
mod tests;
