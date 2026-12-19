//! The kinds of profile sections that are converted, with all keys of each
//! (docs/kovaaks-sce-format.md, appendix A).
//!
//! A key that older files lack has the value that most files give it. The tests
//! over the installed files show that no key is missing here.

use crate::settings::{Group, Settings};

use super::format::{Line, Section};

/// Reason for the settings that are not worth a reason for each profile.
pub(super) const DETAILS: &str =
    "looks, sounds and some details of movement and weapons are not converted yet";

/// Settings that may be negative. All other numbers must not be.
const SIGNED: [&str; 10] = [
    "HealthRegenPerSec",
    "MainBBHeadOffset",
    "SpawnXOffset",
    "SpawnYOffset",
    "VerticalSpawnOffset",
    "MinRecoilHoriz",
    "FlatKnockbackHorizontal",
    "FlatKnockbackHorizontalMin",
    "FlatKnockbackVertical",
    "FlatKnockbackVerticalMin",
];

/// A kind of profile sections.
pub(super) struct Kind {
    /// Name of the sections, without the brackets.
    pub name: &'static str,
    /// Every known key.
    groups: &'static [Group],
}

impl Kind {
    /// Reads the settings of a section. Without one, all are at their defaults.
    pub fn read(&self, section: Option<&Section>) -> Settings {
        let numbers = self.groups.iter().flat_map(Group::numbers);
        let lowest: Vec<_> = numbers.map(|key| (key, lowest(key))).collect();
        let mut pairs = section.map_or(Vec::new(), |section| pairs(&section.lines));
        pairs.retain(|(key, _)| !is_numbered(key));
        Settings::new(pairs, self.groups, &lowest)
    }
}

/// Returns the lowest usable value of a number.
fn lowest(key: &str) -> f64 {
    if SIGNED.contains(&key) {
        f64::from(f32::MIN)
    } else {
        0.0
    }
}

/// Returns the keys and values of a block.
pub(super) fn pairs(lines: &[Line]) -> Vec<(String, String)> {
    let pairs = lines.iter().filter_map(|line| match line {
        Line::Pair { key, value } => Some((key.clone(), value.clone())),
        Line::Other(_) => None,
    });
    pairs.collect()
}

/// Tells whether a key is for one shot or bullet, such as `PSR12`. Another
/// setting says whether the weapon uses these keys.
fn is_numbered(key: &str) -> bool {
    let number = key.strip_prefix("PSR").or(key.strip_prefix("PBS"));
    number.is_some_and(|number| number.parse::<u32>().is_ok())
}

/// Bots.
pub(super) static BOT: Kind = Kind {
    name: "Bot Profile",
    groups: &[
        Group::in_model(&[
            ("Name", ""),
            ("CharacterProfile", ""),
            ("DodgeProfileNames", ""),
            ("DodgeProfileWeights", ""),
            ("DodgeProfileMinChangeTime", "1"),
            ("DodgeProfileMaxChangeTime", "5"),
            ("RandomizeDodgeProfiles", "true"),
            ("NoDodging", "false"),
            ("UseWeapons", "false"),
            ("Untargetable", "false"),
            ("DisableScoring", "false"),
        ]),
        Group::left_out(
            "a bot does not wait until it is hit yet",
            &[("StandStillUntilHurt", "false")],
        ),
        Group::left_out("spawn groups are not converted yet", &[("SpawnGroup", "0")]),
        BOT_DETAILS,
    ],
};

/// Looks, sounds and details of what other reasons name, or of what has no effect
/// here. [`DETAILS`] reports them once for a whole scenario.
const BOT_DETAILS: Group = Group::in_model(&[
    ("WeaponsProfileNames", ""),
    ("WeaponProfileWeights", ""),
    ("AimingProfileNames", ""),
    ("WeaponSwitchTime", ""),
    ("SeeThroughWalls", ""),
    ("NoAiming", ""),
    ("AbilityUseTimer", "0.1"),
    ("UseAbilityFrequency", ""),
    ("UseAbilityFreqMinTime", ""),
    ("UseAbilityFreqMaxTime", ""),
    ("ShowLaser", ""),
    ("LaserRgb", ""),
    ("LaserAlpha", ""),
    ("RepeatDodgeProfileEntries", ""),
    ("UseMinimumRespawnTime", ""),
    ("RestartDodgeProfileTimerOnRespawn", ""),
    ("LaserRGB", ""),
    ("ResetDodgeProfileEntries", ""),
]);

