//! Reads the rules of the game for health, weapons and spawns of bots in a scenario that is played (docs/app.md).

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::body::read::muzzle;
use crate::common::engine::pull;
use crate::file::files::{Files, Profile};
use crate::file::format::{SaveObject, Value};
use crate::file::presets::WEAPON_RECORDS;
use crate::file::schema::WEAPON;
use crate::play::events::{arms, events, value};
use crate::play::firearms::firearm;
use crate::play::gates::{gates, walker};
use crate::session::read::{clock, kill_limit, miss_limit};
use crate::spawn::heights::begins_low;
use crate::spawn::read::{knows_system, spawns_at_once, threshold};
use crate::weapon;
use crate::weapon::read::{Stances, reload_time};
use contracts::scenario::HitDamage;
use contracts::scenario::profiles::{Hitbox, Range};
use physics::heights::lots::Lots;
use simulation::stage::customs::{
    Armed, Custom, Customs, End, Heals, Pull, Rifle, Spawning, Top, Toss,
};
use simulation::stage::strides::{Gains, Pace, Wanted};
use simulation::stage::tally::{Factor, Points, Worth, product, rounded};
use support::settings::Settings;

/// Reads all rules that the scenario itself has, without those of its bots.
pub(crate) fn customs(scenario: &SaveObject, settings: &Settings) -> Customs {
    let number = |key: &str| settings.number(key).unwrap_or_default();
    let on_death = settings.text("OnPlayerDeath");
    Customs {
        camera: (!settings.flag("DisableThirdPerson?"))
            .then_some([AIMBEAST.play.camera_behind, AIMBEAST.play.camera_above]),
        bots: Vec::new(),
        spawning: spawning(scenario, settings),
        end: End {
            limit: None,
            length: number("TimeLimit"),
            whole: clock(number("TimeLimit")),
            cap: settings.flag("EnableTimeCap?").then(|| Top {
                most: number("TimeCap"),
                whole: clock(number("TimeCap")),
            }),
            dies_once: on_death.eq_ignore_ascii_case("END SESSION"),
            misses: miss_limit(settings).value,
            kills: kill_limit(settings).value,
        },
        arms: arms(scenario, settings).map(armed).collect(),
        events: events(scenario, settings),
        gates: gates(scenario, settings),
        fields: Vec::new(),
        containers: Vec::new(),
        reload_fine: Some(number("ScorePenaltyPerWeaponReload"))
            .filter(|fine| *fine > 0.0)
            .map(rounded),
        has_no_sights: settings.flag("FixedHFOVRange?"),
        grounds: Vec::new(),
        meshes: Vec::new(),
        contained: Vec::new(),
        is_hollow: true,
        has_no_spawn: false,
        is_first_drawn: settings.flag("RandomizeInitialPlayerSpawnPoint"),
        points: Some(points(settings)),
    }
}

/// Reads what gives points (`T_HUD` 4233 to 4625).
fn points(settings: &Settings) -> Points {
    let number = |key: &str| settings.number(key).unwrap_or_default();
    let factors = ["PrimaryScoreMultiplier", "SecondaryScoreMultiplier"];
    let factors = factors.map(
        |key| match settings.text(key).to_ascii_uppercase().as_str() {
            "ACCURACY" => Some(Factor::Accuracy),
            "CRITICAL RATE" => Some(Factor::Heads),
            "DAMAGE DONE" => Some(Factor::Damage),
            "KILLS/DEATHS" => Some(Factor::Duel),
            "TIME REMAINING" => Some(Factor::Left),
            _ => None,
        },
    );
    Points {
        kill: number("ScorePerKill"),
        is_hasty: settings.flag("DivideByLifetime(ScorePerKill)"),
        body: number("ScorePerBodyHit"),
        head: number("ScorePerHeadshot"),
        factors,
        limit: number("TimeLimit"),
        pace: pace(settings),
    }
}

