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

/// Reason for the abilities of characters that are lost.
pub(super) const ABILITIES: &str = "abilities are not converted yet";

/// Settings that may be negative. All other numbers must not be.
const SIGNED: [&str; 14] = [
    "HealthRegenPerSec",
    "MainBBHeadOffset",
    "SpawnXOffset",
    "SpawnYOffset",
    "VerticalSpawnOffset",
    "MinRecoilHoriz",
    "KnockbackFactor",
    "KnockbackFactorAir",
    "FlatKnockbackHorizontal",
    "FlatKnockbackHorizontalMin",
    "FlatKnockbackVertical",
    "FlatKnockbackVerticalMin",
    "MainVelocity",
    "UpVelocity",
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
            ("StandStillUntilHurt", "false"),
            ("UseWeapons", "false"),
            ("DisableScoring", "false"),
        ]),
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
    ("UseAbilityFrequency", "1"),
    ("UseAbilityFreqMinTime", "0.3"),
    ("UseAbilityFreqMaxTime", "0.6"),
    ("ShowLaser", ""),
    ("LaserRgb", ""),
    ("LaserAlpha", ""),
    ("RepeatDodgeProfileEntries", ""),
    ("UseMinimumRespawnTime", ""),
    ("RestartDodgeProfileTimerOnRespawn", ""),
    ("LaserRGB", ""),
    ("ResetDodgeProfileEntries", ""),
    ("Untargetable", "false"),
]);

/// Bots that take turns in one slot.
pub(super) static ROTATION: Kind = Kind {
    name: "Bot Rotation Profile",
    groups: &[Group::in_model(&[
        ("Name", ""),
        ("ProfileNames", ""),
        ("ProfileWeights", ""),
        ("Randomized", "false"),
        ("AllowRepeatEntries", "true"),
    ])],
};