/// Bots that take turns in one slot.
pub(super) static ROTATION: Kind = Kind {
    name: "Bot Rotation Profile",
    groups: &[
        Group::in_model(&[
            ("Name", ""),
            ("ProfileNames", ""),
            ("ProfileWeights", ""),
            ("Randomized", "false"),
        ]),
        Group::left_out(
            "a bot of the rotation may appear twice in a row here",
            &[("AllowRepeatEntries", "true")],
        ),
    ],
};

/// Bodies of the player and the bots.
pub(super) static CHARACTER: Kind = Kind {
    name: "Character Profile",
    groups: &[
        Group::in_model(&[
            ("Name", ""),
            ("MainBBType", "Cylindrical"),
            ("MainBBHeight", "230"),
            ("MainBBRadius", "55"),
            ("MainBBHasHead", "false"),
            ("MainBBHeadRadius", "45"),
            ("MainBBHeadOffset", "0"),
            ("HeadshotOnly", "false"),
            ("MaxHealth", "100"),
            ("HealthRegenPerSec", "0"),
            ("MinRespawnDelay", "1"),
            ("MaxRespawnDelay", "1"),
            ("InvinciblePlayer", "false"),
            ("InvincibleBots", "false"),
            ("MaxSpeed", "0"),
            ("StrafeSpeedMult", "1"),
            ("BackSpeedMult", "1"),
            ("ForwardSpeedBias", "1"),
            ("MaxCrouchSpeed", "500"),
            ("Acceleration", "9000"),
            ("Friction", "8"),
            ("BrakingFrictionFactor", "2"),
            ("BrakingDeceleration", "2048"),
            ("AirControl", "0.25"),
            ("Gravity", "3"),
            ("TerminalVelocity", "0"),
            ("StepUpHeight", "75"),
            ("JumpVelocity", ""),
            ("JumpVelocityMin", "800"),
            ("JumpVelocityMax", "800"),
            ("CanCrouch", "false"),
            ("IsFlyer", "false"),
            ("FlightVelocityUp", "800"),
            ("FlightVelocityDown", "800"),
            ("FlightAccelUp", "6000"),
            ("FlightAccelDown", "6000"),
            ("HasJetpack", "false"),
            ("JetpackThrust", "6000"),
            ("JetpackMaxZVelocity", "400"),
            ("WeaponProfileNames", ""),
            ("CameraOffset", "X=0.000 Y=0.000 Z=0.000"),
            ("SpawnOffsetMin", "X=0.000 Y=0.000 Z=0.000"),
            ("SpawnOffsetMax", "X=0.000 Y=0.000 Z=0.000"),
            ("SpawnXOffset", "0"),
            ("SpawnYOffset", "0"),
            ("VerticalSpawnOffset", "0"),
            ("BlockedSpawnRadius", "0"),
        ]),
        Group::left_out(
            "no other known game blocks spawn points by where a character looks or by its distance",
            &[("BlockSpawnFOV", "0"), ("BlockSpawnDistance", "0")],
        ),
        Group::left_out(
            "abilities are not converted yet",
            &[("AbilityProfileNames", "")],
        ),
        Group::left_out(
            "friction in the air is not converted yet",
            &[
                ("AerialFriction", "0"),
                ("UseAerialVerticalFriction", "false"),
                ("ContinuousAirFriction", "0"),
            ],
        ),
        Group::left_out(
            "extra jumps in the air are not converted yet",
            &[("AirJumpCount", "0")],
        ),
        Group::left_out(
            "bouncing off walls is not converted yet",
            &[("BounceOffWalls", "false")],
        ),
        Group::left_out(
            "movement rules of other games are not converted yet",
            &[
                ("EnableQuakeMovement", "false"),
                ("EnableQuakeJump", "false"),
                ("CanPogoJump", "false"),
                ("JumpSkipsFriction", "false"),
            ],
        ),
        Group::left_out(
            "hits count against the hitbox, not against the model",
            &[("MeshHitDetection", "false")],
        ),
        Group::left_out(
            "health for a kill or a hit is not converted yet",
            &[("HealthRegainedonkill", "0"), ("LifeStealPercent", "0")],
        ),
        Group::left_out(
            "recorded movement is not converted yet",
            &[("PlaybackOnSpawn", "")],
        ),
        Group::left_out(
            "the pause before health changes is not converted yet",
            &[("HealthRegenDelay", "0")],
        )
        .switched_by(&["HealthRegenPerSec"], ""),
        CHARACTER_DETAILS,
    ],
};

