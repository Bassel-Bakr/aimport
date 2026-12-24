//! Reads the bots from their `.bot` files.

use crate::dash::write as blinks;
use crate::file::files::Files;
use crate::file::files::Losses;
use crate::file::files::Profile;
use crate::file::presets::BOT_RECORDS;
use crate::file::schema::BOT;
use crate::map::read::Height;
use crate::map::read::Need;
use crate::movement::waiting::early_moves;
use crate::reaction::slowing;
use crate::read::movement;
use crate::spawn::blocked::Body;
use crate::spawn::blocked::Rule;
use crate::write::bots::BODY_RADIUS;
use crate::write::bots::CAPSULE_RADIUS;
use crate::write::bots::HEAD_RADIUS;
use crate::write::bots::HEAD_STEP;
use crate::write::bots::HIT_PAUSE;
use crate::write::bots::SCORE_MULTIPLIERS;
use crate::write::bots::SHORTEST;
use crate::write::bots::capsule_height;
use contracts::model::BotKind;
use contracts::model::Sourced;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Character;
use contracts::model::profiles::Directions;
use contracts::model::profiles::Head;
use contracts::model::profiles::Hitbox;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Range;
use contracts::model::profiles::Shape;
use std::collections::BTreeMap;

/// Radius that stands for the one of a human body.
const HUMAN_RADIUS: f64 = 45.0;

/// Height that stands for the one of a human body.
const HUMAN_HEIGHT: f64 = 180.0;

/// Highest distance between the target of a bot and its body for which hits push it as if it
/// were on the ground.
const ON_GROUND: f64 = 0.5;

/// Records of a bot that the model has no place for.
const LOSSES: Losses = &[
    ("the bot does not leap yet", &["EnableLeap?"]),
    ("the bot does not shoot yet", &["CanShoot?"]),
    (
        "the bot does not jump several times in a row yet",
        &["EnableMultipleJump?"],
    ),
    (
        "the size of the bot does not change yet",
        &["EnableSizeShifting?"],
    ),
    ("the bot is not slower or faster yet", &["TimeScale"]),
];

/// Records of a bot that only matter if it moves, and that the model has no place
/// for.
const MOVING_LOSSES: Losses = &[(
    "the bot does not need room above it to jump yet",
    &["MinJumpCeilingClearance"],
)];

/// What the scenario says about all its bots.
pub(crate) struct Rules {
    /// Movement of the player, which some bots copy.
    pub player: Movement,
    /// Factor of the gravity.
    pub gravity: f64,
    /// Whether hits on the body do nothing.
    pub only_headshots: bool,
    /// Time before each spawn.
    pub delay: Range,
    /// Radius around each bot in which no other one appears.
    pub free_radius: f64,
    /// The same for a box around each bot, as how far its sides are from the middle.
    pub free_box: Option<[f64; 3]>,
    /// How strongly hits push a bot whose target appears at the height of its body, and any
    /// other bot.
    pub knockback: [f64; 2],
    /// Whether hits slow down the bots.
    pub slows: bool,
    /// What happens to a bot that would appear inside a block, unless nothing does.
    pub blocked: Option<Rule>,
}

/// A bot in the list of a scenario.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Entry {
    /// Name of its file.
    pub name: String,
    /// How often it appears compared to the others.
    pub weight: f64,
    /// Number of the spawn points that it uses.
    pub group: i32,
}

/// All bots of a scenario.
#[derive(Debug, Default)]
pub(crate) struct ReadBots {
    /// The bots in their order.
    pub kinds: Vec<BotKind>,
    /// What each kind needs to appear.
    pub needs: Vec<(String, Need)>,
    /// Factors of the points for a kill, a hit on the body and a hit on the head
    /// of the bots that give any.
    pub factors: Vec<[f64; 3]>,
    /// Points for each point of health that these bots have left when they die, if they give some.
    pub worths: Vec<Option<Sourced<f64>>>,
}