/// Bodies of the player and the bots.
pub(super) static CHARACTER: Kind = Kind {
    name: "Character Profile",
    groups: &[
        Group::in_model(&[
            ("Name", ""),
            ("MainBBType", "Cylindrical"),
            ("MainBBHeight", "230"),
            ("MainBBRadius", "50"),
            ("MainBBHasHead", "true"),
            ("MainBBHeadRadius", "45"),
            ("MainBBHeadOffset", "0"),
            ("HeadshotOnly", "false"),
            ("MaxHealth", "300"),
            ("HealthRegenPerSec", "0"),
            ("HealthRegenDelay", "0"),
            ("DamageKnockbackFactor", "4"),
            ("MinRespawnDelay", "1"),
            ("MaxRespawnDelay", "5"),
            ("InvinciblePlayer", "false"),
            ("InvincibleBots", "false"),
            ("MaxSpeed", "1000"),
            ("StrafeSpeedMult", "1"),
            ("BackSpeedMult", "1"),
            ("ForwardSpeedBias", "1"),
            ("MaxCrouchSpeed", "500"),
            ("Acceleration", "16000"),
            ("Friction", "8"),
            ("BrakingFrictionFactor", "2"),
            ("BrakingDeceleration", "2048"),
            ("AirControl", "0.25"),
            ("AerialFriction", "0"),
            ("Gravity", "3"),
            ("TerminalVelocity", "0"),
            ("StepUpHeight", "75"),
            ("JumpVelocity", ""),
            ("JumpVelocityMin", "800"),
            ("JumpVelocityMax", "800"),
            ("AirJumpCount", "0"),
            ("AirJumpVelocity", "800"),
            ("CanPogoJump", "false"),
            ("CanCrouch", "true"),
            ("CanCrouchInAir", "true"),
            ("CanJumpFromCrouch", "false"),
            ("CrouchHeightModifier", "0.5"),
            ("CrouchAnimationSpeed", "1"),
            ("CrouchingAcceleration", ""),
            ("IsFlyer", "false"),
            ("FlightVelocityUp", "800"),
            ("FlightVelocityDown", "800"),
            ("FlightAccelUp", "800"),
            ("FlightAccelDown", "800"),
            ("HasJetpack", "false"),
            ("JetpackThrust", "4000"),
            ("JetpackMaxZVelocity", "400"),
            ("WeaponProfileNames", ""),
            ("CameraOffset", "X=0.000 Y=0.000 Z=0.000"),
            ("SpawnOffsetMin", "X=0.000 Y=0.000 Z=0.000"),
            ("SpawnOffsetMax", "X=0.000 Y=0.000 Z=0.000"),
            ("SpawnXOffset", "0"),
            ("SpawnYOffset", "0"),
            ("VerticalSpawnOffset", "0"),
            ("BlockedSpawnRadius", "0"),
            ("BlockSpawnFOV", "0"),
            ("BlockSpawnDistance", "0"),
            ("InvertBlockedSpawn", "false"),
        ]),
        Group::left_out(ABILITIES, &[("AbilityProfileNames", "")]),
        Group::left_out(
            "bouncing off walls is not converted yet",
            &[("BounceOffWalls", "false")],
        ),
        Group::left_out(
            "movement rules of other games are not converted yet",
            &[
                ("EnableQuakeMovement", "false"),
                ("EnableQuakeJump", "false"),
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
        CHARACTER_DETAILS,
    ],
};

/// Looks, sounds and details of what other reasons name, or of what has no effect
/// here. [`DETAILS`] reports them once for a whole scenario.
const CHARACTER_DETAILS: Group = Group::in_model(&[
    ("CrouchInAirRaisesFeet", ""),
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
    ("HideWeapon", ""),
    ("UseAerialVerticalFriction", ""),
    ("ContinuousAirFriction", ""),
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

/// Movement abilities, of which only dashes are converted.
pub(super) static DASH: Kind = Kind {
    name: "Movement Ability Profile",
    groups: &[
        Group::in_model(&[
            ("Name", ""),
            ("AbilityDuration", "0"),
            ("MainVelocity", "0"),
            ("MainVelocitySetToMovementKeys", "true"),
            ("MainVelocityCanGoVertical", "false"),
            ("UpVelocity", "0"),
            ("EndVelocityFactor", "1"),
            ("LockDirectionForDuration", "true"),
            ("MaxCharges", "1"),
            ("ChargesOnSpawn", "1"),
            ("ChargeTimer", "3"),
            ("DelayAfterUse", "0"),
            ("AIReuseTimer", "1"),
            ("AIUseInCombat", "true"),
            ("AIUseOutOfCombat", "false"),
            ("AIUseOnGround", "true"),
            ("AIUseInAir", "true"),
            ("AIMinSelfHealth", "0"),
            ("AIMaxSelfHealth", "100"),
            ("AIMinTargHealth", "0"),
            ("AIMaxTargHealth", "100"),
            ("AIMinTargDist", "0"),
            ("AIMaxTargDist", "2000"),
            ("AIMaxTargFOV", "15"),
            ("AIDamageReaction", "false"),
            ("AIDamageReactionIgnoreChance", "0"),
        ]),
        DASH_DETAILS,
    ],
};

/// What hardly matters for the dash of a bot, or what the reason for hits already names. [`DETAILS`]
/// reports it once for a whole scenario.
const DASH_DETAILS: Group = Group::in_model(&[
    ("ChargesRefundedOnKill", ""),
    ("FullyAuto", ""),
    ("NegateGravityForDuration", ""),
    ("Hurtbox", ""),
    ("HurtboxRadius", ""),
    ("HurtboxDamage", ""),
    ("HurtboxGroundKnockbackFactor", ""),
    ("HurtboxAirKnockbackFactor", ""),
    ("AbilityBlocksTurning", ""),
    ("AbilityBlocksMovement", ""),
    ("AbilityBlocksAttack", ""),
    ("AttackCancelsAbility", ""),
    ("AbilityReloadsWeapon", ""),
    ("HealthRestore", ""),
    ("AIDamageReactionMinDelay", ""),
    ("AIDamageReactionMaxDelay", ""),
    ("AIDamageReactionCooldown", ""),
    ("AIDamageReactionThreshold", ""),
    ("AIDamageReactionResetTimer", ""),
    ("CancelDashOnGreaterThan45Collisions", ""),
    ("CancelDashVelocityFactor", ""),
]);

/// Movement of bots.
pub(super) static DODGE: Kind = Kind {
    name: "Dodge Profile",
    groups: &[
        Group::in_model(&[
            ("Name", ""),
            ("ToggleLeftRight", "true"),
            ("ToggleForwardBack", "true"),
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
            ("JumpFrequency", "0.02"),
            ("MinJumpTime", "0.3"),
            ("MaxJumpTime", "0.6"),
            ("CrouchInAirFrequency", "0"),
            ("CrouchOnGroundFrequency", "0"),
            ("MinCrouchTime", "0.3"),
            ("MaxCrouchTime", "0.6"),
            ("AlterateJumpCrouchInput", "false"),
            ("MinTargetDistance", "250"),
            ("MaxTargetDistance", "1000"),
            ("InitialLeftRightStrafeResetBehavior", "InitialSpawn"),
            ("InitialForwardBackStrafeResetBehavior", "InitialSpawn"),
            ("BlockedMovementPercent", "0.5"),
            ("BlockedMovementReactionMin", "0.125"),
            ("BlockedMovementReactionMax", "0.2"),
            ("CounterStrafeOnCollision", "false"),
            ("MinProfileChangeTime", "0"),
            ("MaxProfileChangeTime", "0"),
            ("DamageReactionChangesDirection", "true"),
            ("DamageReactionChangesFB", "false"),
            ("DamageReactionTriggersProfileChange", "false"),
            ("DamageReactionChanceToIgnore", "0.5"),
            ("DamageReactionMinimumDelay", "0.125"),
            ("DamageReactionMaximumDelay", "0.25"),
            ("DamageReactionCooldown", "1"),
            ("DamageReactionThreshold", "0"),
            ("DamageReactionResetTimer", "0"),
        ]),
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
            "the cooldown of a movement pattern is not converted yet",
            &[("CooldownTime", "0")],
        ),
        DODGE_DETAILS,
    ],
};

/// Looks, sounds and details of what other reasons name, or of what has no effect
/// here. [`DETAILS`] reports them once for a whole scenario.
const DODGE_DETAILS: Group = Group::in_model(&[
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
            ("DamagePerShot", "20"),
            ("HeadshotCapable", "true"),
            ("HeadshotMultiplier", "2"),
            ("TimeBetweenShots", "0.5"),
            ("MagazineMax", "30"),
            ("AmmoPerShot", "1"),
            ("ReloadTimeFromEmpty", "1"),
            ("AmmoReloadedOnKill", "0"),
            ("MaxHitscanRange", "100000"),
            ("DamageFalloffStartDistance", "100000"),
            ("DamageFalloffStopDistance", "100000"),
            ("DamageAtMaxRange", "20"),
            ("MuzzleVelocityMin", "X=3000.000 Y=0.000 Z=0.000"),
            ("MuzzleVelocityMax", "X=3000.000 Y=0.000 Z=0.000"),
            ("GravityScale", "1"),
            ("ProjectileEnemyHitRadius", "1"),
            ("Explosive", "false"),
            ("Radius", "500"),
            ("DamageAtCenter", "100"),
            ("DamageAtEdge", "40"),
            ("SelfDamageMultiplier", "0.5"),
            ("ExplodesOnContactWithEnemy", "true"),
            ("SpreadSSH", ""),
            ("SpreadMSH", ""),
            ("CircularSpread", "false"),
            ("MinRecoilUp", "0"),
            ("MaxRecoilUp", "0"),
            ("MinRecoilHoriz", "0"),
            ("MaxRecoilHoriz", "0"),
            ("RecoilAutoReset", "false"),
            ("KnockbackFactor", "4"),
            ("KnockbackFactorAir", "4"),
            ("FlatKnockbackHorizontal", "0"),
            ("FlatKnockbackHorizontalMin", "0"),
            ("FlatKnockbackVertical", "0"),
            ("FlatKnockbackVerticalMin", "0"),
            ("StunDuration", "0"),
            ("TaggingDuration", "0"),
            ("TaggingHitFactor", "1"),
            ("TaggingMaxFactor", "1"),
            ("AccelSpeedModifier", "1"),
            ("MaxSpeedModifier", "1"),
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
    ("AimPunchAmount", ""),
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

/// Tests with the recorded tables.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::kovaaks::profiles::vector;
    use crate::games::kovaaks::recorded::{Finding, Table, compare, compare_equal};

    /// Settings that the game sets to 0 first, and then to what its file `ProfileDefaults` has.
    const REPLACED: [&str; 3] = ["BackSpeedMult", "ForwardSpeedBias", "StrafeSpeedMult"];

    /// A key that a file leaves out has the value of the game.
    #[test]
    fn missing_keys_have_the_defaults_of_the_game() {
        Table::read("reader_defaults").check(&[], 3, |row| {
            let kinds = [&CHARACTER, &DODGE].into_iter();
            let mut kinds = kinds.filter(|kind| kind.name == row.text("section"));
            let settings = kinds.next().expect("the kind is known").read(None);
            let key = row.text("key");
            if REPLACED.contains(&key) {
                Finding::NoRule
            } else if row.numbers("value").len() == 3 {
                compare(&vector(settings.text(key)).axes(), &row.numbers("value"))
            } else {
                compare_equal(settings.number(key), Some(row.number("value")))
            }
        });
    }
}
