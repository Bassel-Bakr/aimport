//! Builds plain characters for what the source only has a name of.

use crate::KOVAAKS;
use contracts::scenario::aiming::Aiming;
use contracts::scenario::profiles::{
    Bot, Character, Hitbox, Movement, Player, Range, Shape, Spread, Weapon,
};
use contracts::scenario::{BotKind, HitDamage, Scenario, Sourced};

/// Reason for what the source only has a name of.
pub(crate) const NAME_ONLY: &str = "the source has only a name for it, so a plain one is used";

/// Builds a character that cannot move.
fn plain_character(name: &str, shape: Shape, [radius, height]: [f64; 2]) -> Character {
    Character {
        name: name.to_owned(),
        hitbox: Hitbox {
            shape,
            radius,
            height,
            head: None,
            only_headshots: false,
        },
        eye_height: 0.0,
        health: KOVAAKS.write_plain.plain_health,
        regeneration: 0.0,
        hit_pause: 0.0,
        invincible: false,
        knockback: 0.0,
        movement: Movement::default(),
    }
}

/// Builds a player with a simple weapon.
fn plain_player(name: &str) -> Player {
    let weapon = Weapon {
        name: "Plain".to_owned(),
        damage: HitDamage {
            body: KOVAAKS.write_plain.plain_health,
            head: KOVAAKS.write_plain.plain_health,
        },
        falloff: None,
        reach: None,
        bullets: 1.0,
        shot_interval: KOVAAKS.write_plain.plain_time / KOVAAKS.write_plain.shots,
        is_automatic: false,
        magazine: None,
        projectile: None,
        spread: Spread::default(),
        recoil: None,
        knockback: None,
        stun: None,
        slowdown: None,
        aiming: Aiming::default(),
    };
    Player {
        character: Character {
            eye_height: KOVAAKS.write_plain.eye_height,
            ..plain_character(name, Shape::Cylinder, KOVAAKS.write_plain.player)
        },
        weapons: vec![Sourced::unsourced(weapon)],
        clear_view: None,
        possession: None,
        above: None,
        rocket: None,
        course: Vec::new(),
        mirrors: Vec::new(),
        touches: false,
        bite: 0.0,
    }
}

/// Builds a bot that is a ball and stands still.
fn plain_bot(name: &str) -> Bot {
    Bot {
        character: plain_character(name, Shape::Sphere, KOVAAKS.write_plain.bot),
        patterns: Vec::new(),
        patterns_in_order: false,
        patterns_once: Vec::new(),
        pattern_time: Range::default(),
        waits: false,
        keeps_view: false,
        finds_late: false,
        team: None,
        blocks: false,
        respawn_delay: Range::new(
            KOVAAKS.write_plain.plain_time,
            KOVAAKS.write_plain.plain_time,
        ),
        hidden: 0.0,
        group: None,
        free_radius: 0.0,
        free_box: None,
        player_radius: 0.0,
        is_helper: false,
        pushes: Vec::new(),
        shove: None,
        boost: None,
        dash: None,
        freeze: None,
        approach: None,
        gun: None,
        blast: 0.0,
        bite: 0.0,
        jaw: 0.0,
        touch: None,
        scores: true,
    }
}

/// Returns the player, who is a plain one if the source only has a name.
pub(crate) fn player(scenario: &Scenario) -> Sourced<Player> {
    let player = scenario.player.clone();
    player.unwrap_or_else(|| Sourced::unsourced(plain_player(&scenario.character.value)))
}

/// Returns a bot, which is a plain one if the source only has a name.
pub(crate) fn bot(kind: &BotKind) -> Sourced<Bot> {
    let bot = kind.profile.clone();
    bot.unwrap_or_else(|| Sourced::unsourced(plain_bot(&kind.name)))
}
