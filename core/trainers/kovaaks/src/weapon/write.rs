//! Writes the weapons (docs/kovaaks-sce-format.md, section 4.6).

use crate::KOVAAKS;
use crate::common::engine::pull;
use crate::file::sections::{Pair, Sections, show};
use crate::file::templates::WEAPON;
use crate::file::text::{format_number, format_vector};
use crate::weapon::misses;
use contracts::report::Report;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{
    Bot, Falloff, Knockback, Magazine, Projectile, Slowdown, Weapon,
};

/// Reason for a weapon whose pushes do not grow with the damage on the head.
const BY_DAMAGE: &str =
    "a hit pushes harder the more damage it does, so hits on the head push differently";

/// Reason for a weapon that pushes without any damage.
const NO_DAMAGE: &str = "a hit without damage does not push its target in KovaaKs";

/// Reason for a weapon whose targets get their speed back in another way.
const NOT_AT_ONCE: &str =
    "once a hit has slowed down a bot, its speed comes back evenly and not at once";

/// Reason for a weapon whose hits stop what they hit.
const NO_JUMPS: &str =
    "a hit that stops a bot also keeps it from jumping and flying up and down in KovaaKs";

/// Reason for a weapon whose hits put bullets back, also those that do not kill.
const NO_REFILL: &str = "only a hit that kills puts bullets back in KovaaKs";

/// Reason for a weapon that shoots faster than any can.
const SLOWER: &str = "a weapon of KovaaKs shoots at most 100 times per second";

/// Tells whether a weapon only does damage to heads.
pub(crate) fn hits_only_heads(weapon: &Weapon) -> bool {
    weapon.damage.body == 0.0 && weapon.damage.head > 0.0
}

/// Writes the weapons of the player for some bots and returns their names. They can hit heads
/// if that matters, also because bots only take headshots. A shot that misses can kill the player.
pub(crate) fn write(
    weapons: &[Sourced<Weapon>],
    bots: &[Bot],
    only_headshots: bool,
    is_deadly: bool,
    sections: &mut Sections,
    report: &mut Report,
) -> Vec<String> {
    let names = weapons.iter().map(|weapon| {
        let mut pairs = settings(&weapon.value, only_headshots);
        if is_deadly {
            misses::arm(&mut pairs);
        }
        let name = sections.add(&WEAPON, &weapon.value.name, pairs);
        let losses = [
            rate_loss(&weapon.value),
            knockback_loss(&weapon.value),
            slowdown_loss(&weapon.value, bots, only_headshots),
            refill_loss(&weapon.value, bots, only_headshots),
            aiming_loss(&weapon.value),
            wall_loss(&weapon.value),
        ];
        let reasons: Vec<_> = losses.into_iter().flatten().collect();
        report.add_value(weapon, Some(show(&WEAPON, &name)), &reasons);
        name
    });
    names.collect()
}

/// Returns the settings of a weapon that differ from the template.
fn settings(weapon: &Weapon, only_headshots: bool) -> Vec<Pair> {
    let category = if weapon.is_automatic {
        "FullyAuto"
    } else {
        "SemiAuto"
    };
    let interval = weapon.shot_interval.max(KOVAAKS.weapon.shortest_pause);
    let reach = weapon.reach.unwrap_or(KOVAAKS.weapon.out_of_reach);
    let mut pairs = vec![
        ("Category", category.to_owned()),
        ("ShotsPerClick", whole(weapon.bullets.max(1.0))),
        ("TimeBetweenShots", format_number(interval)),
        ("MaxHitscanRange", format_number(reach)),
    ];
    pairs.extend(damage(weapon, only_headshots));
    pairs.extend(aim(weapon));
    if let Some(magazine) = weapon.magazine {
        let reload_time = format_number(magazine.reload_time);
        pairs.extend([
            ("MagazineMax", whole(magazine.shots.max(1.0))),
            ("ReloadTimeFromEmpty", reload_time.clone()),
            ("ReloadTimeFromPartial", reload_time),
            ("AmmoReloadedOnKill", whole(refill(magazine))),
        ]);
    }
    if let Some(bullet) = weapon.projectile {
        pairs.extend(projectile(bullet, weapon.damage.body));
    }
    if let Some(knockback) = weapon.knockback {
        pairs.extend(push(knockback, weapon));
    }
    pairs.extend(slowdown(weapon));
    pairs
}

