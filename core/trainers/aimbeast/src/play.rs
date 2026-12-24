//! Plays the bots of a scenario by the rules of the game (docs/app.md).

use std::collections::BTreeMap;

use crate::file::files::Files;
use crate::file::files::Profile;
use crate::file::presets::BOT_RECORDS;
use crate::file::schema::BOT;
use crate::read::movement::sweep;
use crate::wall::write::HEIGHTS;
use crate::wall::write::Looking;
use crate::wall::write::ranges;
use crate::write::movement::Rhythm;
use contracts::model::Scenario;
use contracts::report::Report;
use contracts::scene::Scene;
use contracts::scene::Show;
use contracts::trainer::FindFile;
use physics::jet::Hop;
use physics::jet::Jet;
use simulation::scene as scene;
use simulation::zones::actor::Height;
use simulation::zones::actor::Looks;
use simulation::zones::actor::Manner;
use simulation::zones::growth::End;
use simulation::zones::growth::Growth;

/// How far a bot looks up and down that says nothing about it.
const USUAL_HEIGHT: f64 = 50.0;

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
            let looks = || looks(&file).map(Height::Turned);
            let height = if flies {
                looks()
            } else {
                jet(&file).map(Height::Lifted)
            };
            let patterns = bot.patterns.iter().map(|pattern| &pattern.value);
            let sweeps: BTreeMap<_, _> = patterns
                .filter(|pattern| pattern.forward.is_some() && pattern.distance.is_some())
                .filter_map(|it| Some((it.name.clone(), sweep(&file, &it.name, &mut files)?)))
                .collect();
            (name, (ranges(&file), height, sweeps, growth(&file)))
        })
        .collect();
    let unknown = Default::default();
    scene::perform(scenario, show, |bot, pattern| {
        let (ranges, height, sweeps, growth) = own.get(&bot.character.name).unwrap_or(&unknown);
        let looks = pattern.is_some_and(|pattern| pattern.walls.is_some());
        let rises = pattern.is_some_and(|pattern| pattern.upward.is_some());
        let usual = if rises { Height::Stopped } else { Height::Kept };
        Manner {
            turns: ranges.map(|range| Looking::new(if looks { range } else { 0.0 })),
            height: height.unwrap_or(usual),
            sweep: pattern.and_then(|pattern| sweeps.get(&pattern.name).copied()),
            growth: *growth,
        }
    })
    .await
}

/// Reads how a bot turns around at floors and ceilings, if it flies up and down by its own times.
fn looks(bot: &Profile) -> Option<Looks> {
    let flies = bot.text("Fly System").eq_ignore_ascii_case("V2 (LMP)");
    let is_blind = bot.flag("DisableWallDetection?");
    let range = |key: &str| match bot.value(key) {
        _ if is_blind => 0.0,
        Some(_) => bot.number(key),
        None => USUAL_HEIGHT,
    };
    let [up, down] = HEIGHTS.map(range);
    flies.then(|| Looks {
        ranges: [down, up],
        braking: ["FlyDownDeceleration", "FlyUpDeceleration"].map(|key| bot.number(key)),
    })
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
