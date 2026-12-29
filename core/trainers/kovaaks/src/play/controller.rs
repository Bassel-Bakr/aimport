//! Reads how the controller of a bot leads it: its movement, its recordings and its aim (0x141032c70, 0x1410326b0, 0x1411af040 and
//! 0x1411a6180, docs/porting-followup.md, C-107 and C-108).

use super::plain::{find as profile_of, number, section};
use super::poses::dancer::notice;
use super::weapons;
use crate::file::kinds::{AIM, DODGE};
use crate::file::profiles::Profiles;
use crate::file::recordings::{Recording, Step};
use constants::Numbers;
use geometry::space::Point;
use simulation::arena::Rules;
use simulation::arena::aim::{Aiming, Sight, Style};
use simulation::arena::arms::Changing;
use simulation::arena::habits::Shared;
use simulation::arena::help::Helping;
use simulation::arena::role::Brain;
use simulation::arena::targets::Choosing;
use simulation::zones::pilot::habits::{Habit, Order, Repertoire};
use simulation::zones::pilot::track::{Frame, Key, Plan, Track};
use simulation::zones::pilot::{Nature, Steering};
use std::sync::Arc;
use support::settings::Settings;

/// The rules by which bots press their keys (docs/logic.md).
static PILOT: Numbers<Steering> = Numbers::new("kovaaks/pilot");

/// The rules by which they aim (docs/logic.md).
static SIGHT: Numbers<Aiming> = Numbers::new("kovaaks/aim");

/// The rules by which they choose their targets (docs/logic.md).
static TARGETS: Numbers<Choosing> = Numbers::new("kovaaks/targets");

/// The rules by which bots change them (docs/logic.md).
static CHANGE: Numbers<Changing> = Numbers::new("kovaaks/change");

/// How their weapons help a player.
static HELP: Numbers<Helping> = Numbers::new("kovaaks/help");

/// The choices of `TargetStrafeOverride`. An unknown one counts as the first, as for all that follow.
const OVERRIDES: [&str; 4] = ["Ignore", "Mimic", "Oppose", "TargetShootingSoon"];

/// The choices of `WaypointLogic`.
const LOGICS: [&str; 4] = [
    "Ignore",
    "FollowUntilCombat",
    "FollowAimAtTarget",
    "FollowAimAtWaypoint",
];

/// The choices of `LOSReactType`.
const REACTIONS: [&str; 3] = ["None", "ReturnToSpawn", "HaltMovement"];

/// The choices of `AimingStyle`.
const STYLES: [(&str, Style); 3] = [
    ("Original", Style::Original),
    ("Sniper", Style::Sniper),
    ("Simple", Style::Simple),
];

/// The choices of `InitialRightMovementState`. An unknown one is none of them, as for all that follow.
const FIRST_ASIDE: [&str; 3] = ["Right", "Left", "Random"];

/// The choices of `InitialForwardMovementState`.
const FIRST_AHEAD: [&str; 3] = ["Forward", "Back", "Random"];

/// The choices of the two settings for when these begin anew.
const RESETS: [&str; 3] = ["InitialSpawn", "EverySpawn", "SwapDodgeProfile"];

/// The mode of a recording that sets places.
const PLACES: &str = "AbsolutePosition";