/// Returns how many shots a hit that kills puts back.
fn refill(magazine: Magazine) -> f64 {
    let shots = magazine.shots_per_hit + magazine.shots_per_kill;
    shots.min(magazine.shots)
}

/// Says that some hits do not put bullets back anymore, if a bot survives one.
fn refill_loss(weapon: &Weapon, bots: &[Bot], only_headshots: bool) -> Option<&'static str> {
    let refills = weapon.magazine?.shots_per_hit > 0.0;
    let is_lost = refills
        && bots
            .iter()
            .any(|bot| is_survivor(weapon, bot, only_headshots));
    is_lost.then_some(NO_REFILL)
}

/// Tells whether a bot is a target that a single hit does not kill.
fn is_survivor(weapon: &Weapon, bot: &Bot, only_headshots: bool) -> bool {
    let on_head = only_headshots && bot.character.hitbox.head.is_some();
    let damage = if on_head {
        weapon.damage.head
    } else {
        written_damage(weapon)
    };
    !bot.is_helper && bot.survives(damage)
}

/// Returns the settings for how hits slow down or stop their target.
fn slowdown(weapon: &Weapon) -> [Pair; 4] {
    let stun = weapon.stun.unwrap_or_default();
    let [stun, time, factor, least] = match weapon.slowdown {
        None => [stun, 0.0, 1.0, 1.0],
        Some(Slowdown::Steady { part: 0.0, time }) => [stun.max(time), 0.0, 1.0, 1.0],
        Some(Slowdown::Steady { part, time }) => {
            [stun, KOVAAKS.weapon_write.evenly * time, part, part]
        }
        Some(Slowdown::Gradual {
            factor,
            least,
            time,
        }) => [stun, time, factor, least],
    };
    let numbers = [
        ("StunDuration", stun),
        ("TaggingDuration", time),
        ("TaggingHitFactor", factor),
        ("TaggingMaxFactor", least),
    ];
    numbers.map(|(key, value)| (key, format_number(value)))
}

/// Says what changes about how hits slow down or stop their target, if a bot shows it.
fn slowdown_loss(weapon: &Weapon, bots: &[Bot], only_headshots: bool) -> Option<&'static str> {
    let Slowdown::Steady { part, .. } = weapon.slowdown? else {
        return None;
    };
    let stops = part == 0.0;
    let is_shown = bots.iter().any(|bot| {
        let moves = if stops {
            bot.moves_up()
        } else {
            bot.moves_level()
        };
        moves && is_survivor(weapon, bot, only_headshots)
    });
    is_shown.then_some(if stops { NO_JUMPS } else { NOT_AT_ONCE })
}

/// Returns the damage of a hit as the weapon has it, which is the one on the head if no other
/// hit does any.
fn written_damage(weapon: &Weapon) -> f64 {
    if hits_only_heads(weapon) {
        weapon.damage.head
    } else {
        weapon.damage.body
    }
}

/// Returns the settings for how hits push their target. The speeds that depend on the target
/// are for each point of damage here.
fn push(knockback: Knockback, weapon: &Weapon) -> [Pair; 6] {
    let damage = written_damage(weapon);
    let part = if hits_only_heads(weapon) {
        knockback.head_factor
    } else {
        1.0
    };
    let factor = |speed: f64| {
        if damage > 0.0 {
            speed * part / damage
        } else {
            0.0
        }
    };
    let Knockback { level, up, .. } = knockback;
    let numbers = [
        ("KnockbackFactor", factor(knockback.ground)),
        ("KnockbackFactorAir", factor(knockback.air)),
        ("FlatKnockbackHorizontalMin", level.min),
        ("FlatKnockbackHorizontal", level.max),
        ("FlatKnockbackVerticalMin", up.min),
        ("FlatKnockbackVertical", up.max),
    ];
    numbers.map(|(key, value)| (key, format_number(value)))
}

/// Says what is lost of how hits push their target.
fn knockback_loss(weapon: &Weapon) -> Option<&'static str> {
    let knockback = weapon.knockback?;
    let damage = weapon.damage;
    if knockback.ground == 0.0 && knockback.air == 0.0 {
        return None;
    }
    if written_damage(weapon) == 0.0 {
        return Some(NO_DAMAGE);
    }
    let is_same = hits_only_heads(weapon) || damage.head / damage.body == knockback.head_factor;
    (!is_same).then_some(BY_DAMAGE)
}