/// A bot with what the scenario must know about its file.
struct ReadBot {
    /// The bot.
    bot: Sourced<Bot>,
    /// How high its target is where it appears.
    height: Height,
    /// Its body, if the scenario keeps that out of blocks.
    body: Option<Body>,
    /// Factors of the points for a kill, a hit on the body and a hit on the head.
    factors: [f64; 3],
    /// Points for each point of health that it has left when it dies, if it gives some.
    worth: Option<Sourced<f64>>,
}

/// Reads all bots. One that uses several groups of spawn points becomes a kind
/// for each of them.
pub(crate) fn read_all(entries: &[Entry], rules: &Rules, files: &mut Files) -> ReadBots {
    let mut known: BTreeMap<String, ReadBot> = BTreeMap::new();
    let mut all = ReadBots::default();
    for Entry {
        name,
        weight,
        group,
    } in entries
    {
        let key = name.to_ascii_lowercase();
        let found = known.entry(key).or_insert_with(|| {
            let found = read(name, rules, files);
            if found.bot.value.scores {
                all.factors.push(found.factors);
                all.worths.push(found.worth.clone());
            }
            found
        });
        let mut others = entries.iter();
        let several =
            others.any(|other| other.name.eq_ignore_ascii_case(name) && other.group != *group);
        let name = &found.bot.value.character.name;
        let name = if several {
            format!("{name} (group {group})")
        } else {
            name.clone()
        };
        let need = Need {
            group: *group,
            height: found.height,
            body: found.body,
        };
        all.needs.push((name.clone(), need));
        all.kinds.push(BotKind {
            name,
            weight: *weight,
            profile: Some(found.bot.clone()),
        });
    }
    all
}

/// Reads a bot.
fn read(name: &str, rules: &Rules, files: &mut Files) -> ReadBot {
    let profile = files.load(&BOT, &BOT_RECORDS, name);
    let mut caveats = profile.losses(LOSSES);
    let mut movement = physics(&profile, rules);
    let hitbox = hitbox(&profile, &mut caveats);
    let moves = movement::read(&profile, &hitbox, &mut movement, files, &mut caveats);
    if !moves.patterns.is_empty() {
        caveats.extend(profile.losses(MOVING_LOSSES));
    }
    let factors = SCORE_MULTIPLIERS.map(|key| profile.number(key));
    let health = profile.number("Health");
    let height = height(&profile, &hitbox);
    let body = rules.blocked.map(|rule| body(&profile, &hitbox, rule));
    if movement.gravity > 0.0 {
        caveats.extend(rest_caveat(&profile));
        if movement.fall_speed.is_some() && profile.number("TerminalVelocityDrag") > 0.0 {
            caveats.push("it slows down gradually to its highest speed of falling in Aimbeast");
        }
    }
    let mut bot = Bot {
        character: Character {
            name: name.to_owned(),
            hitbox: Hitbox {
                only_headshots: rules.only_headshots,
                ..hitbox
            },
            eye_height: 0.0,
            health,
            regeneration: regeneration(&profile, health),
            hit_pause: HIT_PAUSE,
            invincible: profile.flag("Invincible?"),
            knockback: rules.knockback[usize::from(is_off_ground(&profile))],
            movement,
        },
        patterns: moves.patterns,
        patterns_in_order: moves.in_order,
        pattern_time: moves.time,
        waits: moves.waits,
        keeps_view: profile.flag("LockRotationOnSpawn?"),
        blocks: profile.flag("EnableBotCollisions?"),
        respawn_delay: rules.delay,
        free_radius: rules.free_radius,
        free_box: rules.free_box,
        is_helper: false,
        pushes: Vec::new(),
        boost: moves.boost,
        dash: None,
        freeze: moves.freeze,
        approach: None,
        gun: None,
        blast: 0.0,
        scores: factors != [0.0; 3],
    };
    bot.dash = blinks::read(&profile, &bot, &mut caveats);
    caveats.extend(early_moves(&bot).filter(|_| !moves.hovers));
    caveats.extend((rules.slows && bot.waits).then_some(slowing::NOT_SLOWED));
    ReadBot {
        bot: profile.sourced(bot, caveats),
        height,
        body,
        factors,
        worth: moves.worth,
    }
}