/// The names in the rules of the numbers of a movement profile.
const NUMBERS: [(&str, &str); 48] = [
    ("far", "MaxTargetDistance"),
    ("near", "MinTargetDistance"),
    ("aside.min", "MinLRTimeChange"),
    ("aside.max", "MaxLRTimeChange"),
    ("aside.left", "LeftStrafeTimeMult"),
    ("aside.right", "RightStrafeTimeMult"),
    ("ahead.min", "MinFBTimeChange"),
    ("ahead.max", "MaxFBTimeChange"),
    ("ahead.on", "ForwardTimeMult"),
    ("ahead.back", "BackTimeMult"),
    ("rest.min", "StrafeSwapMinPause"),
    ("rest.max", "StrafeSwapMaxPause"),
    ("mirror.min", "TargetStrafeMinDelay"),
    ("mirror.max", "TargetStrafeMaxDelay"),
    ("time.min", "MinProfileChangeTime"),
    ("time.max", "MaxProfileChangeTime"),
    ("jump.chance", "JumpFrequency"),
    ("jump.min", "MinJumpTime"),
    ("jump.max", "MaxJumpTime"),
    ("crouch.ground", "CrouchOnGroundFrequency"),
    ("crouch.air", "CrouchInAirFrequency"),
    ("crouch.min", "MinCrouchTime"),
    ("crouch.max", "MaxCrouchTime"),
    ("upright.min", "ToggleUpDownMinTime"),
    ("upright.max", "ToggleUpDownMaxTime"),
    ("pause.min", "UpDownSwapPauseMinTime"),
    ("pause.max", "UpDownSwapPauseMaxTime"),
    ("wall.part", "BlockedMovementPercent"),
    ("wall.min", "BlockedMovementReactionMin"),
    ("wall.max", "BlockedMovementReactionMax"),
    ("hit.ignored", "DamageReactionChanceToIgnore"),
    ("hit.min", "DamageReactionMinimumDelay"),
    ("hit.max", "DamageReactionMaximumDelay"),
    ("hit.pause", "DamageReactionCooldown"),
    ("hit.least", "DamageReactionThreshold"),
    ("hit.memory", "DamageReactionResetTimer"),
    ("turn.rate", "WaypointTurnRate"),
    ("shot.min", "MinTimeBeforeShot"),
    ("shot.max", "MaxTimeBeforeShot"),
    ("shot.ignored", "IgnoreShotChance"),
    ("sight.min", "LOSReactInitMin"),
    ("sight.max", "LOSReactInitMax"),
    ("sight.ignored", "LOSReactChanceIgnore"),
    ("sight.pause", "LOSReactCooldownTime"),
    ("sight.time.min", "LOSReactDurationMin"),
    ("sight.time.max", "LOSReactDurationMax"),
    ("sight.kill.min", "LOSReactKillBotTimerMin"),
    ("sight.kill.max", "LOSReactKillBotTimerMax"),
];

/// The names in the rules of what is on or off in a movement profile.
const FLAGS: [(&str, &str); 8] = [
    ("toggles.aside", "ToggleLeftRight"),
    ("toggles.ahead", "ToggleForwardBack"),
    ("alternates", "AlterateJumpCrouchInput"),
    ("wall.counters", "CounterStrafeOnCollision"),
    ("hit.turns", "DamageReactionChangesDirection"),
    ("hit.turns_ahead", "DamageReactionChangesFB"),
    ("hit.next", "DamageReactionTriggersProfileChange"),
    ("sight.kills", "LOSReactKillBot"),
];

/// The names in the rules of the numbers of an aim profile.
const AIMS: [(&str, &str); 27] = [
    ("react.min", "MinReactionTime"),
    ("react.max", "MaxReactionTime"),
    ("correct.min", "MinSelfMovementCorrectionTime"),
    ("correct.max", "MaxSelfMovementCorrectionTime"),
    ("flick.from", "FlickFov"),
    ("flick.speed", "FlickSpeed"),
    ("flick.error", "FlickError"),
    ("track.speed", "TrackSpeed"),
    ("track.error", "TrackError"),
    ("pad.most", "MaxTurnAngleFromPadCenter"),
    ("lift.min", "MinReCenterTime"),
    ("lift.max", "MaxReCenterTime"),
    ("pad.best", "OptimalAimFov"),
    ("pad.penalty", "OuterAimPenalty"),
    ("error.most", "MaxError"),
    ("shoot.within", "ShootFov"),
    ("rise", "VerticalAimOffset"),
    ("spread.first", "MaxTolerableSpread"),
    ("spread.last", "MinTolerableSpread"),
    ("spread.distance", "TolerableSpreadDist"),
    ("spread.factor", "MaxSpreadDistFactor"),
    ("scan.speed", "ScanSpeedMultiplier"),
    ("scan.pitch", "MaxSeekPitch"),
    ("scan.yaw", "MaxSeekYaw"),
    ("turn.speed", "AimingSpeed"),
    ("delay.min", "MinShootDelay"),
    ("delay.max", "MaxShootDelay"),
];

