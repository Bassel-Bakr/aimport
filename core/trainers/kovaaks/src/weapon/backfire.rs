//! Reads what a miss costs a player whose shots explode at walls (docs/porting-followup.md, C-057).

#[cfg(test)]
mod tests;

use crate::file::format::Section;
use crate::file::kinds::WEAPON;
use crate::file::profiles::Profiles;
use crate::weapon::backfire;
use contracts::scenario::profiles::{Bot, Character, Rocket};
use contracts::scenario::{Scenario, Sourced};
use support::settings::Settings;

/// Reason for a weapon whose explosions at walls would hurt bots.
const WALL: &str = "a shot that misses does not explode at a wall, where it would hit bots nearby";

/// Reason for a weapon whose explosions would hurt the player.
pub(crate) const PLAYER: &str = "explosions do not hurt the player who shot";

/// Reason for a weapon whose explosions would push the player.
const PUSH: &str = "explosions do not push the player who shot";

/// Reason for explosions at bots if hits or misses change the score.
const EACH_BOT: &str =
    "an explosion counts as one hit, however many bots it reaches, and that is lost";

/// Settings for pushes that do not depend on the damage.
const FLAT_PUSHES: [&str; 4] = [
    "FlatKnockbackHorizontalMin",
    "FlatKnockbackHorizontal",
    "FlatKnockbackVerticalMin",
    "FlatKnockbackVertical",
];

/// Who shoots a weapon that explodes, as far as it matters for that.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Shooter {
    /// Whether nothing hurts the player.
    pub is_invincible: bool,
    /// Factor of the player for pushes by damage.
    pub knockback: f64,
    /// Whether hits or misses change the score.
    pub scores_hits: bool,
}

/// Reason for a miss that counts instead of an explosion near the player.
const ANY_MISS: &str = "every miss counts like an explosion that reaches the player, also one that \
                        no wall stops within its reach";

/// What the explosion of a shot at a wall does.
struct Explosion {
    /// Damage that the player takes from it.
    hurt: f64,
    /// How far it reaches.
    radius: f64,
}

impl Explosion {
    /// Reads the explosion of a weapon that hurts the player, if only misses explode and it does the
    /// same damage everywhere.
    fn read(weapon: &Settings) -> Option<Self> {
        let number = |key| weapon.number(key).unwrap_or_default();
        let [center, edge] = ["DamageAtCenter", "DamageAtEdge"].map(number);
        let explodes = weapon.flag("Explosive") && !weapon.flag("ExplodesOnContactWithEnemy");
        let flies = weapon.text("Type").eq_ignore_ascii_case("Projectile");
        let hurt = center * number("SelfDamageMultiplier");
        (explodes && flies && center == edge && hurt > 0.0).then(|| Self {
            hurt,
            radius: number("Radius"),
        })
    }

    /// Returns how many explosions kill a character who does not gain health in between.
    fn deadly(&self, character: &Character) -> Option<f64> {
        let count = (character.health / self.hurt).ceil().max(1.0);
        let stays = character.regeneration <= 0.0 || count == 1.0;
        (!character.invincible && stays).then_some(count)
    }
}

/// Lets misses end the run or cost points as their explosions do, if the player cannot walk and the
/// bots are mostly so near that a wall behind them is within reach.
pub(crate) fn apply(profiles: &Profiles, scenario: &mut Scenario) {
    let Some(player) = &scenario.player else {
        return;
    };
    let character = &player.value.character;
    let Some(weapon) = player.value.weapons.first() else {
        return;
    };
    let settings = WEAPON.read(profiles.section(&WEAPON, &weapon.value.name));
    let explosion = Explosion::read(&settings);
    let explosion = explosion.filter(|it| character.movement.speed == 0.0 && reaches(it, scenario));
    let Some(explosion) = explosion else {
        return;
    };
    let deadly = explosion.deadly(character);
    let blocks = profiles.character(&character.name).flag("BlockSelfDamage");
    let has_one_life = scenario.player_lives.value == Some(1.0);
    let deadly = deadly.filter(|_| has_one_life && !blocks);
    let sources = weapon.sources.clone();
    if let Some(count) = deadly {
        limit_misses(scenario, count, sources);
    } else if scenario.losses.per_damage_taken.value > 0.0 {
        charge_misses(scenario, explosion.hurt, sources);
    } else {
        return;
    }
    let is_over = deadly == Some(1.0);
    let player = scenario.player.as_mut();
    if let Some(weapon) = player.and_then(|player| player.value.weapons.first_mut()) {
        let is_done = |caveat| caveat == PLAYER || is_over && [WALL, PUSH].contains(&caveat);
        weapon.caveats.retain(|caveat| !is_done(*caveat));
    }
}