/// Looks, sounds and details of what other reasons name, or of what has no effect
/// here. [`DETAILS`] reports them once for a whole scenario.
const CHARACTER_DETAILS: Group = Group::in_model(&[
    ("CrouchHeightModifier", ""),
    ("CrouchAnimationSpeed", ""),
    ("DamageKnockbackFactor", ""),
    ("CrouchingAcceleration", ""),
    ("CanCrouchInAir", ""),
    ("CrouchInAirRaisesFeet", ""),
    ("CanJumpFromCrouch", ""),
    ("EnemyBodyColor", ""),
    ("EnemyBodyColorOnHit", ""),
    ("EnemyBodyColorOnLookAt", ""),
    ("EnemyHeadColor", ""),
    ("EnemyHeadColorOnHit", ""),
    ("EnemyHeadColorOnLookAt", ""),
    ("TeamBodyColor", ""),
    ("TeamHeadColor", ""),
    ("MainBBHide", ""),
    ("ProjBBType", ""),
    ("ProjBBHeight", ""),
    ("ProjBBRadius", ""),
    ("ProjBBHasHead", ""),
    ("ProjBBHeadRadius", ""),
    ("ProjBBHeadOffset", ""),
    ("ProjBBHide", ""),
    ("BlockSelfDamage", ""),
    ("BlockTeamDamage", ""),
    ("JetpackActivationDelay", ""),
    ("JetpackFullFuelTime", ""),
    ("JetpackFuelIncPerSec", ""),
    ("JetpackFuelRegensInAir", ""),
    ("JetpackAirControlWithThrust", ""),
    ("AirJumpVelocity", ""),
    ("HideWeapon", ""),
    ("AerialVerticalTurningFriction", ""),
    ("AerialVerticalBreakingFriction", ""),
    ("RespawnInvulnTime", ""),
    ("RespawnAnimationDuration", ""),
    ("AllowBufferedJumps", ""),
    ("LeanAngle", ""),
    ("LeanDisplacement", ""),
    ("AirJumpExtraControl", ""),
    ("JumpSpeedPenaltyDuration", ""),
    ("JumpSpeedPenaltyPercent", ""),
    ("ThirdPersonCamera", ""),
    ("TPSArmLength", ""),
    ("TPSOffset", ""),
    ("CharacterModel", ""),
    ("CharacterSkin", ""),
    ("InvertBlockedSpawn", ""),
    ("ViewBobTime", ""),
    ("ViewBobAngleAdjustment", ""),
    ("ViewBobCameraZOffset", ""),
    ("ViewBobAffectsShots", ""),
    ("FlightObeysPitch", ""),
    ("IsFlyUpOnJumpAndCrouch", ""),
    ("DisableCharacterCollision", ""),
    ("AbilityGlobalCooldown", ""),
    ("BlockAbilityOnStartDuration", ""),
    ("DragCoefficient", ""),
    ("AmmoRegainedOnKill", ""),
    ("ContinuousGroundFriction", ""),
    ("ScaledGroundAcceleration", ""),
    ("ScaledAirAcceleration", ""),
    ("MaxAirSpeed", ""),
    ("StopSpeed", ""),
    ("StopSpeedThreshold", ""),
    ("ClampVelocityToInputSpeed", ""),
    ("KtJump", ""),
    ("MovementPhysicsTickInterval", ""),
    ("MovementPhysicsTickEnabled", ""),
    ("TeamGlowUpHead", ""),
    ("TeamGlowUpBody", ""),
    ("EnemyGlowUpHead", ""),
    ("EnemyGlowUpBody", ""),
    ("EnemyGlowUpHeadOnHit", ""),
    ("EnemyGlowUpBodyOnHit", ""),
    ("EnemyGlowUpHeadOnLookAt", ""),
    ("EnemyGlowUpBodyOnLookAt", ""),
    ("PlaybackOptions.PlaybackMode", ""),
    ("PlaybackOptions.OverrideRotation", ""),
    ("PlaybackOptions.OverrideAbilities", ""),
    ("PlaybackOptions.OverrideWeapons", ""),
    ("PlaybackOptions.OverrideMovement", ""),
    ("PlaybackOptions.OverrideDodgeTime", ""),
    ("PlaybackOptions.LoopUponCompletion", ""),
    ("PlaybackOptions.BreakToInputMode", ""),
    ("MovementType", ""),
    ("AirAcceleration", ""),
]);

