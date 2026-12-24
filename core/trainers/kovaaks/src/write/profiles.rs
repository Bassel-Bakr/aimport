//! Writes the player and the bots with everything that they need.

use crate::body::write as bodies;
use crate::body::write::Role;
use crate::map::write::Body;
use crate::map::write::Frame;
use crate::file::sections::Pair;
use crate::file::sections::Sections;
use crate::file::sections::show;
use crate::file::templates::AIM;
use crate::file::templates::BOT;
use crate::file::templates::CHARACTER;
use crate::dash::abilities;
use crate::crouch::write as crouching;
use crate::write::format_number;
use crate::weapon::misses;
use crate::movement::write as movement;
use crate::weapon::write as weapons;
use contracts::model::aiming::Aiming;
use contracts::model::map::Path;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Character;
use contracts::model::profiles::Directions;
use contracts::model::profiles::Hitbox;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Pattern;
use contracts::model::profiles::Player;
use contracts::model::profiles::Range;
use contracts::model::profiles::Shape;
use contracts::model::profiles::Spread;
use contracts::model::profiles::Weapon;
use contracts::model::profiles::weighted_mean;
use contracts::model::BotKind;
use contracts::model::HitDamage;
use contracts::model::Scenario;
use contracts::model::Sourced;
use contracts::report::Report;

/// Name of the profile for how bots aim, which all bots share.
const AIMING: &str = "Default";

/// Acceleration of a bot that follows a path, in cm/s², so high that it reaches its speed at once.
const PATH_ACCELERATION: f64 = 1_000_000.0;

/// Health, and damage of a shot, if the source only has names.
const PLAIN_HEALTH: f64 = 100.0;

/// Time in seconds between two shots, or before a spawn, if the source only has
/// names.
const PLAIN_TIME: f64 = 1.0;

/// Reason for what the source only has a name of.
pub(crate) const NAME_ONLY: &str = "the source has only a name for it, so a plain one is used";

/// Reason for a bot without a head that only takes headshots in the source.
const NO_HEAD: &str = "only hits on the head count in the source, but this bot has none, so all \
                       hits count";

/// Reason for a character that moves another way ahead than back while it moves sideways.
const ONE_PART: &str = "KovaaKs has one number for ahead and back, so how far it moves that way \
                        while it moves sideways is a mean";

/// Reason for a bot that keeps its last direction while it is in the air.
const TURNS: &str =
    "it also takes new directions in the air, where it keeps its last one in the source";

/// The bots of a new scenario.
pub(crate) struct NewBots {
    /// Name of each kind of bots.
    pub names: Vec<String>,
    /// What the map must know about each kind.
    pub bodies: Vec<Body>,
    /// Whether nothing takes health away from any bot.
    pub invincible: bool,
}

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
        health: PLAIN_HEALTH,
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
            body: PLAIN_HEALTH,
            head: PLAIN_HEALTH,
        },
        falloff: None,
        reach: None,
        bullets: 1.0,
        shot_interval: PLAIN_TIME / 10.0,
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
            eye_height: 75.0,
            ..plain_character(name, Shape::Cylinder, [25.0, 170.0])
        },
        weapons: vec![Sourced::unsourced(weapon)],
        clear_view: None,
    }
}

/// Builds a bot that is a ball and stands still.
fn plain_bot(name: &str) -> Bot {
    Bot {
        character: plain_character(name, Shape::Sphere, [25.0, 50.0]),
        patterns: Vec::new(),
        patterns_in_order: false,
        pattern_time: Range::default(),
        waits: false,
        keeps_view: false,
        blocks: false,
        respawn_delay: Range::new(PLAIN_TIME, PLAIN_TIME),
        free_radius: 0.0,
        free_box: None,
        is_helper: false,
        pushes: Vec::new(),
        boost: None,
        dash: None,
        freeze: None,
        approach: None,
        gun: None,
        blast: 0.0,
        scores: true,
    }
}

/// Returns the player, who is a plain one if the source only has a name.
pub(crate) fn player(model: &Scenario) -> Sourced<Player> {
    let player = model.player.clone();
    player.unwrap_or_else(|| Sourced::unsourced(plain_player(&model.character.value)))
}

/// Returns a bot, which is a plain one if the source only has a name.
fn bot(kind: &BotKind) -> Sourced<Bot> {
    let bot = kind.profile.clone();
    bot.unwrap_or_else(|| Sourced::unsourced(plain_bot(&kind.name)))
}

/// Tells whether hits on the body of a bot do nothing in the source.
fn ignores_body_hits(model: &Scenario, player: &Player, bot: &Bot) -> bool {
    let mut weapons = player.weapons.iter();
    let hits_only_heads = weapons
        .next()
        .is_some_and(|weapon| weapons::hits_only_heads(&weapon.value));
    hits_only_heads || model.points.only_headshots.value || bot.character.hitbox.only_headshots
}

