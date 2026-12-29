//! Reads the weapons of characters, and how bots choose one of them (0x1411bb960, 0x14107f9b0, 0x14102ab90 and 0x141038090,
//! docs/porting-followup.md, C-109).

use super::abilities::guns;
use super::controller::{aims, is, known, parts, plain_sight};
use super::plain::{find, number, section};
use crate::KOVAAKS;
use crate::file::format::Section;
use crate::file::kinds::{WEAPON, pairs};
use crate::file::profiles::Profiles;
use crate::file::text::parse_vector;
use constants::Numbers;
use geometry::maths::Maths;
use simulation::arena::arms::{Arm, Arming, Blast, Dart, Harm, Jab, Path, Scope, Shot};
use simulation::arena::help::Assist;
use simulation::arena::role::Arsenal;
use std::iter;
use std::sync::Arc;
use support::settings::Settings;

/// The rules for weapons (docs/logic.md).
pub(crate) static ARMS: Numbers<Arming> = Numbers::new("kovaaks/arms");

/// The choices of `Category`. An unknown one counts as the first (0x14119faf0).
const CATEGORIES: [&str; 5] = [
    "FullyAuto",
    "SemiAuto",
    "SemiAutoNoPrehold",
    "Burst",
    "Charge",
];

/// The choices of `Type`. An unknown one counts as the first (0x1411a01a0).
const TYPES: [&str; 3] = ["Hitscan", "Projectile", "Ability"];

/// The names in the rules of the numbers of a weapon.
const NUMBERS: [(&str, &str); 23] = [
    ("pause", "DelayAfterShooting"),
    ("count", "BurstShotCount"),
    ("burst.pause", "TimeBetweenBursts"),
    ("delay", "DelayBeforeShot"),
    ("ammo.shot", "AmmoPerShot"),
    ("charge.release", "ChargeTimeToAutoRelease"),
    ("charge.full", "ChargeTimeToCap"),
    ("charge.wait", "DelayBeforePassiveCharge"),
    ("charge.pace", "ChargeMoveSpeedModifier"),
    ("spread.still", "SpreadStationaryVelocity"),
    ("spread.wait", "SpreadDecayDelay"),
    ("interval", "TimeBetweenShots"),
    ("recoil.up.least", "MinRecoilUp"),
    ("recoil.up.most", "MaxRecoilUp"),
    ("recoil.right.least", "MinRecoilHoriz"),
    ("recoil.right.most", "MaxRecoilHoriz"),
    ("recoil.first", "FirstShotRecoilMult"),
    ("recoil.stoop", "RecoilCrouchScale"),
    ("recoil.aim", "RecoilADSScale"),
    ("recoil.charge", "BaseChargeRecoilFactor"),
    ("recoil.time", "TimeToRecoilPeak"),
    ("recoil.back", "TimeToRecoilReset"),
    ("punch.pause", "AimPunchCooldown"),
];

/// The names in the rules of the numbers of a weapon that stay the same while its character looks through its sights.
const OWN_NUMBERS: [(&str, &str); 22] = [
    ("ammo.kill", "AmmoReloadedOnKill"),
    ("ammo.most", "MagazineMax"),
    ("reload.empty", "ReloadTimeFromEmpty"),
    ("reload.partial", "ReloadTimeFromPartial"),
    ("reload.wait", "TimeBetweenShots"),
    ("step.first", "IncReloadStartupTime"),
    ("step.next", "IncReloadLoopTime"),
    ("step.count", "IncReloadAmmoPerLoop"),
    ("step.last", "IncReloadEndTime"),
    ("sights.delay", "ADSStartDelay"),
    ("sights.pace", "ADSMoveFactor"),
    ("sights.in", "ADSZoomInDuration"),
    ("sights.out", "ADSZoomOutDuration"),
    ("kick.loop", "PSRLoopStartIndex"),
    ("kick.most.up", "PSRCapUp"),
    ("kick.most.right", "PSRCapRight"),
    ("kick.most.left", "PSRCapLeft"),
    ("kick.tracking", "PSRViewRecoilTracking"),
    ("kick.time", "PSRTimeToPeak"),
    ("kick.pace", "PSRResetDegreesPerSec"),
    ("kick.stoop", "PSRCrouchScale"),
    ("kick.aim", "PSRADSScale"),
];