/// Melee abilities, of which only the pushes matter.
pub(super) static MELEE: Kind = Kind {
    name: "Melee Ability Profile",
    groups: &[Group::in_model(&[
        ("Name", ""),
        ("HurtboxRadius", "275"),
        ("AIReuseTimer", "0.01"),
        ("DelayAfterUse", "0.01"),
        ("AbilityDuration", "0.01"),
        ("ChargeTimer", "0.01"),
        ("FlatKnockbackHorizontal", "0"),
        ("FlatKnockbackHorizontalMin", "0"),
        ("FlatKnockbackVertical", "0"),
        ("FlatKnockbackVerticalMin", "0"),
    ])],
};

/// Movement of bots.
pub(super) static DODGE: Kind = Kind {
    name: "Dodge Profile",
    groups: &[
        Group::in_model(&[
            ("Name", ""),
            ("ToggleLeftRight", "true"),
            ("ToggleForwardBack", "false"),
            ("MinLRTimeChange", "0.2"),
            ("MaxLRTimeChange", "0.5"),
            ("MinFBTimeChange", "0.2"),
            ("MaxFBTimeChange", "0.5"),
            ("LeftStrafeTimeMult", "1"),
            ("RightStrafeTimeMult", "1"),
            ("ForwardTimeMult", "1"),
            ("BackTimeMult", "1"),
            ("StrafeSwapMinPause", "0"),
            ("StrafeSwapMaxPause", "0"),
            ("ToggleUpDownMinTime", "0.2"),
            ("ToggleUpDownMaxTime", "0.5"),
            ("UpDownSwapPauseMinTime", "0"),
            ("UpDownSwapPauseMaxTime", "0"),
            ("JumpFrequency", "0"),
            ("MinJumpTime", "0.3"),
            ("MaxJumpTime", "0.6"),
            ("CrouchInAirFrequency", "0"),
            ("CrouchOnGroundFrequency", "0"),
            ("MinCrouchTime", "0.3"),
            ("MaxCrouchTime", "0.6"),
            ("AlterateJumpCrouchInput", "false"),
            ("MinTargetDistance", "0"),
            ("MaxTargetDistance", "100000"),
            ("InitialLeftRightStrafeResetBehavior", "InitialSpawn"),
            ("InitialForwardBackStrafeResetBehavior", "InitialSpawn"),
            ("BlockedMovementPercent", "0.5"),
            ("BlockedMovementReactionMin", "0.125"),
            ("BlockedMovementReactionMax", "0.2"),
            ("CounterStrafeOnCollision", "false"),
        ]),
        Group::left_out(
            "reactions of a bot to damage are not converted yet",
            &[
                ("DamageReactionChangesDirection", "false"),
                ("DamageReactionChangesFB", "false"),
                ("DamageReactionTriggersProfileChange", "false"),
            ],
        ),
        Group::left_out(
            "reactions of a bot to what it sees are not converted yet",
            &[("LOSReactType", "None"), ("LOSReactKillBot", "false")],
        ),
        Group::left_out(
            "a bot does not react to the player's movement yet",
            &[("TargetStrafeOverride", "Ignore")],
        ),
        Group::left_out(
            "paths along waypoints are not converted yet",
            &[("WaypointLogic", "Ignore")],
        ),
        Group::left_out(
            "recorded movement is not converted yet",
            &[("PlaybackProfile", "")],
        ),
        Group::left_out(
            "the time that a single movement pattern takes is not converted yet",
            &[
                ("MinProfileChangeTime", "0"),
                ("MaxProfileChangeTime", "0"),
                ("CooldownTime", "0"),
            ],
        ),
        DODGE_DETAILS,
    ],
};

