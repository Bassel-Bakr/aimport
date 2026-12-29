//! Reads the bots from their `.bot` files.

use crate::AIMBEAST;
use std::collections::BTreeMap;

use crate::body::read::{decay_caveat, hitbox, physics, regeneration};

use crate::dash;
use crate::file::files::{Files, Losses, Profile, Purpose};
use crate::file::presets::BOT_RECORDS;
use crate::file::schema::BOT;
use crate::flight::level;
use crate::movement::waiting::early_moves;
use crate::reaction::slowing;
use crate::read::movement;
use crate::score::write::SCORE_MULTIPLIERS;
use crate::spawn::blocked::{Body, Rule};
use crate::spawn::heights::{
    Height, Need, body, height, is_off_ground, rest_caveat, stands_below, stays_up, sunk_caveat,
};
use crate::spawn::read::Room;
use contracts::scenario::profiles::{Bot, Character, Hitbox, Movement, Range};
use contracts::scenario::{BotKind, Sourced};

/// Records of a bot that the neutral scenario has no place for.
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

/// Records of a bot that only matter if it moves, and that the neutral scenario has no place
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
    /// The area around each bot in which no other one appears.
    pub room: Room,
    /// Radius around the middle of the player in which no bot appears.
    pub player_radius: f64,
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
            places: Vec::new(),
            profile: Some(found.bot.clone()),
        });
    }
    all
}

/// Reads how the body of a bot moves in a scenario that is played, which is the same if only its target flies (`AB_M_BOT` 15639 to 16080). The game takes its speed and its control
/// in the air as they are, also below 0.
fn played(profile: &Profile, rules: &Rules) -> Movement {
    let movement = physics(profile, &rules.player, rules.gravity, false);
    let own = |key: &str| (!profile.flag("UseCharMovSettings?")).then(|| profile.signed(key));
    let [speed, crouch_speed] =
        [movement.speed, movement.crouch_speed].map(|speed| own("MovementSpeed").unwrap_or(speed));
    let acceleration = own("MovementAcceleration").unwrap_or(movement.acceleration);
    Movement {
        speed,
        crouch_speed,
        acceleration,
        air_control: profile.signed("AirControl"),
        fall_speed: None,
        ..movement
    }
}

/// Reads a bot.
fn read(name: &str, rules: &Rules, files: &mut Files) -> ReadBot {
    let profile = files.load(&BOT, &BOT_RECORDS, name);
    let mut caveats = profile.losses(LOSSES);
    caveats.extend(decay_caveat(&profile));
    let walks = files.purpose == Purpose::Play && stands_below(&profile);
    let floats = stays_up(&profile) && !walks;
    let mut movement = physics(&profile, &rules.player, rules.gravity, floats);
    let hitbox = hitbox(&profile, &mut caveats);
    let radius = hitbox.radius;
    let moves = movement::read(&profile, &hitbox, &mut movement, files, &mut caveats);
    if !moves.patterns.is_empty() {
        caveats.extend(profile.losses(MOVING_LOSSES));
    }
    if files.purpose != Purpose::Play {
        caveats.extend(level::share(&profile, &moves.patterns, &mut movement));
    }
    if files.purpose == Purpose::Play {
        movement = played(&profile, rules);
    }
    let factors = SCORE_MULTIPLIERS.map(|key| profile.number(key));
    let health = profile.number("Health");
    let height = height(&profile, &hitbox);
    let body = rules.blocked.map(|rule| body(&profile, &hitbox, rule));
    caveats.extend(sunk_caveat(&profile));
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
            hit_pause: AIMBEAST.body_write.hit_pause,
            invincible: profile.flag("Invincible?"),
            knockback: rules.knockback[usize::from(is_off_ground(&profile))],
            movement,
        },
        patterns: moves.patterns,
        patterns_in_order: moves.in_order,
        patterns_once: Vec::new(),
        pattern_time: moves.time,
        waits: moves.waits,
        keeps_view: profile.flag("LockRotationOnSpawn?"),
        finds_late: false,
        team: None,
        blocks: profile.flag("EnableBotCollisions?"),
        respawn_delay: rules.delay,
        hidden: 0.0,
        group: None,
        free_radius: rules.room.radius(radius),
        free_box: rules.room.sides(radius),
        player_radius: rules.player_radius,
        is_helper: false,
        pushes: Vec::new(),
        shove: None,
        boost: moves.boost,
        dash: None,
        freeze: moves.freeze,
        approach: None,
        gun: None,
        blast: 0.0,
        bite: 0.0,
        jaw: 0.0,
        touch: None,
        scores: factors != [0.0; 3],
    };
    bot.dash = dash::read::read(&profile, &bot, &mut caveats);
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
