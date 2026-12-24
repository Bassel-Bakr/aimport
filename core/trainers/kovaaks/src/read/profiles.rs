//! Reads the player, the bots and the weapons from the profile sections of a
//! KovaaKs scenario (docs/kovaaks-sce-format.md, sections 3.4 and 4.2 to 4.6).

/// Tests with the recorded tables.
#[cfg(test)]
mod tests;

use crate::OUT_OF_REACH;
use crate::common::ability::{ROUNDING, SHORTEST_TRY, tries_after};
use crate::file::format::Section;
use crate::file::kinds::{MELEE, WEAPON};
use crate::file::names::{split_extension, split_names};
use crate::file::profiles::Profiles;
use crate::file::text::parse_vector;
use crate::weapon::{aiming, backfire};
use contracts::model::profiles::{
    Change, Falloff, Knockback, Magazine, Projectile, Push, Range, Reaction, Recoil, Slowdown,
    Spread, Weapon,
};
use contracts::model::{HitDamage, Sourced};
use support::settings::{Settings, parse_number, parse_signed};

/// Time in seconds of one frame in the game. Players decide about it, and many who train to aim have
/// a screen for 240 frames in a second.
const PLAYED_FRAME: f64 = 1.0 / 240.0;

/// Distance in cm that a projectile must be able to fly, so that it can hit anybody.
const NEAREST: f64 = 100.0;

/// Part of the time between two shots that the time of another weapon may differ by without being a loss.
const SAME_PAUSE: f64 = 0.2;

/// Reason for a weapon that only shoots in the sights.
const NO_SIGHTS: &str = "it also shoots without aiming down the sights";

/// Reason for two weapons that become one.
const TOGETHER: &str = "it and the weapon that shoots with it are one, so a shot counts as one hit";

/// Distance in centimetres that a shot without a flight must reach to hit anybody.
const NO_REACH: f64 = 1.0;

/// Tells whether a weapon hits nobody: what it shoots does not fly, does not explode, and does not
/// reach far enough.
pub(crate) fn reaches_nobody(weapon: &Settings) -> bool {
    let flies = weapon.text("Type").eq_ignore_ascii_case("Projectile");
    let reach = weapon.number("MaxHitscanRange").unwrap_or_default();
    !flies && !weapon.flag("Explosive") && reach < NO_REACH
}

/// Reads the pushes of a melee ability, if it has any. They reach all that touches a ball
/// right in front of the bot (docs/porting-followup.md, C-010).
pub(crate) fn push(ability: &Settings, bot: &Settings, body: &Settings) -> Option<Push> {
    let number = |settings: &Settings, key| settings.number(key).unwrap_or_default();
    let upward = ability.range("FlatKnockbackVerticalMin", "FlatKnockbackVertical");
    let sideways = ability.range("FlatKnockbackHorizontalMin", "FlatKnockbackHorizontal");
    let interval = push_interval(ability, bot);
    let push = Push {
        up: upward.mean() / interval,
        aside: Range::new(sideways.min / interval, sideways.max / interval),
        reach: number(body, "MainBBRadius") + 2.0 * number(ability, "HurtboxRadius"),
    };
    (push.up != 0.0 || push.aside != Range::default()).then_some(push)
}

/// Returns the time between two uses of an ability. A bot uses it at its first try after
/// the other timers have ended.
fn push_interval(ability: &Settings, bot: &Settings) -> f64 {
    let number = |key| ability.number(key).unwrap_or_default();
    let step = bot.number("AbilityUseTimer").unwrap_or_default();
    let step = step.max(SHORTEST_TRY);
    let timers = ["AIReuseTimer", "DelayAfterUse", "AbilityDuration"].map(number);
    let blocked = timers.into_iter().fold(0.0, f64::max);
    let charge = (number("ChargeTimer") / step - ROUNDING).ceil();
    step * tries_after(blocked, step).max(charge)
}

/// Reads how a bot reacts to hits, if it does that more than once and it can show
/// (docs/porting-followup.md, C-014).
pub(crate) fn reaction(profile: &Settings) -> Option<Reaction> {
    let number = |key| profile.number(key).unwrap_or_default();
    let reaction = Reaction {
        change: change_by_hits(profile)?,
        chance: 1.0 - number("DamageReactionChanceToIgnore").min(1.0),
        delay: profile.range("DamageReactionMinimumDelay", "DamageReactionMaximumDelay"),
        cooldown: number("DamageReactionCooldown"),
        damage: number("DamageReactionThreshold"),
        memory: number("DamageReactionResetTimer"),
    };
    (reaction.chance > 0.0 && reaction.cooldown > 0.0).then_some(reaction)
}