/// Looks, sounds and details of what other reasons name, or of what has no effect
/// here. [`DETAILS`] reports them once for a whole scenario.
const DODGE_DETAILS: Group = Group::in_model(&[
    ("DamageReactionChanceToIgnore", ""),
    ("DamageReactionMinimumDelay", ""),
    ("DamageReactionMaximumDelay", ""),
    ("DamageReactionCooldown", ""),
    ("DamageReactionThreshold", ""),
    ("DamageReactionResetTimer", ""),
    ("TargetStrafeMinDelay", ""),
    ("TargetStrafeMaxDelay", ""),
    ("WaypointTurnRate", ""),
    ("MinTimeBeforeShot", ""),
    ("MaxTimeBeforeShot", ""),
    ("IgnoreShotChance", ""),
    ("LOSReactInitMin", ""),
    ("LOSReactInitMax", ""),
    ("LOSReactChanceIgnore", ""),
    ("LOSReactCooldownTime", ""),
    ("LOSReactDurationMin", ""),
    ("LOSReactDurationMax", ""),
    ("LOSReactKillBotTimerMin", ""),
    ("LOSReactKillBotTimerMax", ""),
    ("InitialForwardMovementState", ""),
    ("InitialRightMovementState", ""),
    ("PlaybackOptions.PlaybackMode", ""),
    ("PlaybackOptions.OverrideRotation", ""),
    ("PlaybackOptions.OverrideAbilities", ""),
    ("PlaybackOptions.OverrideWeapons", ""),
    ("PlaybackOptions.OverrideMovement", ""),
    ("PlaybackOptions.OverrideDodgeTime", ""),
    ("PlaybackOptions.LoopUponCompletion", ""),
    ("PlaybackOptions.BreakToInputMode", ""),
]);

/// Weapons.
pub(super) static WEAPON: Kind = Kind {
    name: "Weapon Profile",
    groups: &[
        Group::in_model(&[
            ("Name", ""),
            ("Type", "Hitscan"),
            ("Category", "FullyAuto"),
            ("ShotsPerClick", "1"),
            ("DamagePerShot", "1"),
            ("HeadshotCapable", "false"),
            ("HeadshotMultiplier", "2"),
            ("TimeBetweenShots", "0.05"),
            ("MagazineMax", "0"),
            ("AmmoPerShot", "1"),
            ("ReloadTimeFromEmpty", "0.5"),
            ("AmmoReloadedOnKill", "0"),
            ("MaxHitscanRange", "100000"),
            ("DamageFalloffStartDistance", "100000"),
            ("DamageFalloffStopDistance", "100000"),
            ("DamageAtMaxRange", ""),
            ("MuzzleVelocityMin", ""),
            ("MuzzleVelocityMax", ""),
            ("GravityScale", "1"),
            ("ProjectileEnemyHitRadius", "1"),
            ("Explosive", "false"),
            ("Radius", "0"),
            ("SpreadSSH", ""),
            ("SpreadMSH", ""),
            ("CircularSpread", "true"),
            ("MinRecoilUp", "0"),
            ("MaxRecoilUp", "0"),
            ("MinRecoilHoriz", "0"),
            ("MaxRecoilHoriz", "0"),
            ("RecoilAutoReset", "false"),
        ]),
        Group::left_out(
            "burst fire is not converted yet",
            &[("IsBurstWeapon", "false")],
        ),
        Group::left_out(
            "a delay before or after a shot is not converted yet",
            &[("DelayBeforeShot", "0"), ("DelayAfterShooting", "0")],
        ),
        Group::left_out(
            "the second weapon that shoots too is not converted yet",
            &[("AlsoShoot", ""), ("ADSShoot", "")],
        ),
        Group::left_out(
            "aiming down sights is not converted yet",
            &[("CanAimDownSight", "false")],
        ),
        Group::left_out(
            "aim assistance is not converted yet",
            &[
                ("AAMode", "0"),
                ("TriggerBotEnabled", "false"),
                ("StickyLock", "false"),
                ("HeadLock", "false"),
            ],
        ),
        Group::left_out(
            "recoil that differs for each shot is not converted yet",
            &[("UsePerShotRecoil", "false")],
        ),
        Group::left_out(
            "spread that differs for each bullet is not converted yet",
            &[("UsePerBulletSpread", "false")],
        ),
        Group::left_out(
            "shots through a bot are not converted yet",
            &[("Pierces", "false")],
        ),
        Group::left_out(
            "knockback is not converted yet",
            &[
                ("KnockbackFactor", "0"),
                ("KnockbackFactorAir", "0"),
                ("FlatKnockbackHorizontal", "0"),
                ("FlatKnockbackHorizontalMin", "0"),
                ("FlatKnockbackVertical", "0"),
                ("FlatKnockbackVerticalMin", "0"),
            ],
        ),
        Group::left_out(
            "slowing down what is hit is not converted yet",
            &[("StunDuration", "0"), ("TaggingDuration", "0")],
        ),
        Group::left_out(
            "how a weapon changes the player's speed or view is not converted yet",
            &[
                ("AccelSpeedModifier", "1"),
                ("MaxSpeedModifier", "1"),
                ("AimPunchAmount", "0"),
            ],
        ),
        Group::left_out(
            "reloading bullet by bullet is not converted yet",
            &[("UseIncReload", "false")],
        ),
        Group::left_out(
            "how projectiles bounce, home in or take on the player's speed is not converted yet",
            &[
                ("BounceOffWorld", "false"),
                ("HomingProjectileAcceleration", "0"),
                ("InheritOwnerVelocity", "0"),
                ("ProjectileAcceleration", "0"),
            ],
        )
        .switched_by(&["Type"], ""),
        WEAPON_DETAILS,
    ],
};