/// Reads what gives points for how the player moves, or takes them away (`T_HUD` 39084 to 40407, 41502 to 42091). The name of the
/// system that takes them away needs its case.
fn pace(settings: &Settings) -> Pace {
    let number = |key: &str| settings.signed(key);
    let name = settings.text("ScoringSystem");
    let is = |other: &str| name.eq_ignore_ascii_case(other);
    let gains = if is("DISTANCE TRAVELED") {
        let most = number("DistanceTraveledLimit");
        Gains::Distance {
            rate: AIMBEAST.score_systems.per_second,
            most: (most > 0.0).then_some(most),
        }
    } else if is("MOVEMENT BASED (L/R)") || is("MOVEMENT BASED (F/B)") {
        let tier = |part: usize| {
            let share = number(&format!("MB_RangeMultiplier_{part}"));
            [
                number(&format!("MB_TimeRange_{part}")),
                product(number("MB_BonusPoints"), share).trunc(),
            ]
        };
        Gains::Swings {
            is_ahead: is("MOVEMENT BASED (F/B)"),
            range: ["MB_MinValidTime", "MB_ValidTimeLimit"].map(number),
            tiers: [1, 2, 3, 4].map(tier),
            every: number("MB_CheckInterval"),
        }
    } else if is("CONDITIONAL (AIMER7)") {
        Gains::Mirror {
            wanted: MIRRORED.map(|keys| keys.map(|key| wanted(settings.text(key)))),
            gain: number("CS_BonusPoints").trunc(),
            every: number("CS_CheckInterval"),
        }
    } else if name == "MOVEMENT PENALTY (L/R)" {
        Gains::Penalty {
            range: ["MP_MinValidStrafeTime", "MP_ValidStrafeTimeLimit"].map(number),
            patience: [
                "MP_MaxTimeWithStrafeTimeBelowMinTime",
                "MP_InvalidDirectionMaxTime",
            ]
            .map(number),
            loss: number("MP_PointsPenalty").trunc(),
            every: number("MP_PointsPenaltyInterval"),
            look: AIMBEAST.score_systems.look,
        }
    } else {
        Gains::Nothing
    };
    Pace {
        least: number("StrafeMovementSpeedThreshold"),
        gains,
    }
}

/// The settings with the direction that gives points for a bot that goes back, not at all and ahead, and within each to the left, not at
/// all and to the right. For one that does not move, there is none (`T_HUD` 43705 to 44418).
const MIRRORED: [[&str; 3]; 3] = [
    ["CS_BotBackLeftMov", "CS_BotBackMov", "CS_BotBackRightMov"],
    ["CS_BotLeftMov", "", "CS_BotRightMov"],
    [
        "CS_BotForwardLeftMov",
        "CS_BotForwardMov",
        "CS_BotForwardRightMov",
    ],
];

/// Reads a direction of the player by the names of the game (AB_C_Trainer 42916 to 43485).
fn wanted(name: &str) -> Wanted {
    let ways = [
        ("LEFT", [0, -1]),
        ("RIGHT", [0, 1]),
        ("FORWARD", [1, 0]),
        ("BACKWARD", [-1, 0]),
        ("FORWARD + LEFT", [1, -1]),
        ("FORWARD + RIGHT", [1, 1]),
        ("BACKWARD + LEFT", [-1, -1]),
        ("BACKWARD + RIGHT", [-1, 1]),
    ];
    if name.eq_ignore_ascii_case("ANY IS VALID") {
        return Wanted::Any;
    }
    let way = ways
        .iter()
        .find(|(other, _)| name.eq_ignore_ascii_case(other));
    way.map_or(Wanted::Nothing, |(_, way)| Wanted::Way(*way))
}

/// Returns a weapon of which only the name is known.
fn armed(name: String) -> Armed {
    Armed {
        name,
        ..Armed::default()
    }
}