/// Tells whether all bots have a head.
pub(crate) fn have_heads(model: &Scenario) -> bool {
    let mut kinds = model.bots.value.kinds.iter();
    kinds.all(|kind| bot(kind).value.character.hitbox.head.is_some())
}

/// Returns how far a character moves ahead and back for each part sideways, with the same
/// weight for both.
fn both_parts(directions: Directions) -> Vec<(f64, f64)> {
    vec![(directions.ahead_part, 1.0), (directions.back_part, 1.0)]
}

/// Returns how far a bot moves ahead and back for each part sideways, with how often it
/// does. It is empty for a bot that never moves sideways and another way at once.
fn parts_in_use(bot: &Bot) -> Vec<(f64, f64)> {
    let movement = &bot.character.movement;
    let Directions {
        ahead_part,
        back_part,
        ..
    } = movement.directions;
    let patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    let diagonal = patterns.filter(|it| it.sideways.is_some() && movement.speed > 0.0);
    let parts = diagonal.flat_map(|pattern| {
        let [_, ahead, back] = pattern.shares();
        let parts = [(ahead_part, ahead), (back_part, back)].into_iter();
        parts.filter_map(|(part, share)| Some((part, bot.share(pattern) * share?)))
    });
    parts.collect()
}

/// Tells whether a bot that keeps its last direction in the air gets new ones there, because it
/// moves to a side, ahead or back with any of its patterns while it floats, jumps or uses its
/// jetpack.
fn turns_in_air(bot: &Bot) -> bool {
    let movement = &bot.character.movement;
    let with_jetpack = movement.jetpack.map_or(0.0, |jetpack| jetpack.air_control);
    let can_move = movement.air_control.max(with_jetpack) > 0.0;
    let mut patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    let turns = patterns.any(|pattern| {
        let is_in_air = movement.floats() || pattern.jumps.is_some();
        is_in_air && (pattern.sideways.is_some() || pattern.forward.is_some())
    });
    movement.keeps_direction && can_move && turns
}

/// Returns the number that gives a character the mean of its speeds ahead or back, and
/// sideways, from how far it moves for each part sideways and how often it does.
fn forward_part(parts: &[(f64, f64)]) -> f64 {
    let mean = |speed: fn(f64) -> f64| {
        let speeds = parts.iter();
        let speeds = speeds.map(|(part, weight)| (speed(*part) / part.hypot(1.0), *weight));
        weighted_mean(&speeds.collect::<Vec<_>>()).unwrap_or(1.0)
    };
    mean(|part| part) / mean(|_| 1.0)
}

/// Returns the reason if not all of these numbers are the same.
fn part_reason(parts: &[(f64, f64)]) -> Option<&'static str> {
    let mut others = parts.iter().skip(1);
    others
        .any(|(part, _)| *part != parts[0].0)
        .then_some(ONE_PART)
}

/// Writes the player and the weapons, and returns the name of the character.
pub(crate) fn write_player(
    model: &Scenario,
    player: &Sourced<Player>,
    sections: &mut Sections,
    report: &mut Report,
) -> String {
    let kinds = model.bots.value.kinds.iter();
    let bots: Vec<_> = kinds.map(|kind| bot(kind).value).collect();
    let mut targets = bots.iter();
    let needs_heads = targets.any(|bot| ignores_body_hits(model, &player.value, bot));
    let weapons = &player.value.weapons;
    let ends_at_miss = model.miss_limit.value.is_some();
    let weapons = weapons::write(weapons, &bots, needs_heads, ends_at_miss, sections, report);
    let character = &player.value.character;
    let parts = both_parts(character.movement.directions);
    let role = Role {
        forward_part: forward_part(&parts),
        weapons: &weapons,
        respawn_delay: Range::default(),
        free_radius: 0.0,
        clear_view: player.value.clear_view,
        only_headshots: character.hitbox.only_headshots,
        can_crouch: character.movement.crouch_speed > 0.0,
        invincible: character.invincible && !ends_at_miss,
    };
    let pairs = bodies::character(character, &role);
    let name = sections.add(&CHARACTER, &model.character.value, pairs);
    let is_hurt = ends_at_miss && character.invincible;
    let mut reasons = Vec::from_iter(part_reason(&parts));
    reasons.extend(is_hurt.then_some(misses::HURT));
    report.add_value(player, Some(show(&CHARACTER, &name)), &reasons);
    name
}