/// Says that a weapon shoots less often, if its shots follow each other faster than those of any weapon (0x1411bb960).
fn rate_loss(weapon: &Weapon) -> Option<&'static str> {
    (weapon.shot_interval < KOVAAKS.weapon.shortest_pause).then_some(SLOWER)
}

/// Says that the places of bullets or the recoil pattern of a weapon are lost, if it has any.
fn aiming_loss(weapon: &Weapon) -> Option<&'static str> {
    let has_places = weapon.aiming.places.iter().any(|place| place.size() > 0.0);
    let is_lost = has_places || weapon.aiming.pattern.is_some();
    is_lost.then_some("recoil patterns and places of bullets are not converted yet")
}

/// Says that a projectile with an explosion also explodes at walls (docs/porting-followup.md, C-029).
fn wall_loss(weapon: &Weapon) -> Option<&'static str> {
    let bullet = weapon.projectile?;
    let explodes = bullet.explosion_radius > 0.0;
    explodes.then_some("shots that miss explode at walls too, where they can hurt bots nearby")
}

/// Writes a number without a fraction.
fn whole(number: f64) -> String {
    format!("{:.0}", number.round())
}

/// Returns the settings for bullets that fly and may explode.
fn projectile(bullet: Projectile, damage: f64) -> Vec<Pair> {
    let speed = format_vector([bullet.speed, 0.0, 0.0]);
    let explodes = (bullet.explosion_radius > 0.0).to_string();
    let mut pairs = vec![
        ("Type", "Projectile".to_owned()),
        ("MuzzleVelocityMin", speed.clone()),
        ("MuzzleVelocityMax", speed),
        ("Explosive", explodes.clone()),
        ("ExplodesOnContactWithEnemy", explodes.clone()),
        ("ExplodesOnContactWithWorld", explodes),
    ];
    let numbers = [
        ("GravityScale", bullet.gravity / pull()),
        ("ProjectileEnemyHitRadius", bullet.radius),
        ("Radius", bullet.explosion_radius),
        ("DamageAtCenter", damage),
        ("DamageAtEdge", damage),
        ("SelfDamageMultiplier", 0.0),
    ];
    pairs.extend(numbers.map(|(key, value)| (key, format_number(value))));
    pairs
}

/// Returns the settings for the damage. If only the head takes any, the bots say
/// so.
fn damage(weapon: &Weapon, only_headshots: bool) -> Vec<Pair> {
    let body = written_damage(weapon);
    let factor = if body > 0.0 {
        weapon.damage.head / body
    } else {
        1.0
    };
    let falloff = weapon.falloff.unwrap_or(Falloff {
        start: KOVAAKS.weapon.out_of_reach,
        end: KOVAAKS.weapon.out_of_reach,
        damage: body,
    });
    let hits_heads = only_headshots || factor != 1.0;
    let numbers = [
        ("DamagePerShot", body),
        ("HeadshotMultiplier", factor),
        ("DamageFalloffStartDistance", falloff.start),
        ("DamageFalloffStopDistance", falloff.end),
        ("DamageAtMaxRange", falloff.damage),
    ];
    let mut pairs = numbers
        .map(|(key, value)| (key, format_number(value)))
        .to_vec();
    pairs.push(("HeadshotCapable", hits_heads.to_string()));
    pairs
}

/// Returns the settings for where shots go, which does not depend on crouching or
/// on aiming down the sights.
fn aim(weapon: &Weapon) -> Vec<Pair> {
    let spread = |angle: f64| {
        if angle > 0.0 {
            let angle = format_number(angle);
            format!("1.0,1.0,{angle},{angle}")
        } else {
            "1.0,1.0,-1.0,0.0".to_owned()
        }
    };
    let standing = ["SpreadSSA", "SpreadSCA", "SpreadSSH", "SpreadSCH"];
    let moving = ["SpreadMSA", "SpreadMCA", "SpreadMSH", "SpreadMCH"];
    let standing = standing.map(|key| (key, spread(weapon.spread.standing)));
    let moving = moving.map(|key| (key, spread(weapon.spread.moving)));
    let mut pairs = [standing, moving].concat();
    if let Some(recoil) = weapon.recoil {
        pairs.extend([
            ("MinRecoilUp", format_number(recoil.up.min)),
            ("MaxRecoilUp", format_number(recoil.up.max)),
            ("MinRecoilHoriz", format_number(recoil.sideways.min)),
            ("MaxRecoilHoriz", format_number(recoil.sideways.max)),
            ("RecoilAutoReset", recoil.returns.to_string()),
        ]);
    }
    pairs
}