/// Reads all weapons that the player can have. The first one is that of the character (AB_C_Trainer 36467 to 36539). A damage below 0 gives health.
pub(super) fn arm(arms: &mut [Armed], player: &Profile, files: &mut Files) {
    if let Some(first) = arms.first_mut() {
        first.name = player.text("Weapon");
    }
    for armed in arms {
        let stances = Stances {
            aims: true,
            crouches: true,
        };
        let mut weapon = weapon::read::read(&armed.name, stances, files).value;
        let file = files.load(&WEAPON, &WEAPON_RECORDS, &armed.name);
        if !file.is_plain() {
            weapon.damage = HitDamage {
                body: file.signed("BodyDamage"),
                head: file.signed("HeadDamage"),
            };
        }
        armed.weapon = Some(weapon);
        armed.slow = slow(&file);
        armed.push = push(&file);
        armed.fades = file.flag("ProjectileScaleKnockbackForce?");
        armed.firearm = Some(firearm(&file, player));
    }
}

/// Reads the speeds that a hit of a weapon adds to somebody on the ground and in the air.
fn push(weapon: &Profile) -> [f64; 2] {
    ["GroundKnockback", "AirKnockback"].map(|key| AIMBEAST.common_weapons.push * weapon.signed(key))
}

/// Reads by what a hit of a weapon multiplies the speed of whom it hits, and for how long, if it does. The game takes both as they are, also below 0
/// (`UpdateCharacter` 9618 and 9667 in `AB_C_Trainer`).
fn slow(weapon: &Profile) -> Option<[f64; 2]> {
    let keys = ["SlowEnemyOnHitAmount", "SlowEnemyOnHitDuration"];
    weapon
        .flag("SlowEnemyOnHit?")
        .then(|| keys.map(|key| weapon.signed(key)))
}

/// Reads when bots appear. A delay counts for each of them, one after the other (`AI_Spawner_Manager` 1467, 3296).
fn spawning(scenario: &SaveObject, settings: &Settings) -> Spawning {
    if !knows_system(settings) {
        return Spawning {
            is_off: true,
            ..Spawning::default()
        };
    }
    let on_end = settings.text("OnBotCycleFinished");
    let ends = on_end.eq_ignore_ascii_case("END SESSION");
    let is_delayed = settings.flag("CustomSpawnDelay?");
    let number = |key: &str| settings.number(key).unwrap_or_default();
    let weights = match value(scenario, "BotsWeight") {
        Some(Value::Floats(weights)) => &weights[..],
        _ => &[],
    };
    Spawning {
        is_instant: spawns_at_once(settings),
        delay: is_delayed.then(|| Range {
            min: number("CustomSpawnDelay"),
            max: number("CustomSpawnDelayMax"),
        }),
        skips_first: settings.flag("SkipFirstSpawnDelay?"),
        threshold: threshold(settings),
        is_off: false,
        count: settings.number("BotNumber").map(|count| count as i64),
        ends_round: settings.flag("CycleBotProfiles?") && ends,
        weights: weights.len(),
        lots: Lots::new(weights),
    }
}

/// Reads the rules for a bot (AB_M_BOT `InitializeBot` 72674).
pub(super) fn custom(bot: &Profile, hitbox: &Hitbox, files: &mut Files) -> Custom {
    Custom {
        heals: bot.flag("EnableHealthRegen?").then(|| Heals {
            interval: bot.number("HealthRegenInterval"),
            amount: bot.signed("HealthRegenAmount"),
        }),
        life: bot.flag("LifeTime?").then(|| bot.number("LifeTime")),
        rifle: rifle(bot, files),
        body: walker(bot, hitbox),
        is_model: bot.text("BotType").eq_ignore_ascii_case("HUMAN"),
        worth: Worth {
            kill: bot.signed("KillScoreMultiplier"),
            body: bot.signed("BodyHitScoreMultiplier"),
            head: bot.signed("HeadshotScoreMultiplier"),
        },
        begins_low: begins_low(bot),
        is_old: (bot.number("GameVersion") as f32) < AIMBEAST.play.gates_around as f32,
    }
}