/// Reads the rules.
pub(crate) fn load() {
    PILOT.load();
    SIGHT.load();
    TARGETS.load();
    CHANGE.load();
    HELP.load();
}

/// Returns the rules of the game.
pub(crate) fn rules() -> Rules {
    Rules {
        steering: &PILOT,
        aiming: &SIGHT,
        choosing: &TARGETS,
        arming: &weapons::ARMS,
        changing: &CHANGE,
        helping: &HELP,
        noticing: notice,
    }
}

/// The names of the movement profiles of all bots that share a controller, each of which is there once.
#[derive(Debug, Default)]
pub(crate) struct Marks(Vec<String>);

impl Marks {
    /// Returns the number of a name, with no regard to case.
    fn of(&mut self, name: &str) -> usize {
        let found = self.0.iter().position(|it| it.eq_ignore_ascii_case(name));
        found.unwrap_or_else(|| {
            self.0.push(name.to_owned());
            self.0.len() - 1
        })
    }

    /// Returns how many there are.
    pub(crate) fn count(&self) -> usize {
        self.0.len()
    }
}

/// Returns 1 if something is so, and else 0.
pub(super) fn is(value: bool) -> f64 {
    f64::from(u8::from(value))
}

/// Returns the number of a choice, if it is known.
fn find(choices: &[&str], text: &str) -> Option<f64> {
    let found = choices.iter().position(|it| it.eq_ignore_ascii_case(text));
    found.map(|index| index as f64)
}

/// Returns the number of a choice, where an unknown one counts as the first.
pub(super) fn known(choices: &[&str], text: &str) -> f64 {
    find(choices, text).unwrap_or_default()
}

/// Returns the number of a choice, where an unknown one is none of them (0x14175b7e0).
fn exact(choices: &[&str], text: &str) -> f64 {
    find(choices, text).unwrap_or(-1.0)
}