/// Reads what hits make a bot do. Only the first of several switches counts, and a change of the
/// profile needs the one for the direction too.
fn change_by_hits(profile: &Settings) -> Option<Change> {
    let switch = |end| profile.flag(&format!("DamageReaction{end}"));
    let strafes = profile.text("TargetStrafeOverride");
    let follows = ["Mimic", "Oppose"]
        .into_iter()
        .any(|name| strafes.eq_ignore_ascii_case(name));
    match (switch("ChangesDirection"), switch("ChangesFB")) {
        (true, _) if follows => Some(Change::Unfollow),
        (true, _) if switch("TriggersProfileChange") => Some(Change::Pattern),
        (true, _) => profile.flag("ToggleLeftRight").then_some(Change::Sideways),
        (false, true) => profile.flag("ToggleForwardBack").then_some(Change::Forward),
        (false, false) => None,
    }
}

/// Reads the recoil of a weapon with this time between its shots. A new shot drops what is left of
/// the last kick.
fn recoil(profile: &Settings, pause: f64) -> Recoil {
    let peak = profile.number("TimeToRecoilPeak").unwrap_or_default();
    let share = if peak > pause { pause / peak } else { 1.0 };
    Recoil {
        up: profile.range("MinRecoilUp", "MaxRecoilUp").times(share),
        sideways: profile
            .range("MinRecoilHoriz", "MaxRecoilHoriz")
            .times(share),
        returns: profile.flag("RecoilAutoReset"),
    }
}

/// Tells whether a weapon shoots projectiles that take time to fly.
fn is_projectile(profile: &Settings) -> bool {
    profile.text("Type").eq_ignore_ascii_case("Projectile")
}

/// Tells whether the projectiles of a weapon vanish before they can hit anybody.
fn vanishes(profile: &Settings) -> bool {
    let time = profile.get("MaxTravelTime").and_then(parse_number);
    let reach = time.map(|time| projectile(profile).speed * time);
    is_projectile(profile) && reach.is_some_and(|reach| reach < NEAREST)
}

/// Tells whether a second weapon hits the same as another one with each of its shots, so that both can become one.
fn shoot_as_one(first: &Settings, second: &Settings) -> bool {
    let pause = |profile: &Settings| profile.number("TimeBetweenShots").unwrap_or_default();
    let is_straight = |key| Growth::read(second.text(key)).last(pause(first), PLAYED_FRAME) == 0.0;
    let are_plain = [first, second].into_iter().all(|profile| {
        !is_projectile(profile)
            && !profile.flag("Explosive")
            && profile.number("ShotsPerClick").unwrap_or(1.0) <= 1.0
            && falloff(profile).is_none()
    });
    let is_ready = pause(second) <= pause(first);
    are_plain && is_ready && ["SpreadSSH", "SpreadMSH"].into_iter().all(is_straight)
}

/// Tells whether the hits of a weapon do the same as those of another one, about as often.
fn do_the_same(first: &Settings, second: &Settings) -> bool {
    let pause = |profile: &Settings| profile.number("TimeBetweenShots").unwrap_or_default();
    let hits = |profile: &Settings| {
        let bullets = profile.number("ShotsPerClick").unwrap_or(1.0).max(1.0);
        (weapon_damage(profile), knockback(profile), bullets)
    };
    let are_plain = [first, second]
        .into_iter()
        .all(|profile| !is_projectile(profile) && !profile.flag("Explosive"));
    let is_as_fast = (pause(second) - pause(first)).abs() <= pause(first) * SAME_PAUSE;
    are_plain && is_as_fast && hits(first) == hits(second)
}

/// Adds the damage and the push of a second weapon to a weapon that shoots at the same time.
fn add_weapon(weapon: &mut Weapon, second: &Settings) {
    let damage = weapon_damage(second);
    weapon.damage.body += damage.body;
    weapon.damage.head += damage.head;
    weapon.knockback = match (weapon.knockback, knockback(second)) {
        (Some(own), Some(other)) => Some(own.and(other)),
        (own, other) => own.or(other),
    };
}