/// The names in the rules of what is on or off in a weapon.
const FLAGS: [(&str, &str); 5] = [
    ("is_passive", "PassiveCharging"),
    ("is_automatic", "FullyAutomatic"),
    ("charge.resets", "ADSResetsCharge"),
    ("recoil.returns", "RecoilAutoReset"),
    ("recoil.is_negated", "RecoilNegatable"),
];

/// The names in the rules of what is on or off in a weapon whether its character looks through its sights or not.
const OWN_FLAGS: [(&str, &str); 13] = [
    ("kill.breaks", "CancelReloadOnKill"),
    ("reload.is_early", "ReloadBeforeRecovery"),
    ("reload.is_stepwise", "UseIncReload"),
    ("step.breaks", "IncReloadCancelWithShoot"),
    ("sights.can", "CanAimDownSight"),
    ("sights.resets", "ADSResetsCharge"),
    ("sights.is_barred", "ZoomBlockedInAir"),
    ("sights.block_shots", "ADSBlocksShooting"),
    ("shots.block_sights", "ShootingBlocksADS"),
    ("sights.is_near", "ForceFirstPersonInADS"),
    ("kick.is_used", "UsePerShotRecoil"),
    ("kick.is_negated", "PSRManualNegation"),
    ("kick.returns", "PSRAutoReset"),
];

/// The settings with the spread from the hip and by the sights: of a character that stands upright and of one that crouches, each time for
/// one that stands still and for one that runs (0x14108eb30).
const SPREADS: [[[&str; 2]; 2]; 2] = [
    [["SpreadSSH", "SpreadMSH"], ["SpreadSCH", "SpreadMCH"]],
    [["SpreadSSA", "SpreadMSA"], ["SpreadSCA", "SpreadMCA"]],
];

/// How the settings begin that turn each bullet of a shot.
const TURNS: &str = "PBS";

/// How the settings begin with the recoil of each shot of a row.
const KICKS: &str = "PSR";

/// Reads the rules.
pub(crate) fn load() {
    ARMS.load();
}

/// Returns how a weapon shoots, and whether it does so in bursts. One of the category for bursts is fully automatic
/// unless `BurstFullyAuto` is false (0x14119faf0). Then it becomes one of the second category, with bursts unless it says otherwise (0x1411a1d40).
fn category(weapon: &Settings) -> (&'static str, bool) {
    let [full, single, _, burst, _] = CATEGORIES;
    let category = CATEGORIES[known(&CATEGORIES, weapon.text("Category")) as usize];
    let is_burst = weapon.flag("IsBurstWeapon");
    if category != burst {
        (category, is_burst)
    } else if weapon.flag("BurstFullyAuto") {
        (full, is_burst)
    } else {
        (single, is_burst || weapon.get("IsBurstWeapon").is_none())
    }
}

/// Returns the type of a weapon.
fn kind(weapon: &Settings) -> &'static str {
    TYPES[known(&TYPES, weapon.text("Type")) as usize]
}

/// Returns how much ammunition a weapon has at most. In a scenario of an old version, one that gets some for a kill has one less
/// (0x141185150).
fn magazine(weapon: &Settings, version: &str) -> f64 {
    let most = weapon.signed("MagazineMax");
    let mut old = KOVAAKS.play.magazines.iter();
    let has_less = kind(weapon) == TYPES[0]
        && most >= 2.0
        && weapon.signed("AmmoReloadedOnKill") >= 1.0
        && old.any(|start| version.starts_with(start));
    if has_less { most - 1.0 } else { most }
}

/// Returns a number of a weapon. How long its sights need to move is another setting if it does not say that for each way (0x1411bb960).
fn number_of(weapon: &Settings, key: &str, version: &str) -> f64 {
    match key {
        "MagazineMax" => magazine(weapon, version),
        "TimeBetweenShots" => weapon.signed(key).max(KOVAAKS.play.interval),
        "ADSZoomInDuration" | "ADSZoomOutDuration" if weapon.get(key).is_none() => {
            weapon.signed("ADSZoomDelay")
        }
        _ => weapon.signed(key),
    }
}

/// Finds the places of some settings in the rules.
fn placed<'a>(all: impl Iterator<Item = (&'a str, f64)>) -> Vec<(usize, f64)> {
    let all = all.map(|(name, value)| {
        let place = ARMS
            .place(name)
            .expect("the rules for weapons have all of these names");
        (place, value)
    });
    all.collect()
}