/// Says how a bot that falls rests lower on the ground than in Aimbeast, if it does.
fn rest_caveat(profile: &Profile) -> Option<&'static str> {
    let is_raised = added_height(profile) != Range::default();
    is_raised.then_some("it falls down to the ground, but its target stays above that in Aimbeast")
}

/// Reads how high the target of a bot is where it appears. The target can be above
/// the body that moves, which is as high (docs/porting-open-questions.md,
/// question 4).
fn height(profile: &Profile, hitbox: &Hitbox) -> Height {
    let keeps = profile.flag("KeepSpawnHeightFromGround?");
    let in_air = profile.flag("SpawnInAir?");
    let half = hitbox.height / 2.0;
    let gap = profile.number("CapsuleHeightMin");
    let body = match (keeps, in_air) {
        (_, false) => gap + half,
        (true, true) => gap,
        (false, true) => 0.0,
    };
    let added = added_height(profile);
    Height {
        is_from_ground: !keeps && !in_air,
        above: Range::new(body + added.min, body + added.max),
    }
}

/// Reads where the capsule of a bot is where it appears, which its target can be far above
/// (docs/porting-open-questions.md, question 4).
fn body(profile: &Profile, hitbox: &Hitbox, rule: Rule) -> Body {
    let keeps = profile.flag("KeepSpawnHeightFromGround?");
    let in_air = profile.flag("SpawnInAir?");
    let half = hitbox.height / 2.0;
    let gap = profile.number("CapsuleHeightMin");
    let lift = if in_air { 0.0 } else { half };
    Body {
        rule,
        radius: hitbox.radius,
        half,
        rise: (keeps || !in_air).then_some(gap + lift),
    }
}

/// Returns how far the target of a bot always is above the body that moves,
/// besides the height of the spawn point.
fn added_height(profile: &Profile) -> Range {
    if profile.flag("KeepSpawnHeightFromGround?") {
        return Range::default();
    }
    let [switch, min, max] = [
        "RandomHeightFromGround?",
        "HeightFromGroundMin",
        "HeightFromGroundMax",
    ];
    profile.switched_range(switch, min, max)
}

/// Tells whether hits push a bot as if it were in the air, which only depends on where its
/// target appears (docs/porting-followup.md, C-005).
fn is_off_ground(profile: &Profile) -> bool {
    let Range { min, max } = added_height(profile);
    let highest = min.abs().max(max.abs());
    profile.flag("KeepSpawnHeightFromGround?") || highest > ON_GROUND
}

/// Tells whether the target of a bot stays above the ground on which the bot
/// itself stands.
fn stays_up(profile: &Profile) -> bool {
    let is_raised = !profile.flag("SpawnInAir?") && added_height(profile) != Range::default();
    profile.flag("KeepSpawnHeightFromGround?") || is_raised
}

/// Reads the shape and size of a bot.
fn hitbox(profile: &Profile, caveats: &mut Vec<&'static str>) -> Hitbox {
    let kind = profile.text("BotType").to_ascii_uppercase();
    let switch = match kind.as_str() {
        "SPHERE" => "SphereRandomRadius?",
        "BOX" => "BoxRandomDimensions?",
        "HUMAN" => "HumanRandomDimensions?",
        _ => "CapsuleRandomDimensions?",
    };
    if profile.flag(switch) {
        caveats.push("its size is the mean of the random ones in Aimbeast");
    }
    let size = |name: &str| {
        let [min, max] = ["Min", "Max"].map(|end| format!("{name}{end}"));
        profile.switched_range(switch, &min, &max).mean()
    };
    let body = |shape, radius, height| Hitbox {
        shape,
        radius,
        height,
        head: None,
        only_headshots: false,
    };
    match kind.as_str() {
        "SPHERE" => {
            let radius = BODY_RADIUS * size("SphereRadius");
            body(Shape::Sphere, radius, 2.0 * radius)
        }
        "BOX" => {
            let [width, length] = ["BoxWidth", "BoxLength"].map(size);
            if width != length {
                caveats.push("its body gets the same length and width");
            }
            let radius = BODY_RADIUS * f64::midpoint(width, length);
            body(Shape::Box, radius, 2.0 * BODY_RADIUS * size("BoxHeight"))
        }
        "HUMAN" => {
            caveats.push("its human body becomes a cylinder of about the same size");
            let scale = size("HumanBodyScale");
            body(Shape::Cylinder, HUMAN_RADIUS * scale, HUMAN_HEIGHT * scale)
        }
        _ => capsule(profile, size, caveats),
    }
}

