//! Plays the bots of a scenario by the rules of the game (docs/app.md).

pub(crate) mod bursts;
pub(crate) mod legs;
pub(crate) mod trails;

use crate::AIMBEAST;
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::common::events::acts::{act, has_times};
use crate::common::lifts::Rhythm;
use crate::common::looks::HEIGHTS;
use crate::file::files::{Files, Profile};
use crate::file::presets::{BOT_RECORDS, MOVEMENT_RECORDS};
use crate::file::schema::{BOT, MOVEMENT};
use crate::flight::wings;
use crate::jump::hops;
use crate::read::movement::started;
use crate::spawn::heights::stands_below;
use crate::wall::looking::Looking;
use crate::wall::read::ranges;
use contracts::report::Report;
use contracts::scenario::Scenario;
use contracts::scenario::profiles::{Bot, Pattern};
use contracts::scene::{Scene, Show};
use contracts::trainer::FindFile;
use physics::distances::crossing::Sweep;
use physics::jet::{Hop, Jet};
use simulation::scene;
use simulation::zones::actor::{Height, Manner};
use simulation::zones::acts::{Act, Deed};
use simulation::zones::bursts::Bursts;
use simulation::zones::glide::Glider;
use simulation::zones::growth::{End, Growth};
use simulation::zones::hops::Hops;
use simulation::zones::legs::Legs;
use simulation::zones::wings::Wings;

/// What only the file of a bot tells about it.
#[derive(Default)]
struct Own {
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
    /// Whether it stands on the ground below its target.
    is_raised: bool,
}

/// Plays a scenario. The files of its bots tell how those turn around at walls, floors and ceilings, when their
/// jetpacks are on, how they keep their distance, and how they change their size.
pub(crate) async fn play(scenario: &Scenario, find_file: FindFile<'_>, show: Show<'_>) -> Scene {
    let owns = owns(scenario, find_file);
    scene::perform(scenario, show, |bot, pattern| manner(&owns, bot, pattern)).await
}

/// Reads what only the files of the bots tell, by the names of their characters.
fn owns(scenario: &Scenario, find_file: FindFile) -> BTreeMap<String, Own> {
    let mut unused = Report::default();
    let mut files = Files::new(find_file, &mut unused);
    let bots = scenario.bots.value.kinds.iter();
    let bots = bots.filter_map(|kind| Some(&kind.profile.as_ref()?.value));
    let owns = bots.map(|bot| {
        let name = bot.character.name.clone();
        let file = files.load(&BOT, &BOT_RECORDS, &name);
        (name, own(bot, &file, &mut files))
    });
    owns.collect()
}

/// Reads what only the file of a bot tells.
fn own(bot: &Bot, file: &Profile, files: &mut Files) -> Own {
    let flies = bot.character.movement.flight.is_some();
    let acts = acts(file, bot);
    let has_wings = flies && has_times(file);
    let wings = has_wings.then(|| Arc::new(wings::wings(file, &bot.character.hitbox)));
    let glides = acts.iter().any(|act| matches!(act.deed, Deed::Glide(_)));
    let height = jet(file).filter(|_| !has_wings).map(Height::Lifted);
    Own {
        ranges: ranges(file),
        height,
        wings,
        bursts: bursts::bursts(file, &bot.character.hitbox).map(Arc::new),
        growth: growth(file),
        acts,
        glider: (glides && !has_wings).then(|| glider(file)),
        hops: by_profile(bot, file, files, |profile| hops::hops(profile, file)),
        legs: by_profile(bot, file, files, |profile| {
            legs::legs(profile, file, &bot.character.hitbox).map(Arc::new)
        }),
        is_raised: stands_below(file),
    }
}

/// Returns how a bot moves with a pattern.
fn manner(owns: &BTreeMap<String, Own>, bot: &Bot, pattern: Option<&Pattern>) -> Manner<Looking> {
    let unknown = Own::default();
    let own = owns.get(&bot.character.name).unwrap_or(&unknown);
    let looks = pattern.is_some_and(|pattern| pattern.walls.is_some());
    let legs = pattern.and_then(|pattern| own.legs.get(&pattern.name).cloned());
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
        sweep: pattern.and_then(Sweep::of),
        growth: own.growth,
        acts: Arc::clone(&own.acts),
        glider: own.glider,
        hops: pattern.and_then(|pattern| own.hops.get(&pattern.name).copied()),
        is_raised: own.is_raised,
    }
}

/// Reads what the events of a bot let it do.
fn acts(file: &Profile, bot: &Bot) -> Arc<[Act]> {
    let events = started(file, bot.character.movement.speed).events;
    let room = hops::room(file);
    let acts = events.iter().filter_map(act);
    acts.map(|act| minding(act, room)).collect()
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

/// Reads something about a bot with each of its movement profiles. One with recorded movement has none of them.
fn by_profile<T>(
    bot: &Bot,
    file: &Profile,
    files: &mut Files,
    read: impl Fn(&Profile) -> Option<T>,
) -> BTreeMap<String, T> {
    if file
        .text("MovementProfilesType")
        .eq_ignore_ascii_case("TDS")
    {
        return BTreeMap::new();
    }
    let names = bot.patterns.iter().map(|pattern| &pattern.value.name);
    let all = names.filter_map(|name| {
        let profile = files.load(&MOVEMENT, &MOVEMENT_RECORDS, name);
        Some((name.clone(), read(&profile)?))
    });
    all.collect()
}

/// Reads how the target of a bot flies the ways that its events give it.
fn glider(bot: &Profile) -> Glider {
    let speed = bot.number("FlyMovementSpeed");
    let curves = &AIMBEAST.play.curves;
    let curve = curves.get(bot.text("FlyInterpType").to_ascii_uppercase().as_str());
    let is_blind = bot.flag("DisableWallDetection?");
    Glider {
        speed: (!bot.flag("FlyIndipendedSpeed?")).then_some(speed),
        shortest: bot.number("MinimumDistanceThreshold"),
        ends: curve.copied().unwrap_or(AIMBEAST.play.usual_curve),
        is_whole: bot.flag("ForceFullMovement?"),
        ranges: heights(bot).map(|range| if is_blind { f64::NEG_INFINITY } else { range }),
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

/// Reads how a bot goes through its three sizes, if it does.
fn growth(bot: &Profile) -> Option<Growth> {
    let is = |key: &str, text: &str| bot.text(key).eq_ignore_ascii_case(text);
    let end = match () {
        () if is("SizeShiftEndTrigger", "LOOP") => End::Repeats,
        () if is("SizeShiftEndTrigger", "REVERSE") => End::Returns,
        () => End::Stays,
    };
    let numbers =
        |part: &str| ["Initial", "Mid", "End"].map(|time| bot.number(&format!("{time}Size{part}")));
    (bot.flag("EnableSizeShifting?") && is("SizeShiftingType", "SEQUENCE")).then(|| Growth {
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
        braking: bot.number("JetpackFallingBrakingSpeedSpin"),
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
    })
}