/// Returns settings with their places in the rules for keys.
fn placed(settings: impl IntoIterator<Item = (&'static str, f64)>) -> Vec<(usize, f64)> {
    let settings = settings.into_iter().map(|(name, value)| {
        let place = PILOT
            .place(name)
            .expect("a test finds all names in the rules");
        (place, value)
    });
    settings.collect()
}

/// Reads a moment of a recording.
fn frame(step: &Step) -> Frame {
    let [crouched, jumped] = step.presses;
    let point = |axes: [f32; 3]| Point::from(axes.map(f64::from));
    Frame {
        time: step.time.into(),
        ways: [step.forward.into(), step.right.into()],
        keys: [(step.crouches, crouched), (step.jumps, jumped)]
            .map(|(is_held, presses)| Key { is_held, presses }),
        grips: step
            .grips
            .map(|(is_held, presses)| Key { is_held, presses }),
        place: point(step.place),
        view: step.view.map(f64::from),
        speed: point(step.speed),
        mode: step.mode,
    }
}

/// Returns the recording that a profile names, if it is there, with what it does.
fn track(profile: &Settings, name: &str, recordings: &[Recording]) -> Option<Arc<Track>> {
    let found = recordings
        .iter()
        .find(|it| it.name.eq_ignore_ascii_case(name))?;
    let option = |key| profile.flag(key);
    let mode = profile.text("PlaybackOptions.PlaybackMode");
    Some(Arc::new(Track {
        frames: found.steps.iter().map(frame).collect(),
        plan: Plan {
            places: mode.eq_ignore_ascii_case(PLACES),
            turns: option("PlaybackOptions.OverrideRotation"),
            moves: option("PlaybackOptions.OverrideMovement"),
            fights: option("PlaybackOptions.OverrideWeapons"),
            casts: option("PlaybackOptions.OverrideAbilities"),
            loops: option("PlaybackOptions.LoopUponCompletion"),
            breaks: option("PlaybackOptions.BreakToInputMode"),
        },
    }))
}

/// Returns the recording that begins each time that a character appears, if it has one.
pub(crate) fn first(body: &Settings, recordings: &[Recording]) -> Option<Arc<Track>> {
    track(body, body.text("PlaybackOnSpawn"), recordings)
}

/// Reads a movement profile with a name.
fn habit(profile: &Settings, name: &str, marks: &mut Marks, recordings: &[Recording]) -> Habit {
    let mode = known(&OVERRIDES, profile.text("TargetStrafeOverride"));
    let choices = [
        ("mode", mode),
        ("logic", known(&LOGICS, profile.text("WaypointLogic"))),
        (
            "sight.type",
            known(&REACTIONS, profile.text("LOSReactType")),
        ),
        (
            "first.aside",
            exact(&FIRST_ASIDE, profile.text("InitialRightMovementState")),
        ),
        (
            "first.ahead",
            exact(&FIRST_AHEAD, profile.text("InitialForwardMovementState")),
        ),
        (
            "first.aside.when",
            exact(&RESETS, profile.text("InitialLeftRightStrafeResetBehavior")),
        ),
        (
            "first.ahead.when",
            exact(
                &RESETS,
                profile.text("InitialForwardBackStrafeResetBehavior"),
            ),
        ),
    ];
    let numbers = NUMBERS.map(|(name, key)| (name, profile.signed(key)));
    let flags = FLAGS.map(|(name, key)| (name, is(profile.flag(key))));
    let recording = profile.text("PlaybackProfile");
    Habit {
        mark: marks.of(name),
        is_named: !name.is_empty(),
        settings: placed(choices.into_iter().chain(numbers).chain(flags)),
        rest: profile.signed("CooldownTime"),
        answers: mode == 1.0 || mode == 2.0,
        names_track: !recording.is_empty(),
        track: track(profile, recording, recordings),
    }
}

/// Returns the parts of a list. Empty parts keep their place, but an empty list has none.
pub(crate) fn parts(list: &str) -> impl Iterator<Item = &str> {
    let has_some = !list.is_empty();
    list.split(';').filter(move |_| has_some)
}

/// Returns the numbers of a list, where a part that is none counts as 0.
pub(crate) fn numbers(list: &str) -> Vec<f64> {
    parts(list).map(number).collect()
}

/// Reads all that a bot can do. Nothing comes back if the scenario does not have a profile that it names, because the game removes the
/// bot then (0x141034ee0).
fn repertoire(
    profiles: &Profiles,
    bot: &Settings,
    marks: &mut Marks,
    recordings: &[Recording],
) -> Option<Repertoire> {
    let dodges = !bot.flag("NoDodging");
    let mut habits = Vec::new();
    for name in parts(bot.text("DodgeProfileNames")) {
        let profile = profile_of(profiles, &DODGE, name).filter(|_| !name.is_empty());
        if profile.is_none() && !name.is_empty() && dodges {
            return None;
        }
        let profile = profile.unwrap_or_else(|| DODGE.plain(None));
        habits.push(habit(&profile, name, marks, recordings));
    }
    Some(Repertoire {
        habits,
        plain: habit(&DODGE.plain(None), "", marks, recordings),
        weights: numbers(bot.text("DodgeProfileWeights")),
        order: if !bot.flag("RandomizeDodgeProfiles") {
            Order::InTurn
        } else if bot.flag("RepeatDodgeProfileEntries") {
            Order::WithRepeats
        } else {
            Order::ByChance
        },
    })
}

/// Returns the first aim profile of a bot, or the usual one if it has none or does not aim. Nothing comes back if the scenario does not have
/// it, because the game removes the bot then.
fn aim(profiles: &Profiles, bot: &Settings, is_simple: bool) -> Option<Sight> {
    let name = parts(bot.text("AimingProfileNames"))
        .next()
        .unwrap_or_default();
    if name.is_empty() || bot.flag("NoAiming") {
        return Some(plain_sight());
    }
    shared(profiles, name, is_simple)
}

/// Returns how a bot aims if it has no profile for that.
pub(super) fn plain_sight() -> Sight {
    sight(&AIM.plain(None))
}

/// Returns how a bot aims by each of its profiles, which are those of its weapons in the same places. One without a name is the usual
/// one. Nothing comes back if the scenario does not have one of them, because the game removes the bot then (0x141031fb0).
pub(super) fn aims(profiles: &Profiles, [bot, body]: [&Settings; 2]) -> Option<Vec<Arc<Sight>>> {
    if bot.flag("NoAiming") {
        return Some(Vec::new());
    }
    let is_simple = may_be_simple(bot, body);
    let sights = parts(bot.text("AimingProfileNames")).map(|name| {
        Some(Arc::new(if name.is_empty() {
            plain_sight()
        } else {
            shared(profiles, name, is_simple)?
        }))
    });
    sights.collect()
}

/// Tells whether the game lets a bot aim in its simple way, because it neither fights nor moves. It takes a bot for one that fights if one
/// of the places for its weapons is empty (0x1411672d0).
fn may_be_simple(bot: &Settings, body: &Settings) -> bool {
    let has = |key| body.signed(key) != 0.0;
    let speeds_up = has("Acceleration")
        || body
            .get("CrouchingAcceleration")
            .is_some_and(|it| numbers(it) != [0.0]);
    let moves = has("MaxSpeed") && speeds_up && (has("StrafeSpeedMult") || has("BackSpeedMult"));
    let shoots = bot.flag("UseWeapons") && weapons::names(body).contains(&"");
    let has_skills = parts(body.text("AbilityProfileNames")).any(|name| !name.is_empty());
    !(shoots || moves || has_skills)
}

/// Reads an aim profile of a scenario, which the bot that loads it makes simple or not. Its number is that of its section.
fn shared(profiles: &Profiles, name: &str, is_changed: bool) -> Option<Sight> {
    let found = section(profiles, &AIM, name)?;
    let usual = sight(&AIM.plain(Some(found)));
    let simple = Arc::new(Sight {
        style: Style::Simple,
        ..usual.clone()
    });
    let profile = profiles
        .sections
        .iter()
        .position(|section| std::ptr::eq(section, found))?;
    Some(Sight {
        shared: Some(Shared {
            profile,
            is_changed,
            simple,
        }),
        ..usual
    })
}

/// Reads an aim profile.
fn sight(profile: &Settings) -> Sight {
    let text = profile.text("AimingStyle");
    let style = STYLES
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(text));
    let settings = AIMS.map(|(name, key)| {
        let place = SIGHT
            .place(name)
            .expect("a test finds all names in the rules");
        (place, profile.signed(key))
    });
    Sight {
        style: style.map_or(Style::Original, |(_, style)| *style),
        settings: settings.to_vec(),
        shared: None,
    }
}