/// Reads the damage of a bullet.
fn weapon_damage(profile: &Settings) -> HitDamage {
    let body = profile.number("DamagePerShot").unwrap_or_default();
    let factor = if profile.flag("HeadshotCapable") {
        profile.number("HeadshotMultiplier").unwrap_or(1.0)
    } else {
        1.0
    };
    HitDamage {
        body,
        head: body * factor,
    }
}

/// Reads how a hit pushes its target. Only a part of that depends on the damage
/// (docs/porting-followup.md, C-009).
fn knockback(profile: &Settings) -> Option<Knockback> {
    let damage = weapon_damage(profile);
    let level = ["FlatKnockbackHorizontalMin", "FlatKnockbackHorizontal"];
    let up = ["FlatKnockbackVerticalMin", "FlatKnockbackVertical"];
    let knockback = Knockback {
        ground: damage.body * profile.signed("KnockbackFactor"),
        air: damage.body * profile.signed("KnockbackFactorAir"),
        head_factor: if damage.body > 0.0 {
            damage.head / damage.body
        } else {
            1.0
        },
        level: profile.range(level[0], level[1]),
        up: profile.range(up[0], up[1]),
    };
    knockback.if_any()
}

/// Reads how a hit slows down its target. It only does that if both factors are below 1.
fn slowdown(profile: &Settings) -> Option<Slowdown> {
    let time = profile.number("TaggingDuration")?;
    let factor = profile.number("TaggingHitFactor")?;
    let least = profile.number("TaggingMaxFactor")?;
    let slows = time > 0.0 && factor < 1.0 && least < 1.0;
    slows.then_some(Slowdown::Gradual {
        factor,
        least,
        time,
    })
}

/// Reads how a weapon loses damage, if that starts within reach.
fn falloff(profile: &Settings) -> Option<Falloff> {
    let number = |key| profile.number(key).unwrap_or_default();
    let falloff = Falloff {
        start: number("DamageFalloffStartDistance"),
        end: number("DamageFalloffStopDistance"),
        damage: profile.number("DamageAtMaxRange")?,
    };
    let matters = falloff.start < OUT_OF_REACH && falloff.damage != number("DamagePerShot");
    matters.then_some(falloff)
}

/// Lists what is lost about the explosions of a weapon. They are always there at walls, and for
/// projectiles that hit a bot only with a switch (docs/porting-followup.md, C-029).
pub(crate) fn explosion_losses(
    section: Option<&Section>,
    is_invincible: bool,
) -> impl Iterator<Item = &'static str> {
    let profile = WEAPON.read(section);
    let number = |key| profile.number(key).unwrap_or_default();
    let [center, edge] = ["DamageAtCenter", "DamageAtEdge"].map(number);
    let explodes = profile.flag("Explosive") && number("Radius") > 0.0;
    let is_projectile = profile.text("Type").eq_ignore_ascii_case("Projectile");
    let hits = profile.flag("ExplodesOnContactWithEnemy");
    let hurts_player = center.max(edge) * number("SelfDamageMultiplier") > 0.0 && !is_invincible;
    let varies = [center, edge] != [number("DamagePerShot"); 2];
    let losses = [
        (
            !is_projectile,
            "its bullets do not explode, because only projectiles do",
        ),
        (is_projectile && !hits, backfire::WALL),
        (is_projectile && hurts_player, backfire::PLAYER),
        (
            is_projectile && hits && varies,
            "explosions do the same damage at any distance",
        ),
    ];
    let losses = losses.into_iter();
    losses.filter_map(move |(is_lost, loss)| (explodes && is_lost).then_some(loss))
}

/// Reads what a weapon shoots.
fn projectile(profile: &Settings) -> Projectile {
    let number = |key| profile.number(key).unwrap_or_default();
    let speeds = ["MuzzleVelocityMin", "MuzzleVelocityMax"];
    let speeds = speeds.map(|key| parse_vector(profile.text(key)).length());
    let trails = ["ParticleProjectileTrail", "ProjectileTrail"].map(|key| profile.text(key));
    Projectile {
        speed: Range::new(speeds[0], speeds[1]).mean(),
        gravity: number("GravityScale"),
        radius: number("ProjectileEnemyHitRadius"),
        explosion_radius: if profile.flag("Explosive") && profile.flag("ExplodesOnContactWithEnemy")
        {
            number("Radius")
        } else {
            0.0
        },
        has_trail: trails
            .into_iter()
            .any(|trail| !["", "None"].contains(&trail)),
    }
}