/// Tells whether a bot shoots in the game, but not here, because nobody knows the place of its muzzle.
pub(super) fn is_silent(bot: &Profile) -> bool {
    bot.flag("CanShoot?") && muzzle(bot).is_none()
}

/// Reads the weapon of a bot that shoots, if the place of its muzzle is known (AB_M_BOT 95857, 14096).
fn rifle(bot: &Profile, files: &mut Files) -> Option<Rifle> {
    if !bot.flag("CanShoot?") {
        return None;
    }
    let muzzle = muzzle(bot)?;
    let weapon = files.load(&WEAPON, &WEAPON_RECORDS, &bot.text("Weapon"));
    let flies = weapon.text("WeaponType").eq_ignore_ascii_case("PROJECTILE");
    let count = |key: &str| weapon.number(key).trunc();
    let ammo = count("AmmoCount");
    let refill = weapon.number("RefillAmmoOnKillAmount");
    let refill = if weapon.flag("RefillAmmoOnKill?") {
        ammo
    } else {
        refill
    };
    let part = |key: &str| bot.number(key) / 100.0;
    Some(Rifle {
        muzzle,
        interval: interval(weapon.number("FireRate")),
        pull: match weapon.text("WeaponCategory").to_ascii_uppercase().as_str() {
            "SEMI AUTO" => Pull::Volley(count("BulletsPerShot") as u32),
            "BURST" => Pull::Burst,
            _ => Pull::Volley(1),
        },
        burst: (
            count("BurstBulletsCount") as u32,
            weapon.number("BurstInterval"),
        ),
        ammo,
        reload: (!weapon.flag("InfiniteAmmo?")).then(|| reload_time(&weapon)),
        refill,
        accuracy: part("AverageAccuracy"),
        crit: part("AverageCritRate"),
        damage: [weapon.signed("BodyDamage"), weapon.signed("HeadDamage")],
        knockback: push(&weapon),
        slowdown: slow(&weapon),
        punch: ["AimPunchBody", "AimPunchHead"].map(|key| AIMBEAST.play.punch * weapon.signed(key)),
        shakes: AIMBEAST.play.shakes,
        toss: flies.then(|| toss(bot, &weapon)),
    })
}

/// Reads how the shots of a weapon of a bot fly (`AB_Projectile` 180 to 272 and 7310 to 8363). Those of old files always fall like anything else, but a bot
/// still aims with their own gravity, and with the one of the world if they have none.
fn toss(bot: &Profile, weapon: &Profile) -> Toss {
    let own = thrown(weapon);
    let is_old = (weapon.number("GameVersion") as f32) < AIMBEAST.play.tosses as f32;
    Toss {
        gravity: if is_old { pull() } else { own.gravity },
        pull: match () {
            () if own.gravity != 0.0 => own.gravity,
            () if is_old => pull(),
            () => -AIMBEAST.play.weightless,
        },
        predicts: bot.flag("PredictPlayerLocation?"),
        lift: bot.signed("ShootingAngleOffset"),
        ..own
    }
}

/// Reads how the shots of a weapon fly. Those of the player always fall by the number in the file, however old that is (`AB_Projectile` 603 to 772).
pub(super) fn thrown(weapon: &Profile) -> Toss {
    let gravity = weapon.signed("ProjectileGravityScale") * pull();
    let size = weapon.number("ProjectileBulletRenderScale").max(0.0);
    let radius = AIMBEAST.weapon_read.projectile_radius * size;
    Toss {
        speed: weapon.number("ProjectileVelocity"),
        gravity,
        pull: gravity,
        radius,
        predicts: false,
        lift: 0.0,
        splash: weapon.signed("ProjectileSplashRange"),
        fades: weapon.flag("ProjectileScaleKnockbackForce?"),
    }
}

/// Returns the seconds between two shots of a number for each minute. Without shots, the game divides to 0.
pub(super) fn interval(rate: f64) -> f64 {
    if rate == 0.0 { 0.0 } else { 60.0 / rate }
}