/// Reads the settings of a weapon that are others while its character looks through its sights.
fn settings(weapon: &Settings, version: &str) -> Vec<(usize, f64)> {
    let (category, is_burst) = category(weapon);
    let numbers = NUMBERS.map(|(name, key)| (name, number_of(weapon, key, version)));
    let flags = FLAGS.map(|(name, key)| (name, is(weapon.flag(key))));
    let own = [
        ("kind", known(&CATEGORIES, category)),
        ("is_burst", is(is_burst)),
        ("bursts.own", is(waits(weapon))),
    ];
    placed(own.into_iter().chain(numbers).chain(flags))
}

/// Reads the settings of a weapon that stay the same then.
fn own_settings(weapon: &Settings, version: &str) -> Vec<(usize, f64)> {
    let numbers = OWN_NUMBERS.map(|(name, key)| (name, number_of(weapon, key, version)));
    let flags = OWN_FLAGS.map(|(name, key)| (name, is(weapon.flag(key))));
    let counts = [("spread.counts", is(has_spread(weapon)))];
    placed(numbers.into_iter().chain(flags).chain(counts))
}

/// Tells whether the spread of a weapon counts, which it does not if the most is below 0 in all its settings (0x140d0d740).
fn has_spread(weapon: &Settings) -> bool {
    let all = SPREADS.as_flattened().as_flattened();
    all.iter().any(|key| {
        let [.., most] = spread(weapon, key);
        most >= 0.0
    })
}

/// Tells whether projectiles explode instead of the next shot of a weapon while it has these settings loaded (0x141091260).
fn waits(weapon: &Settings) -> bool {
    weapon.flag("ExplodesOnNextAttack")
}

/// Reads four numbers of a spread.
fn spread(weapon: &Settings, key: &str) -> [f64; 4] {
    let mut numbers = weapon.text(key).split(',').map(number);
    [(); 4].map(|()| numbers.next().unwrap_or_default())
}

/// Reads a list of two numbers each. It ends at the first entry that is not there, and one without two numbers is left out (0x1411a08d0 and
/// 0x1411a0c60).
fn list(section: &Section, start: &str) -> Vec<[f64; 2]> {
    let entry = |index: usize| {
        let name = format!("{start}{index}");
        let named = pairs(&section.lines).filter(|(key, _)| key.eq_ignore_ascii_case(&name));
        named.last().map(|(_, value)| value)
    };
    let entries = (0..KOVAAKS.play.turns).map_while(entry);
    let entries = entries.filter_map(|value| {
        let mut numbers = value.split(',').filter(|part| !part.is_empty()).map(number);
        Some([numbers.next()?, numbers.next()?])
    });
    entries.collect()
}

/// Reads how far each bullet of a shot is turned up and to the right (0x1411a08d0).
fn turns(section: &Section) -> Vec<[f64; 2]> {
    let turns = list(section, TURNS).into_iter().map(|[radius, angle]| {
        let (sine, cosine) = angle.to_radians().sine_cosine();
        [radius * sine, radius * cosine]
    });
    turns.collect()
}

/// Reads the damage of a shot (0x14108cc30 and 0x141085500).
fn harm(weapon: &Settings) -> Harm {
    let number = |key| weapon.signed(key);
    let [.., charge] = CATEGORIES;
    let (category, _) = category(weapon);
    Harm {
        damage: number("DamagePerShot"),
        fades: [
            "DamageFalloffStartDistance",
            "DamageFalloffStopDistance",
            "DamageAtMaxRange",
        ]
        .map(number),
        start: (category == charge).then(|| number("ChargeStartDamage")),
        head: number("HeadshotMultiplier"),
        finds_head: weapon.flag("HeadshotCapable"),
        push: ["KnockbackFactor", "KnockbackFactorAir"].map(number),
        flat: [
            ["FlatKnockbackHorizontalMin", "FlatKnockbackHorizontal"].map(number),
            ["FlatKnockbackVerticalMin", "FlatKnockbackVertical"].map(number),
        ],
        stun: number("StunDuration"),
        slow: ["TaggingDuration", "TaggingHitFactor", "TaggingMaxFactor"].map(number),
    }
}

/// Reads the explosion of a shot, if it has one (0x14108aca0).
fn blast(weapon: &Settings) -> Option<Blast> {
    let number = |key| weapon.signed(key);
    weapon.flag("Explosive").then(|| Blast {
        radius: number("Radius"),
        damage: ["DamageAtCenter", "DamageAtEdge"].map(number),
        own: number("SelfDamageMultiplier"),
        is_stopped: weapon.flag("BlockedByWorld"),
        forgets: weapon.flag("ClearAttackersOnSelfDmg"),
    })
}