/// How the angle of a spread changes, in degrees (docs/porting-followup.md, C-003).
#[derive(Default)]
struct Growth {
    /// What each shot adds, after it has used the angle.
    per_shot: f64,
    /// What each second takes away.
    recovery: f64,
    /// Smallest angle. A negative one counts as 0.
    min: f64,
    /// Largest angle. If it is not above 0, the angle is always the smallest one.
    max: f64,
}

impl Growth {
    /// Reads the four numbers. There is no spread if one is missing or not usable.
    fn read(spread: &str) -> Self {
        let numbers = spread.split(',').take(4).map(parse_signed);
        match numbers.collect::<Option<Vec<_>>>().as_deref() {
            Some(&[per_shot, recovery, min, max]) => Self {
                per_shot,
                recovery,
                min,
                max,
            },
            _ => Self::default(),
        }
    }

    /// Returns the angle of the first shot.
    fn first(&self) -> f64 {
        self.min.max(0.0)
    }

    /// Returns the angle after many shots with this time between them. The first frame after a shot
    /// is cut off at the largest angle, so the recovery does not count in it.
    fn last(&self, pause: f64, frame: f64) -> f64 {
        let lost = self.recovery * (pause - frame).max(0.0);
        if self.max > 0.0 && self.per_shot > self.recovery * pause {
            (self.max - lost).min(self.max).max(self.first())
        } else {
            self.first()
        }
    }
}

/// Tells whether the shots of a weapon hurt or push somebody. One that the file does not have may
/// do so.
fn harms(profiles: &Profiles, name: &str) -> bool {
    profiles.section(&WEAPON, name).is_none_or(|section| {
        let profile = WEAPON.read(Some(section));
        let explodes = profile.flag("Explosive") && profile.number("DamageAtCenter") != Some(0.0);
        weapon_damage(&profile).body > 0.0 || knockback(&profile).is_some() || explodes
    })
}

/// Returns the weapon that one with these settings shoots in the sights, if its own projectiles vanish before
/// they can hit anybody (docs/porting-followup.md, C-087).
fn only_in_sights<'s>(profiles: &Profiles, profile: &Settings<'s>) -> Option<&'s str> {
    let names = split_names(profile.text("ADSShoot"));
    let name = names
        .first()
        .copied()
        .filter(|name| harms(profiles, name))?;
    let other = WEAPON.read(Some(profiles.section(&WEAPON, name)?));
    let is_only = profile.flag("CanAimDownSight") && vanishes(profile) && !vanishes(&other);
    is_only.then_some(name)
}

/// Returns the weapons that shoot together with one with these settings, if they can become a single one with
/// it, and whether any other second weapon is lost.
fn second_weapons<'a>(profiles: &Profiles<'a>, profile: &Settings) -> (Vec<Settings<'a>>, bool) {
    let read = |key: &str| {
        let names = split_names(profile.text(key)).into_iter();
        let names = names.filter(|name| harms(profiles, name));
        let read = |name| {
            profiles
                .section(&WEAPON, name)
                .map(|it| WEAPON.read(Some(it)))
        };
        names.map(read).collect::<Option<Vec<_>>>()
    };
    let together =
        read("AlsoShoot").filter(|others| others.iter().all(|other| shoot_as_one(profile, other)));
    let is_same = !profile.flag("CanAimDownSight")
        || read("ADSShoot")
            .is_some_and(|others| others.iter().all(|other| do_the_same(profile, other)));
    let is_lost = together.is_none() || !is_same;
    (together.unwrap_or_default(), is_lost)
}