/// Reads the controller of a bot with its character. Nothing comes back if the game removes the bot because something of it is missing.
pub(crate) fn brain(
    profiles: &Profiles,
    [bot, body]: [&Settings; 2],
    marks: &mut Marks,
    recordings: &[Recording],
) -> Option<Brain> {
    let repertoire = repertoire(profiles, bot, marks, recordings)?;
    let sight = aim(profiles, bot, may_be_simple(bot, body))?;
    let flag = |key| is(bot.flag(key));
    let settings = [
        ("still", flag("StandStillUntilHurt")),
        ("no_dodging", flag("NoDodging")),
        ("no_aiming", flag("NoAiming")),
        ("renews", flag("RestartDodgeProfileTimerOnRespawn")),
        ("bot.time.min", bot.signed("DodgeProfileMinChangeTime")),
        ("bot.time.max", bot.signed("DodgeProfileMaxChangeTime")),
    ];
    Some(Brain {
        nature: Arc::new(Nature {
            settings: placed(settings),
            dodges: !bot.flag("NoDodging"),
            repertoire: Arc::new(repertoire),
            first: first(body, recordings),
        }),
        sight: Arc::new(sight),
        is_aimless: bot.flag("NoAiming"),
        sees_through: bot.flag("SeeThroughWalls"),
        is_untargetable: bot.flag("Untargetable"),
    })
}