/// Reads how the projectiles of a weapon fly (0x141079750, 0x141076e70, 0x14108d9e0 and 0x14107a500).
fn dart(weapon: &Settings) -> Dart {
    let number = |key| weapon.signed(key);
    let point = |key| parse_vector(weapon.text(key));
    let fuse = number("DelayAfterSpawn");
    Dart {
        speed: ["MuzzleVelocityMin", "MuzzleVelocityMax"].map(point),
        start: point("ChargeStartVelocity"),
        own: number("InheritOwnerVelocity"),
        gravity: number("GravityScale"),
        time: number("MaxTravelTime"),
        bounce: number("BounceFactor"),
        bounces: number("BounceCount") as i64,
        gain: (
            number("ProjectileAcceleration"),
            weapon.flag("AccelIncludeVertical"),
        ),
        least: number("MinimumDecelVelocity"),
        fuse: if weapon.flag("Explosive") {
            fuse.max(0.0)
        } else {
            0.0
        },
        ends: !weapon.flag("ExplodesOnContactWithEnemy"),
        rests: ["DelayAfterEnemyContact", "DelayAfterWorldContact"].map(number),
        look: number("ProjectileEnemyHitRadius") * KOVAAKS.play.ball,
    }
}

/// Reads what a weapon does when it shoots. One that is neither for rays nor for projectiles does nothing, but it is loaded like any other
/// (0x141091260).
fn shot(weapon: &Settings) -> Shot {
    let number = |key| weapon.signed(key);
    let [ray, projectile, _] = TYPES;
    let path = match kind(weapon) {
        kind if kind == ray => Path::Ray {
            reach: number("MaxHitscanRange"),
            radius: number("HitscanRadius"),
            pierces: weapon.flag("Pierces"),
        },
        kind if kind == projectile => Path::Dart(dart(weapon)),
        _ => Path::Nowhere,
    };
    Shot {
        path,
        count: number("ShotsPerClick") as usize,
        from: parse_vector(weapon.text("OriginOffset")),
        harm: harm(weapon),
        blast: blast(weapon),
        waits: waits(weapon),
    }
}

/// Reads a weapon with all that shoots with it. What the scenario does not have is left out (0x141090980).
fn arm(profiles: &Profiles, section: &Section, version: &str) -> Arm {
    let mut own = plain_arm(section, version, others(profiles, section));
    let weapon = WEAPON.plain(Some(section));
    own.settings.extend(own_settings(&weapon, version));
    own.kicks = list(section, KICKS);
    own.settings
        .extend(placed([("kick.count", own.kicks.len() as f64)].into_iter()));
    own.sights = Some(Arc::new(sights(profiles, section, version)));
    own
}

/// Reads what a weapon is like while its character looks through its sights: another weapon with all that shoots with that, if the
/// scenario has the one that it names, and else itself without all that shoots with it. The game reads that also if the weapon has no sights,
/// because those of the one before it in the same place may still move (0x141090980 and 0x141084660).
fn sights(profiles: &Profiles, own: &Section, version: &str) -> Arm {
    let weapon = WEAPON.plain(Some(own));
    let Some(section) = section(profiles, &WEAPON, weapon.text("ADSShoot")) else {
        return Arm {
            borrows: true,
            ..plain_arm(own, version, Vec::new())
        };
    };
    plain_arm(section, version, others(profiles, section))
}

/// Reads what shoots with a weapon.
fn others(profiles: &Profiles, own: &Section) -> Vec<Shot> {
    let weapon = WEAPON.plain(Some(own));
    let names = parts(weapon.text("AlsoShoot")).filter(|name| !name.is_empty());
    names
        .filter_map(|name| Some(shot(&find(profiles, &WEAPON, name)?)))
        .collect()
}

/// Reads a weapon without what stays the same with sights. Some more shots come with it.
fn plain_arm(section: &Section, version: &str, others: Vec<Shot>) -> Arm {
    let weapon = WEAPON.plain(Some(section));
    let number = |key| weapon.signed(key);
    Arm {
        settings: settings(&weapon, version),
        spreads: SPREADS.map(|all| all.map(|keys| keys.map(|key| spread(&weapon, key)))),
        is_round: weapon.flag("CircularSpread"),
        turns: if weapon.flag("UsePerBulletSpread") {
            turns(section)
        } else {
            Vec::new()
        },
        shots: iter::once(shot(&weapon)).chain(others).collect(),
        burden: ["MaxSpeedModifier", "AccelSpeedModifier"].map(number),
        change: number("QuickSwitchTime"),
        sights: None,
        borrows: false,
        kicks: Vec::new(),
        punch: Jab {
            angle: number("AimPunchAmount"),
            times: ["AimPunchUpTime", "AimPunchResetTime"].map(number),
            needs_head: weapon.flag("AimPunchHeadshotOnly"),
            is_shown_only: weapon.flag("AimPunchCosmeticOnly"),
        },
        assist: assist(&weapon),
        scope: Scope {
            field: number("ADSFOVOverride"),
            shift: ["ADSCameraOffsetX", "ADSCameraOffsetY", "ADSCameraOffsetZ"].map(number),
        },
    }
}