/// Writes all bots with their movement.
pub(crate) fn write_bots(
    model: &Scenario,
    player: &Player,
    sections: &mut Sections,
    report: &mut Report,
) -> NewBots {
    sections.add(&AIM, AIMING, Vec::new());
    let kinds = &model.bots.value.kinds;
    let mut bots = kinds.iter().map(bot);
    let invincible = bots.all(|bot| bot.value.character.invincible);
    let mut new = NewBots {
        names: Vec::new(),
        bodies: Vec::new(),
        invincible,
    };
    for kind in kinds {
        let mut bot = bot(kind);
        let path = path(model, &kind.name);
        if let Some(path) = path {
            follow(&mut bot.value, path, &kind.name);
        }
        let mut reasons = Vec::new();
        crouching::fit(&mut bot.value, &mut reasons);
        let only_headshots = ignores_body_hits(model, player, &bot.value);
        let has_head = bot.value.character.hitbox.head.is_some();
        if only_headshots && !has_head {
            reasons.push(NO_HEAD);
        }
        reasons.extend(turns_in_air(&bot.value).then_some(TURNS));
        let mut parts = parts_in_use(&bot.value);
        reasons.extend(part_reason(&parts));
        if parts.is_empty() {
            parts = both_parts(bot.value.character.movement.directions);
        }
        let role = Role {
            forward_part: forward_part(&parts),
            weapons: &[],
            respawn_delay: bot.value.respawn_delay,
            free_radius: bot.value.free_radius,
            clear_view: None,
            only_headshots: only_headshots && has_head,
            can_crouch: false,
            invincible: bot.value.character.invincible && !invincible,
        };
        let mut pairs = bodies::character(&bot.value.character, &role);
        pairs.extend(crouching::character(&bot.value, &mut reasons));
        pairs.push(("DisableCharacterCollision", (!bot.value.blocks).to_string()));
        let abilities = abilities::write(&bot.value, &kind.name, sections, report);
        pairs.extend(abilities.character);
        let character = sections.add(&CHARACTER, &kind.name, pairs);
        let follows = path.is_some();
        let patterns = movement::write(&bot.value.patterns, follows, sections, report);
        let mut pairs = settings(&bot.value, &character, &patterns);
        pairs.extend(abilities.bot);
        let name = sections.add(&BOT, &kind.name, pairs);
        let target = format!("{}, {}", show(&BOT, &name), show(&CHARACTER, &character));
        report.add_value(&bot, Some(target), &reasons);
        new.names.push(name);
        new.bodies.push(Body {
            bot: kind.name.clone(),
            character,
            frame: Frame::of(&bot.value.character),
        });
    }
    new
}

/// Returns the path that a bot follows, if it does.
fn path<'a>(model: &'a Scenario, name: &str) -> Option<&'a Path> {
    let map = &model.geometry.as_ref()?.value;
    let mut groups = map.spawn_groups.iter();
    let group = groups.find(|group| group.bots.iter().any(|bot| bot == name))?;
    group.path.as_ref().map(|path| &path.value)
}

/// Lets a bot with this name follow a path with its speed instead of its own movement. Its
/// acceleration is so high that its speed stays the same.
fn follow(bot: &mut Bot, path: &Path, name: &str) {
    let movement = &mut bot.character.movement;
    movement.speed = path.speed;
    movement.acceleration = PATH_ACCELERATION;
    let pattern = Pattern {
        name: format!("{name} Path"),
        weight: 1.0,
        ..Pattern::default()
    };
    bot.patterns = vec![Sourced::unsourced(pattern)];
}

/// Returns the settings of a bot that differ from the template. The time that a
/// single pattern takes does not matter.
fn settings(bot: &Bot, character: &str, patterns: &[String]) -> Vec<Pair> {
    let weights = bot.patterns.iter();
    let weights = weights.map(|pattern| format_number(pattern.value.weight));
    let mut pairs = vec![
        ("CharacterProfile", character.to_owned()),
        ("DodgeProfileNames", patterns.join(";")),
        ("DodgeProfileWeights", weights.collect::<Vec<_>>().join(";")),
        (
            "RandomizeDodgeProfiles",
            (!bot.patterns_in_order).to_string(),
        ),
        ("NoDodging", patterns.is_empty().to_string()),
        ("StandStillUntilHurt", bot.waits.to_string()),
        ("NoAiming", bot.keeps_view.to_string()),
        ("DisableScoring", (!bot.scores).to_string()),
    ];
    if patterns.len() > 1 {
        let time = bot.pattern_time;
        pairs.extend([
            ("DodgeProfileMinChangeTime", format_number(time.min)),
            ("DodgeProfileMaxChangeTime", format_number(time.max)),
        ]);
    }
    pairs
}
