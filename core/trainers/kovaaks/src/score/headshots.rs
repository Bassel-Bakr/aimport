//! Points for headshots, which KovaaKs only gives by their damage (docs/porting-followup.md, C-090).

#[cfg(test)]
mod tests;

use contracts::scenario::profiles::{Character, Player, Weapon};
use contracts::scenario::{HitDamage, Points, Sourced};

/// Smallest difference between two numbers that counts.
const CLOSE: f64 = 1e-9;

/// What hits give in KovaaKs, so that headshots give other points than hits on the body.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Split {
    /// Points for each hit.
    pub per_hit: f64,
    /// Points for each point of damage.
    pub per_damage: f64,
}

/// Returns what hits of the player on some bots give, if that tells headshots from other hits as in the
/// source. The damage to the head changes if that makes it possible and changes nothing else.
pub(crate) fn split(points: &Points, player: &mut Player, bots: &[Character]) -> Option<Split> {
    let [body, head] = [&points.per_body_hit, &points.per_headshot].map(|it| it.value);
    let is_taken = points.per_damage.value != 0.0 || points.capped_damage.value;
    let has_heads = bots.iter().any(|bot| bot.hitbox.head.is_some());
    if body == head || !has_heads || is_taken || points.only_headshots.value {
        return None;
    }
    let damage = damage(player)?;
    by_damage([body, head], damage).or_else(|| {
        let new = damage.body * head / body;
        let is_free = body > 0.0 && is_free(player, bots, damage.head.min(new));
        is_free.then(|| {
            let weapons = player.weapons.iter_mut();
            weapons.for_each(|weapon| weapon.value.damage.head = new);
            Split {
                per_hit: 0.0,
                per_damage: body / damage.body,
            }
        })
    })
}

/// Returns the damage of a hit if it is the same for all weapons at every distance and hits on the body
/// do any.
fn damage(player: &Player) -> Option<HitDamage> {
    let damage = player.weapons.first()?.value.damage;
    let is_same = |weapon: &Sourced<_>| is_steady(&weapon.value, damage);
    (damage.body > 0.0 && player.weapons.iter().all(is_same)).then_some(damage)
}

/// Tells whether a weapon does some damage at every distance.
fn is_steady(weapon: &Weapon, damage: HitDamage) -> bool {
    weapon.damage == damage && weapon.falloff.is_none()
}

/// Returns the points for each hit and its damage that add up to those for the body and the head, if
/// neither has to be negative.
fn by_damage([body, head]: [f64; 2], damage: HitDamage) -> Option<Split> {
    let per_damage = (head - body) / (damage.head - damage.body);
    let per_hit = body - per_damage * damage.body;
    let is_possible = per_damage.is_finite() && per_damage > 0.0 && per_hit > -CLOSE;
    is_possible.then_some(Split {
        per_hit: per_hit.max(0.0),
        per_damage,
    })
}

/// Tells whether the damage to the head changes nothing but the points as long as it is not below the
/// least one.
fn is_free(player: &Player, bots: &[Character], least: f64) -> bool {
    let mut heads = bots.iter().filter(|bot| bot.hitbox.head.is_some());
    let has_no_push = |weapon: &Sourced<Weapon>| weapon.value.knockback.is_none();
    heads.all(|bot| bot.invincible || bot.health <= least) && player.weapons.iter().all(has_no_push)
}
