//! Plays the bots of a scenario by the rules of the game (docs/app.md).

use crate::AIMBEAST;
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::common::events::acts::{act, has_times};
use crate::common::lifts::Rhythm;
use crate::common::looks::HEIGHTS;
use crate::file::files::{Files, Profile};
use crate::file::presets::{BOT_RECORDS, MOVEMENT_RECORDS};
use crate::file::schema::{BOT, MOVEMENT};
use crate::jump::hops;
use crate::read::movement::started;
use crate::spawn::heights::stands_below;
use crate::wall::looking::Looking;
use crate::wall::read::ranges;
use contracts::report::Report;
use contracts::scenario::Scenario;
use contracts::scenario::profiles::{Bot, Shape};
use contracts::scene::{Scene, Show};
use contracts::trainer::FindFile;
use physics::distances::crossing::Sweep;
use physics::jet::{Hop, Jet};
use simulation::scene;
use simulation::zones::actor::{Height, Looks, Manner};
use simulation::zones::acts::{Act, Deed};
use simulation::zones::glide::Glider;
use simulation::zones::growth::{End, Growth};
use simulation::zones::hops::Hops;

/// What only the file of a bot tells about it.
#[derive(Default)]
struct Own {
    /// How close a wall has to be until it turns away from it: at its sides, and ahead and back.
    ranges: [f64; 2],
    /// How its height changes, if it says so.
    height: Option<Height>,
    /// How it changes its size by itself, if it does.
    growth: Option<Growth>,
    /// What its events let it do.
    acts: Arc<[Act]>,
    /// How its target flies the ways that these give it.
    glider: Option<Glider>,
    /// How it tries to jump with each of its movement profiles.
    hops: BTreeMap<String, Hops>,
    /// Whether it stands on the ground below its target.
    is_raised: bool,
}

/// Plays a scenario. The files of its bots tell how those turn around at walls, floors and ceilings, when their
/// jetpacks are on, how they keep their distance, and how they change their size.
pub(crate) async fn play(scenario: &Scenario, find_file: FindFile<'_>, show: Show<'_>) -> Scene {
    let mut unused = Report::default();
    let mut files = Files::new(find_file, &mut unused);
    let bots = scenario.bots.value.kinds.iter();
    let bots = bots.filter_map(|kind| Some(&kind.profile.as_ref()?.value));
    let own: BTreeMap<_, _> = bots
        .map(|bot| {
            let name = bot.character.name.clone();
            let file = files.load(&BOT, &BOT_RECORDS, &name);
            let flies = bot.character.movement.flight.is_some();
            let acts = acts(&file, bot.character.movement.speed);
            let glides = acts.iter().any(|act| matches!(act.deed, Deed::Glide(_)));
            let height = if flies && has_times(&file) {
                Some(Height::Turned(looks(&file)))
            } else {
                jet(&file).map(Height::Lifted)
            };
            let own = Own {
                ranges: ranges(&file),
                height,
                growth: growth(&file),
                acts,
                glider: glides.then(|| glider(&file)),
                hops: hops(bot, &file, &mut files),
                is_raised: stands_below(&file),
            };
            (name, own)
        })
        .collect();
    let unknown = Own::default();
    scene::perform(scenario, show, |bot, pattern| {
        let own = own.get(&bot.character.name).unwrap_or(&unknown);
        let looks = pattern.is_some_and(|pattern| pattern.walls.is_some());
        let rises = pattern.is_some_and(|pattern| pattern.upward.is_some());
        let usual = if rises { Height::Stopped } else { Height::Kept };
        Manner {
            turns: own
                .ranges
                .map(|range| Looking::new(if looks { range } else { 0.0 })),
            height: own.height.unwrap_or(usual),
            sweep: pattern.and_then(Sweep::of),
            growth: own.growth,
            acts: Arc::clone(&own.acts),
            glider: own.glider,
            hops: pattern.and_then(|pattern| own.hops.get(&pattern.name).copied()),
            is_raised: own.is_raised,
        }
    })
    .await
}

/// Reads what the events of a bot with a speed let it do.
fn acts(bot: &Profile, speed: f64) -> Arc<[Act]> {
    let events = started(bot, speed).events;
    events.iter().filter_map(|event| act(event, bot)).collect()
}

/// Reads how a bot tries to jump with each of its movement profiles. One with recorded movement does not.
fn hops(bot: &Bot, file: &Profile, files: &mut Files) -> BTreeMap<String, Hops> {
    if file
        .text("MovementProfilesType")
        .eq_ignore_ascii_case("TDS")
    {
        return BTreeMap::new();
    }
    let hitbox = &bot.character.hitbox;
    let is_ball = hitbox.shape == Shape::Sphere;
    let top = if is_ball { hitbox.radius } else { 0.0 };
    let names = bot.patterns.iter().map(|pattern| &pattern.value.name);
    let mut read = |name: &String| {
        let profile = files.load(&MOVEMENT, &MOVEMENT_RECORDS, name);
        Some((name.clone(), hops::hops(&profile, file, top)?))
    };
    names.filter_map(&mut read).collect()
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

/// Reads how a bot turns around at floors and ceilings that flies up and down by its own times.
fn looks(bot: &Profile) -> Looks {
    let is_blind = bot.flag("DisableWallDetection?");
    Looks {
        ranges: heights(bot).map(|range| if is_blind { 0.0 } else { range }),
        braking: ["FlyDownDeceleration", "FlyUpDeceleration"].map(|key| bot.number(key)),
    }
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
    let jumps = ["JetpackJumpBeforeActivation", "JetpackAllowJumpInAir"]
        .iter()
        .all(|key| bot.flag(key));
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
        jump: jumps.then(|| Hop {
            speed: bot.number("JumpVelocity"),
            room: bot.number("MinJumpCeilingClearance"),
        }),
    })
}