/// Reads how a weapon helps its player to aim (0x1411bb960 and 0x141135c20).
fn assist(weapon: &Settings) -> Assist {
    let number = |key| weapon.signed(key);
    let is = |key| f64::from(u8::from(weapon.flag(key)));
    Assist {
        numbers: [
            number("AAMode"),
            number("AAOffTimer"),
            number("AABackOnTimer"),
            is("StickyLock"),
            is("TriggerBotEnabled"),
            number("TriggerBotDelay"),
            number("TriggerBotFOV"),
            is("DisableLockOnKill"),
        ],
        prefers_near: weapon.flag("AAPreferClosestPlayer"),
        share: number("AAAlpha"),
        fastest: number("AAMaxSpeed"),
        dead: number("AADeadZone"),
        wide: number("AAFOV"),
        needs_sight: weapon.flag("AANeedsLOS"),
        turns: ["TrackHorizontal", "TrackVertical"].map(|key| weapon.flag(key)),
        blocks_mouse: weapon.flag("AABlocksMouse"),
        locks_head: weapon.flag("HeadLock"),
        up: number("VerticalOffset"),
    }
}

/// Returns the names of the weapons of a character. There are at least as many as the game has places for them (0x1411a1420).
pub(super) fn names<'a>(body: &Settings<'a>) -> Vec<&'a str> {
    let mut names: Vec<_> = parts(body.text("WeaponProfileNames")).collect();
    names.resize(names.len().max(KOVAAKS.play.weapons), "");
    names
}

/// Returns the names of the models that the weapons of a character show in its hands (`3rdPersonWeaponModel`), by their places.
pub(super) fn looks<'a>(profiles: &Profiles<'a>, body: &Settings<'a>) -> Vec<Option<&'a str>> {
    let names = names(body).into_iter().take(KOVAAKS.play.weapons);
    let sections = names.map(|name| section(profiles, &WEAPON, name));
    sections
        .map(|section| Some(WEAPON.plain(Some(section?)).text("3rdPersonWeaponModel")))
        .collect()
}

/// Reads the weapons of a character of a scenario with this version (0x14107f9b0 and 0x14116c430).
pub(crate) fn arsenal(profiles: &Profiles, body: &Settings, version: &str) -> Arsenal {
    let arms = names(body)
        .into_iter()
        .take(KOVAAKS.play.weapons)
        .map(|name| {
            let section = section(profiles, &WEAPON, name)?;
            Some(Arc::new(arm(profiles, section, version)))
        });
    let guns = guns(profiles, body).into_iter().map(|name| {
        let section = section(profiles, &WEAPON, &name)?;
        Some(Arc::new(arm(profiles, section, version)))
    });
    Arsenal {
        arms: arms.collect(),
        guns: guns.collect(),
        gift: body.signed("AmmoRegainedOnKill"),
        ..Arsenal::default()
    }
}

/// Reads the weapons of a bot with this profile and this character, and how it chooses one of them. The draw goes by the names, also by
/// those of weapons that are not there. Nothing comes back if the scenario does not have a profile that it aims by (0x14102ab90,
/// 0x14102f370, 0x141038090 and 0x1410a63e0).
pub(crate) fn arsenal_of(
    profiles: &Profiles,
    [bot, body]: [&Settings; 2],
    version: &str,
) -> Option<Arsenal> {
    let weights = parts(bot.text("WeaponProfileWeights")).map(number);
    let weights = names(body).into_iter().zip(weights);
    Some(Arsenal {
        uses_weapons: bot.flag("UseWeapons"),
        weights: weights
            .map(|(name, weight)| (!name.is_empty()).then_some(weight))
            .collect(),
        pause: bot.signed("WeaponSwitchTime"),
        sights: aims(profiles, [bot, body])?,
        usual: Some(Arc::new(plain_sight())),
        ..arsenal(profiles, body, version)
    })
}