/// Looks, sounds and details of what other reasons name, or of what has no effect
/// here. [`DETAILS`] reports them once for a whole scenario.
const WEAPON_DETAILS: Group = Group::in_model(&[
    ("BurstShotCount", ""),
    ("TimeBetweenBursts", ""),
    ("ChargeStartDamage", ""),
    ("ChargeStartVelocity", ""),
    ("ChargeTimeToAutoRelease", ""),
    ("ChargeTimeToCap", ""),
    ("OriginOffset", ""),
    ("MaxTravelTime", ""),
    ("CooldownType", ""),
    ("ReloadTimeFromPartial", ""),
    ("CooldownTimer", ""),
    ("MaxCharges", ""),
    ("ProjectileGraphic", ""),
    ("VisualLifetime", ""),
    ("DamageAtCenter", ""),
    ("DamageAtEdge", ""),
    ("SelfDamageMultiplier", ""),
    ("ExplodesOnContactWithEnemy", ""),
    ("DelayAfterEnemyContact", ""),
    ("ExplodesOnContactWithWorld", ""),
    ("DelayAfterWorldContact", ""),
    ("ExplodesOnNextAttack", ""),
    ("DelayAfterSpawn", ""),
    ("BlockedByWorld", ""),
    ("ClearAttackersOnSelfDmg", ""),
    ("BounceFactor", ""),
    ("BounceCount", ""),
    ("SpreadSSA", ""),
    ("SpreadSCA", ""),
    ("SpreadMSA", ""),
    ("SpreadMCA", ""),
    ("SpreadSCH", ""),
    ("SpreadMCH", ""),
    ("FirstShotRecoilMult", ""),
    ("TimeToRecoilPeak", ""),
    ("TimeToRecoilReset", ""),
    ("ProjectileWorldHitRadius", ""),
    ("ADSZoomSensFactor", ""),
    ("ADSMoveFactor", ""),
    ("ADSStartDelay", ""),
    ("AAPreferClosestPlayer", ""),
    ("AAAlpha", ""),
    ("AAMaxSpeed", ""),
    ("AADeadZone", ""),
    ("AAFOV", ""),
    ("AANeedsLOS", ""),
    ("TrackHorizontal", ""),
    ("TrackVertical", ""),
    ("AABlocksMouse", ""),
    ("AAOffTimer", ""),
    ("AABackOnTimer", ""),
    ("TriggerBotDelay", ""),
    ("TriggerBotFOV", ""),
    ("VerticalOffset", ""),
    ("DisableLockOnKill", ""),
    ("ShootSoundCooldown", ""),
    ("HitSoundCooldown", ""),
    ("ShootSound", ""),
    ("HitscanVisualOffset", ""),
    ("ADSBlocksShooting", ""),
    ("ShootingBlocksADS", ""),
    ("RecoilNegatable", ""),
    ("DecalType", ""),
    ("DecalSize", ""),
    ("BeamTracksCrosshair", ""),
    ("ChargeMoveSpeedModifier", ""),
    ("PSRLoopStartIndex", ""),
    ("PSRViewRecoilTracking", ""),
    ("PSRCapUp", ""),
    ("PSRCapRight", ""),
    ("PSRCapLeft", ""),
    ("PSRTimeToPeak", ""),
    ("PSRResetDegreesPerSec", ""),
    ("SpreadStationaryVelocity", ""),
    ("PassiveCharging", ""),
    ("BurstFullyAuto", ""),
    ("HitscanRadius", ""),
    ("HitscanVisualRadius", ""),
    ("TaggingMaxFactor", ""),
    ("TaggingHitFactor", ""),
    ("RecoilCrouchScale", ""),
    ("RecoilADSScale", ""),
    ("PSRCrouchScale", ""),
    ("PSRADSScale", ""),
    ("AccelIncludeVertical", ""),
    ("AimPunchResetTime", ""),
    ("AimPunchCooldown", ""),
    ("AimPunchHeadshotOnly", ""),
    ("AimPunchCosmeticOnly", ""),
    ("MinimumDecelVelocity", ""),
    ("PSRManualNegation", ""),
    ("PSRAutoReset", ""),
    ("AimPunchUpTime", ""),
    ("CancelReloadOnKill", ""),
    ("ADSScope", ""),
    ("ADSFOVOverride", ""),
    ("ADSAllowUserOverrideFOV", ""),
    ("HitscanGraphicOriginAtWeapon", ""),
    ("ProjectileGraphicOriginAtWeapon", ""),
    ("IsChargeWeapon", ""),
    ("ForceFirstPersonInADS", ""),
    ("ZoomBlockedInAir", ""),
    ("ADSCameraOffsetX", ""),
    ("ADSCameraOffsetY", ""),
    ("ADSCameraOffsetZ", ""),
    ("QuickSwitchTime", ""),
    ("WeaponModel", ""),
    ("WeaponAnimation", ""),
    ("IncReloadStartupTime", ""),
    ("IncReloadLoopTime", ""),
    ("IncReloadAmmoPerLoop", ""),
    ("IncReloadEndTime", ""),
    ("IncReloadCancelWithShoot", ""),
    ("WeaponSkin", ""),
    ("ProjectileVisualOffset", ""),
    ("SpreadDecayDelay", ""),
    ("ReloadBeforeRecovery", ""),
    ("3rdPersonWeaponModel", ""),
    ("3rdPersonWeaponSkin", ""),
    ("ParticleMuzzleFlash", ""),
    ("ParticleWallImpact", ""),
    ("ParticleBodyImpact", ""),
    ("ParticleProjectileTrail", ""),
    ("ParticleHitscanTrace", ""),
    ("ParticleMuzzleFlashScale", ""),
    ("ParticleWallImpactScale", ""),
    ("ParticleBodyImpactScale", ""),
    ("ParticleProjectileTrailScale", ""),
    ("ADSFOVScale", ""),
    ("ADSCustomFOVAspectX", ""),
    ("ADSCustomFOVAspectY", ""),
    ("ADSCustomFOVScale", ""),
    ("ADSResetsCharge", ""),
    ("ADSZoomInDuration", ""),
    ("ADSZoomOutDuration", ""),
    ("ADSFOVScaleString", ""),
    ("FullyAutomatic", ""),
    ("DelayBeforePassiveCharge", ""),
    ("BaseChargeRecoilFactor", ""),
    ("ADSZoomDelay", ""),
    ("HitscanVisualEffect", ""),
    ("WallParticleEffect", ""),
    ("HitParticleEffect", ""),
    ("ProjectileTrail", ""),
    ("ADSZoomFactor", ""),
]);