/// Reads a capsule, which is a ball if it has no straight part.
fn capsule(
    profile: &Profile,
    size: impl Fn(&str) -> f64,
    caveats: &mut Vec<&'static str>,
) -> Hitbox {
    let width = size("CapsuleRadius");
    let radius = CAPSULE_RADIUS * width;
    let length = size("CapsuleHeight");
    let is_ball = length as f32 <= SHORTEST as f32;
    if !is_ball {
        caveats.push("its body has round ends in Aimbeast");
    }
    let head_radius = HEAD_RADIUS * size("CapsuleHeadRadius");
    let full = capsule_height(radius, length);
    let (shape, height) = if is_ball {
        (Shape::Sphere, 2.0 * radius)
    } else {
        (Shape::Cylinder, full)
    };
    let gap = profile.signed("CapsuleHeadVerticalOffset") * HEAD_STEP * width;
    Hitbox {
        shape,
        radius,
        height,
        head: (!profile.flag("CapsuleHideHead?")).then_some(Head {
            radius: head_radius,
            offset: gap + (full - height) / 2.0 + head_radius,
        }),
        only_headshots: false,
    }
}

/// Reads how much health a bot gains in a second. One with a life time loses all
/// of it until then.
fn regeneration(profile: &Profile, health: f64) -> f64 {
    let life = profile.number("LifeTime");
    if profile.flag("LifeTime?") && life > 0.0 {
        return -health / life;
    }
    let interval = profile.number("HealthRegenInterval");
    if profile.flag("EnableHealthRegen?") && interval > 0.0 {
        return profile.number("HealthRegenAmount") / interval;
    }
    0.0
}

/// Reads what moves or stops a bot. Some bots walk like the player. Those whose target stays
/// above the ground float, but their body below it moves as well as on the ground. Any other one
/// only takes new directions in the air if its file says so (docs/porting-followup.md, C-012).
fn physics(profile: &Profile, rules: &Rules) -> Movement {
    let stays_up = stays_up(profile);
    let own = Movement {
        speed: profile.number("MovementSpeed"),
        directions: Directions::default(),
        crouch_speed: profile.number("MovementSpeed"),
        acceleration: profile.number("MovementAcceleration"),
        friction: profile.number("GroundFriction"),
        braking_friction: profile.number("BrakingFriction"),
        braking_deceleration: profile.number("BrakingDeceleration"),
        air_control: if stays_up {
            1.0
        } else {
            profile.number("AirControl")
        },
        air_friction: 0.0,
        keeps_direction: !stays_up && !profile.flag("ForceMaxAirAcceleration?"),
        gravity: if stays_up {
            0.0
        } else {
            profile.number("GravityScale") * rules.gravity
        },
        jump_speed: profile.number("JumpVelocity"),
        air_jumps: None,
        keeps_jumping: false,
        fall_speed: profile
            .flag("LimitTerminalVelocity?")
            .then(|| profile.number("TerminalVelocity")),
        step_height: profile.number("MaxStepHeight"),
        steepest_slope: profile.number("MaxWalkableFloorAngle"),
        bounces: false,
        flight: None,
        jetpack: None,
    };
    if !profile.flag("UseCharMovSettings?") {
        return own;
    }
    let player = &rules.player;
    Movement {
        speed: player.speed,
        crouch_speed: player.crouch_speed,
        acceleration: player.acceleration,
        friction: player.friction,
        braking_friction: player.braking_friction,
        braking_deceleration: player.braking_deceleration,
        ..own
    }
}