/// Tells whether explosions next to the bots reach the player, from most of the places of each bot.
fn reaches(explosion: &Explosion, scenario: &Scenario) -> bool {
    let Some(map) = &scenario.geometry else {
        return false;
    };
    let mut kinds = scenario.bots.value.kinds.iter();
    kinds.all(|kind| {
        let distance = map.value.distances(&kind.name);
        distance.is_some_and(|distance| distance.mean() <= explosion.radius)
    })
}

/// Ends the run after so many misses, unless it does before.
fn limit_misses(scenario: &mut Scenario, count: f64, sources: Vec<String>) {
    let limit = &mut scenario.miss_limit;
    if limit.value.is_none_or(|limit| limit > count) {
        *limit = Sourced {
            value: Some(count),
            sources,
            caveats: vec![ANY_MISS],
        };
    }
}

/// Takes the points for the damage of an explosion away for each miss. Nothing else may need them
/// then.
fn charge_misses(scenario: &mut Scenario, hurt: f64, sources: Vec<String>) {
    let kinds = scenario.bots.value.kinds.iter();
    let mut bots = kinds.filter_map(|kind| kind.profile.as_ref());
    let is_hurt = bots.any(|bot| hurts_player(&bot.value));
    let losses = &mut scenario.losses;
    let points = losses.per_damage_taken.value * hurt;
    let mut per_miss = std::mem::take(&mut losses.per_miss).with(&losses.per_damage_taken);
    per_miss.value += points;
    per_miss.sources.extend(sources);
    losses.per_miss = per_miss.caveat(ANY_MISS);
    if !is_hurt {
        losses.per_damage_taken = Sourced::default();
    }
}

/// Tells whether a bot also hurts the player.
fn hurts_player(bot: &Bot) -> bool {
    bot.gun.is_some() || bot.blast > 0.0
}

/// Reads how the explosions of a weapon push the player who shoots it, if they do (0x14108aca0 and 0x141063480). The factor for somebody in the air counts, because they are there most of the time.
pub(crate) fn rocket(section: Option<&Section>, shooter: Shooter) -> Option<Rocket> {
    let profile = WEAPON.read(Some(section?));
    let number = |key| profile.signed(key);
    let factor = number("SelfDamageMultiplier") * number("KnockbackFactorAir") * shooter.knockback;
    let push = ["DamageAtCenter", "DamageAtEdge"].map(|key| number(key) * factor);
    let reach = number("Radius");
    let explodes = profile.flag("Explosive") && reach > 0.0;
    (explodes && push[0] > 0.0).then(|| Rocket {
        push,
        reach,
        pause: number("TimeBetweenShots"),
    })
}

/// Lists what is lost about the explosions of a weapon. They are always there at walls, and for
/// projectiles that hit a bot only with a switch (docs/porting-followup.md, C-029).
pub(crate) fn explosion_losses(
    section: Option<&Section>,
    shooter: Shooter,
) -> impl Iterator<Item = &'static str> {
    let profile = WEAPON.read(section);
    let number = |key| profile.number(key).unwrap_or_default();
    let [center, edge] = ["DamageAtCenter", "DamageAtEdge"].map(number);
    let explodes = profile.flag("Explosive") && number("Radius") > 0.0;
    let is_projectile = profile.text("Type").eq_ignore_ascii_case("Projectile");
    let hits = profile.flag("ExplodesOnContactWithEnemy");
    let to_player = center.max(edge) * number("SelfDamageMultiplier");
    let hurts_player = to_player > 0.0 && !shooter.is_invincible;
    let factors = ["KnockbackFactor", "KnockbackFactorAir"].map(|key| profile.signed(key));
    let by_damage = factors.map(|factor| to_player * factor * shooter.knockback);
    let is_flat = FLAT_PUSHES.iter().any(|key| profile.signed(key) != 0.0);
    let varies = [center, edge] != [number("DamagePerShot"); 2];
    let losses = [
        (
            !is_projectile,
            "its bullets do not explode, because only projectiles do",
        ),
        (is_projectile && !hits, backfire::WALL),
        (is_projectile && hurts_player, backfire::PLAYER),
        (
            is_projectile && (is_flat || by_damage != [0.0; 2]),
            backfire::PUSH,
        ),
        (
            is_projectile && hits && shooter.scores_hits,
            backfire::EACH_BOT,
        ),
        (
            is_projectile && hits && varies,
            "explosions do the same damage at any distance",
        ),
    ];
    let losses = losses.into_iter();
    losses.filter_map(move |(is_lost, loss)| (explodes && is_lost).then_some(loss))
}
