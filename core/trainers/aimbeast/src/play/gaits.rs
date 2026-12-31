//! Reads how a bot walks to places beside it, and how it stops, crouches and jumps by looping timers, for a scenario that is played
//! (docs/app.md).

use crate::AIMBEAST;
use crate::body;
use crate::common::profiles::PROFILES;
use crate::crouch;
use crate::file::files::Profile;
use crate::jump::hops;
use crate::movement::read::factors;
use crate::movement::recordings;
use constants::Numbers;
use contracts::scenario::profiles::Bot;
use geometry::maths::Maths;
use physics::easing::Following;
use simulation::zones::gait::{FallBrake, Gait, Leader, Leftover, Markers, Profiles, Shrinking};
use simulation::zones::tries::Trying;

/// The rules by which bots stop, crouch and jump by looping timers (docs/logic.md).
static TRIES: Numbers<Trying> = Numbers::new("aimbeast/tries");

/// Reads the rules.
pub(crate) fn load() {
    TRIES.load();
}

/// What a bot does with a movement profile.
#[derive(Clone, Copy)]
pub(crate) enum Way<'a> {
    /// It chooses its directions by itself.
    Chosen(&'a Profile),
    /// It repeats what a person did.
    Recorded(&'a Profile),
    /// It has no profile.
    Still,
}

/// Returns how a bot moves with a movement profile, which does nothing for one without movement (`LoadMovementProfile`, `InitLMP` and `InitTDS` in `AB_M_BOT`).
pub(crate) fn gait(bot: &Bot, file: &Profile, way: Way<'_>) -> Gait {
    let body = &bot.character;
    let moves = file.flag("EnableBotMovement?");
    let way = if moves { way } else { Way::Still };
    let mut settings = jumps(file, way);
    settings.extend(match way {
        Way::Chosen(profile) => chosen(profile, file),
        Way::Recorded(profile) => recorded(profile, file),
        Way::Still => Vec::new(),
    });
    let numbers = &AIMBEAST.play_gaits;
    Gait {
        markers: Markers {
            way: numbers.marker,
            parts: factors(file),
            first: numbers.first,
            frames: numbers.frames,
            keeps_direction: body.movement.keeps_direction,
            beyond: numbers.beyond,
            still: numbers.still.to_radians().tangent(),
            eyes: numbers.eyes,
            near: numbers.near,
            tall: numbers.tall,
            nothing: numbers.nothing,
        },
        brake: file.flag("LimitTerminalVelocity?").then(|| FallBrake {
            speed: file.number("TerminalVelocity"),
            pace: following(file.number("TerminalVelocityDrag")),
        }),
        tries: TRIES.tries(&settings),
        squat: match way {
            Way::Chosen(profile) => crouch::read::low(Some(profile), file),
            Way::Recorded(_) | Way::Still => crouch::read::low(None, file),
        },
        jump: file.number("JumpVelocity"),
        room: hops::room(file),
        jumps: match way {
            Way::Chosen(profile) => profile.number("JumpMaxCount") as u32,
            Way::Recorded(_) | Way::Still => 1,
        },
        shrinking: shrinking(file),
        build: body::read::build(file, &body.hitbox),
        haste: file.number("TimeScale").max(0.0),
        is_flat: file.flag("UseFlatBaseForFloorsChecks?"),
        takes: match way {
            Way::Recorded(profile) => Some(recordings::takes(profile)),
            Way::Chosen(_) | Way::Still => None,
        },
        profiles: profiles(file),
        is_still: !moves,
        leftover: Leftover {
            draws_from_rest: file.is_from(AIMBEAST.play_legs.draws_from_rest),
            cools: file.flag("EnableMovement/FlyDodgeCooldown"),
            cooldown: file.range(
                "Movement/FlyDodgeCooldownMin",
                "Movement/FlyDodgeCooldownMax",
            ),
            joins: file.flag("EnableJoinDirectionsBelowCooldown"),
        },
        is_led: file
            .text("MovementProfilesType")
            .eq_ignore_ascii_case("TDS"),
        guest: [
            AIMBEAST.common_bodies.player_radius,
            AIMBEAST.common_bodies.half_player,
        ],
        blank: numbers.blank,
    }
}

/// Returns 1 if something is so, and else 0.
fn is(value: bool) -> f64 {
    f64::from(u8::from(value))
}

/// Tells whether the game lets a bot crouch, which it does not for balls and boxes (`CrouchATimer` in `AB_M_BOT`).
fn can_crouch(bot: &Profile) -> bool {
    let kind = bot.text("BotType");
    !["SPHERE", "BOX"]
        .iter()
        .any(|it| kind.eq_ignore_ascii_case(it))
}

/// Reads when a bot stops and crouches with a movement profile.
fn chosen(profile: &Profile, bot: &Profile) -> Vec<(&'static str, f64)> {
    let number = |key: &str| profile.number(key);
    vec![
        ("stops", is(profile.flag("CanIdle?"))),
        ("stop.timer", number("IdleTimer")),
        ("stop.chance", number("IdleChance")),
        ("stop.time.min", number("IdleTimeMin")),
        ("stop.time.max", number("IdleTimeMax")),
        (
            "crouches",
            is(profile.flag("CanCrouch?") && can_crouch(bot)),
        ),
        ("crouch.timer", number("CrouchTimer")),
        ("crouch.chance", number("CrouchChance")),
        ("crouch.time.min", number("CrouchTimeMin")),
        ("crouch.time.max", number("CrouchTimeMax")),
    ]
}

/// Reads the same for a recorded movement, which always tries both.
fn recorded(profile: &Profile, bot: &Profile) -> Vec<(&'static str, f64)> {
    let number = |key: &str| profile.number(key);
    let timer = AIMBEAST.play_gaits.recorded_timer;
    vec![
        ("stops", is(true)),
        ("stop.timer", timer),
        ("stop.chance", number("IdleChance")),
        ("stop.time.min", number("IdleMinTime")),
        ("stop.time.max", number("IdleMaxTime")),
        ("crouches", is(can_crouch(bot))),
        ("crouch.timer", timer),
        ("crouch.chance", number("CrouchChance")),
        ("crouch.time.min", number("CrouchMinTime")),
        ("crouch.time.max", number("CrouchMaxTime")),
    ]
}

/// Reads when a bot jumps several times in the air, which only one with a movement does.
fn jumps(bot: &Profile, way: Way<'_>) -> Vec<(&'static str, f64)> {
    let jumps = bot.flag("EnableMultipleJump?") && !matches!(way, Way::Still);
    vec![
        ("jumps", is(jumps)),
        ("jumps.timer", bot.number("MultipleJumpInterval")),
        ("jumps.chance", bot.number("MultipleJumpChance")),
        ("jumps.count.min", bot.number("MultipleJumpNumberMin")),
        ("jumps.count.max", bot.number("MultipleJumpNumberMax")),
    ]
}

/// Reads how the size of a bot follows its health or the time, if it does (`InitSizeChange` in `AB_M_BOT`).
fn shrinking(bot: &Profile) -> Option<Shrinking> {
    let kind = bot.text("SizeShiftingType");
    let leaders = [
        ("Health Based", Leader::Health),
        ("Session Time", Leader::Time),
    ];
    let leader = leaders
        .into_iter()
        .find(|(name, _)| kind.eq_ignore_ascii_case(name));
    let leader = leader.filter(|_| bot.flag("EnableSizeShifting?"));
    leader.map(|(_, leader)| Shrinking {
        leader,
        smallest: bot.number("SizeMultiplierAt0Health"),
        pace: following(bot.number("SizeInterpolationSpeed(HB)")),
    })
}

/// Returns how a value follows another one by a share of the way in each second.
fn following(share: f64) -> Following {
    Following {
        share,
        close: AIMBEAST.play_gaits.close,
    }
}

/// Reads which of its movement profiles a bot takes.
fn profiles(bot: &Profile) -> Profiles {
    let count = bot.number("MovementProfilesCount").round() as usize;
    let is_swapped = bot.flag("SwapMovementProfiles?");
    let swaps = is_swapped && count > 1;
    let [_, _, has_time, min, max] = PROFILES[0];
    let [min, max] = if bot.flag(has_time) {
        [min, max]
    } else {
        ["SwapProfileTimeMin", "SwapProfileTimeMax"]
    };
    let weights = PROFILES.iter().take(if swaps { count } else { 1 });
    Profiles {
        weights: weights.map(|[_, weight, ..]| bot.number(weight)).collect(),
        in_order: bot.flag("CycleMovementProfiles?"),
        draws_first: swaps && bot.flag("RandomizeProfileOnSpawn?"),
        again: (is_swapped && !swaps).then(|| bot.range(min, max)),
    }
}
