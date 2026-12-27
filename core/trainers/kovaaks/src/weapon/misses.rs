//! Lets a shot that misses explode at the wall behind and kill the player (docs/porting-followup.md, C-064).

use crate::KOVAAKS;
use crate::file::sections::Pair;
use crate::file::text::format_vector;

/// Lets the shots of a weapon with these settings explode where they miss.
pub(crate) fn arm(pairs: &mut Vec<Pair>) {
    let is_projectile = pairs.iter().any(|(key, _)| *key == "MuzzleVelocityMin");
    if !is_projectile {
        let speed = format_vector([KOVAAKS.weapon_misses.speed, 0.0, 0.0]);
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
