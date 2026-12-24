//! Ends a run after some misses: a shot that misses explodes at the wall behind and kills the player,
//! who has one life for each miss (docs/porting-followup.md, C-064).

use crate::file::sections::Pair;
use crate::file::text::format_vector;
use contracts::model::Scenario;

/// Speed of the shots of a weapon that hits at once otherwise.
const SPEED: f64 = 1_000_000.0;

/// Reason for a run that ends after a miss.
const DEADLY: &str = "a shot that misses explodes at the wall behind and kills the player, so shots are very \
                      fast projectiles, and the last miss may also kill the bots around";

/// Reason for a run that had no limit for the deaths of the player.
const MORTAL: &str =
    "the run now ends when the player has no life left, whatever takes the last one";

/// Reason for a player whom nothing hurts in the source.
pub(crate) const HURT: &str = "the player can be hurt, because a miss has to kill it";

/// Reason for a player who may miss more than once.
const AGAIN: &str = "each miss before the last one puts the player back to a spawn point and also kills \
                     the bots around";

/// Returns the lives of the player, or 0 if nothing limits them.
pub(crate) fn lives(model: &Scenario) -> f64 {
    let limits = [model.player_lives.value, model.miss_limit.value];
    let limits = limits.into_iter().flatten();
    limits.min_by(f64::total_cmp).unwrap_or_default()
}

/// Says how a run ends after some misses, if it does.
pub(crate) fn reasons(model: &Scenario) -> Vec<&'static str> {
    let limit = model.miss_limit.value;
    let reasons = [
        (limit.is_some(), DEADLY),
        (
            limit.is_some() && model.player_lives.value.is_none(),
            MORTAL,
        ),
        (limit.is_some_and(|limit| limit > 1.0), AGAIN),
    ];
    let reasons = reasons.into_iter().filter(|(is_true, _)| *is_true);
    reasons.map(|(_, reason)| reason).collect()
}

/// Lets the shots of a weapon with these settings explode where they miss.
pub(crate) fn arm(pairs: &mut Vec<Pair>) {
    let is_projectile = pairs.iter().any(|(key, _)| *key == "MuzzleVelocityMin");
    if !is_projectile {
        let speed = format_vector([SPEED, 0.0, 0.0]);
        let flight = [
            ("Type", "Projectile".to_owned()),
            ("MuzzleVelocityMin", speed.clone()),
            ("MuzzleVelocityMax", speed),
            ("GravityScale", "0.0".to_owned()),
            ("ProjectileEnemyHitRadius", "1.0".to_owned()),
        ];
        pairs.extend(flight);
    }
    let blast = [
        ("Explosive", "true"),
        ("Radius", "10000.0"),
        ("DamageAtCenter", "100000.0"),
        ("DamageAtEdge", "100000.0"),
        ("SelfDamageMultiplier", "10.0"),
        ("ExplodesOnContactWithEnemy", "false"),
        ("ExplodesOnContactWithWorld", "false"),
    ];
    pairs.retain(|(key, _)| blast.iter().all(|(other, _)| other != key));
    pairs.extend(blast.map(|(key, value)| (key, value.to_owned())));
}