/// Reads a weapon of a character with these settings.
pub(crate) fn weapon(
    profiles: &Profiles,
    name: &str,
    named_by: &[String],
    player: &Settings,
) -> Sourced<Weapon> {
    let found = profiles.find(&WEAPON, name, named_by);
    let profile = &found.value;
    if let Some(other) = only_in_sights(profiles, profile) {
        let other = weapon(profiles, other, named_by, player);
        return other.with(&found).caveat(NO_SIGHTS);
    }
    let is_projectile = is_projectile(profile);
    let number = |key| profile.number(key).unwrap_or_default();
    let shots = |key| number(key) / number("AmmoPerShot").max(1.0);
    let reach = number("MaxHitscanRange");
    let pause = number("TimeBetweenShots");
    let recoil = recoil(profile, pause);
    let has_recoil = recoil.up != Range::default() || recoil.sideways != Range::default();
    let growths = |keys: [&str; 2]| keys.map(|key| Growth::read(profile.text(key)));
    let angles = |growths: &[Growth; 2]| growths.each_ref().map(|it| it.last(pause, PLAYED_FRAME));
    let upright = growths(["SpreadSSH", "SpreadMSH"]);
    let [standing, moving] = angles(&upright);
    let crouched = angles(&growths(["SpreadSCH", "SpreadMCH"]));
    let in_sights = angles(&growths(["SpreadSSA", "SpreadMSA"]));
    let spreads =
        [[standing, moving], in_sights].map(|[standing, moving]| Spread { standing, moving });
    let aiming = aiming::read(profile, profiles.section(&WEAPON, name), spreads);
    let (seconds, loses_other) = second_weapons(profiles, profile);
    let aiming_losses = aiming::losses(profile, &aiming, spreads, loses_other);
    let mut weapon = Weapon {
        name: name.to_owned(),
        damage: weapon_damage(profile),
        falloff: falloff(profile),
        reach: (!is_projectile && reach < OUT_OF_REACH).then_some(reach),
        bullets: number("ShotsPerClick").max(1.0),
        shot_interval: pause,
        is_automatic: profile.text("Category").eq_ignore_ascii_case("FullyAuto"),
        magazine: (shots("MagazineMax") > 0.0 && number("AmmoPerShot") > 0.0).then(|| Magazine {
            shots: shots("MagazineMax"),
            reload_time: number("ReloadTimeFromEmpty"),
            shots_per_hit: 0.0,
            shots_per_kill: shots("AmmoReloadedOnKill"),
        }),
        projectile: is_projectile.then(|| projectile(profile)),
        spread: spreads[0],
        recoil: has_recoil.then_some(recoil),
        knockback: knockback(profile),
        stun: Some(number("StunDuration")).filter(|time| *time > 0.0),
        slowdown: slowdown(profile),
        aiming,
    };
    for second in &seconds {
        add_weapon(&mut weapon, second);
    }
    let is_charged = profile.text("Category") == "Charge";
    let grows = upright
        .iter()
        .any(|it| it.last(pause, PLAYED_FRAME) > it.first());
    let has_spread = weapon.spread != Spread::default();
    let is_square = has_spread && !profile.flag("CircularSpread");
    let can_walk = player.number("MaxSpeed") != Some(0.0);
    let mut factors = ["AccelSpeedModifier", "MaxSpeedModifier"].into_iter();
    let slows = can_walk && factors.any(|key| !profile.is_default(key));
    let mut weapon = aiming_losses
        .into_iter()
        .fold(found.map(|_| weapon), Sourced::caveat);
    if !seconds.is_empty() {
        weapon = weapon.caveat(TOGETHER);
    }
    if is_charged {
        weapon = weapon.caveat("it shoots at once instead of charging first");
    }
    if grows {
        let caveat = "the spread is always as large as after many shots instead of growing";
        weapon = weapon.caveat(caveat);
    }
    if is_square {
        weapon = weapon.caveat("the spread is a circle instead of a square");
    }
    if player.flag("CanCrouch") && crouched != [standing, moving] {
        weapon = weapon.caveat("the spread stays the same while the player crouches");
    }
    if slows {
        weapon = weapon.caveat("how it changes the player's speed is not converted yet");
    }
    weapon
}

/// Reads the melee abilities of a bot with this character that push others.
pub(crate) fn pushes(profiles: &Profiles, bot: &Settings, body: &Settings) -> Vec<Push> {
    let abilities = split_names(body.text("AbilityProfileNames")).into_iter();
    let abilities = abilities.map(|name| split_extension(name, &["abilmelee"]));
    let melee = abilities.filter(|(_, extension)| !extension.is_empty());
    let melee = melee.map(|(name, _)| MELEE.read(profiles.section(&MELEE, name)));
    melee
        .filter_map(|ability| push(&ability, bot, body))
        .collect()
}
