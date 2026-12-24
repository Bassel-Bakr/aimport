//! Reads the player, the bots and the weapons from the profile sections of a
//! KovaaKs scenario (docs/kovaaks-sce-format.md, sections 3.4 and 4.2 to 4.6).

/// Tests with the recorded tables.
#[cfg(test)]
mod tests;

use crate::common::ability::{ROUNDING, SHORTEST_TRY, tries_after};
use crate::common::rise::Rise;
use crate::common::turns::turns;
use crate::file::format::Section;
use crate::file::kinds::{BOT, CHARACTER, DODGE, MELEE, ROTATION, WEAPON};
use crate::file::names::{split_extension, split_names, weighted};
use crate::file::profiles::Profiles;
use crate::file::text::parse_vector;
use crate::map::read::distance_to_body;
use crate::movement::rules;
use crate::weapon::{aiming, backfire};
use crate::{HEALTH_STEP, OUT_OF_REACH, STEEPEST_SLOPE};
use contracts::model::profiles::{
    AirJumps, Bot, Change, Character, ClearView, Directions, FARTHEST, Falloff, First, Flight,
    Half, Head, Heading, Held, Hitbox, Jetpack, Jumps, Knockback, Magazine, Movement, Pattern,
    Projectile, Push, Range, Reaction, Recoil, Shape, Slowdown, Spread, Start, Swing, WallTurn,
    Weapon,
};
use contracts::model::{BotKind, Bots, HitDamage, Order, Sourced};
use support::settings::{Settings, parse_number, parse_signed};

/// Delay in seconds that nobody notices.
const FRAME: f64 = 0.02;

/// Time in seconds of one frame in the game. Players decide about it, and many who train to aim have
/// a screen for 240 frames in a second.
const PLAYED_FRAME: f64 = 1.0 / 240.0;

/// Seconds of fuel that last for a whole run.
const ENDLESS: f64 = 100.0;

/// Distance in cm that a projectile must be able to fly, so that it can hit anybody.
const NEAREST: f64 = 100.0;

/// Part of the time between two shots that the time of another weapon may differ by without being a loss.
const SAME_PAUSE: f64 = 0.2;

/// Reason for a weapon that only shoots in the sights.
const NO_SIGHTS: &str = "it also shoots without aiming down the sights";

/// Reason for two weapons that become one.
const TOGETHER: &str = "it and the weapon that shoots with it are one, so a shot counts as one hit";

/// Reason for the bots of several rotations.
pub(crate) const ONE_ORDER: &str =
    "the bots of all slots follow each other in one order, which differs if some live longer";

/// Reason for slots with different bots of which some come from a rotation.
pub(crate) const MIXED: &str =
    "every slot can have any of the bots, so the number of each bot varies";

/// Reason for a player with the inverted rule for what is in view.
pub(crate) const INVERTED: &str =
    "new bots appear anywhere, not only where the player looks if possible";

/// Share of its radius that a body keeps away from others in any case.
const OWN_ROOM: f64 = 1.5;

/// Reason for a character that hits or kills others to get health back.
pub(crate) const HEALING: &str = "its hits and kills give it no health back";

/// Distance in centimetres that a shot without a flight must reach to hit anybody.
const NO_REACH: f64 = 1.0;

/// Tells whether points in or out of the player's view are blocked.
pub(crate) fn blocks_view(player: &Settings) -> bool {
    let keys = ["BlockSpawnDistance", "BlockSpawnFOV"];
    keys.iter().all(|key| player.signed(key) > 0.0)
}

/// Reads the part of the player's view in which no bot appears.
pub(crate) fn clear_view(player: &Settings) -> Option<ClearView> {
    let is_clear = blocks_view(player) && !player.flag("InvertBlockedSpawn");
    is_clear.then(|| ClearView {
        angle: player.signed("BlockSpawnFOV"),
        reach: player.signed("BlockSpawnDistance"),
    })
}

/// Returns the radius around the middle of a body in which no other one like it appears. The game
/// measures from the spawn points, which are farther away from the bodies above them.
pub(crate) fn free_radius(body: &Settings) -> f64 {
    let own = OWN_ROOM * body.number("MainBBRadius").unwrap_or_default();
    let radius = body.signed("BlockedSpawnRadius").max(own);
    let distance = distance_to_body(body);
    (radius.powi(2) - distance.powi(2)).max(0.0).sqrt()
}

/// Reads what the player and the bots have in common.
pub(crate) fn character(name: &str, profile: &Settings, invincible: bool) -> Character {
    Character {
        name: name.to_owned(),
        hitbox: hitbox(profile),
        eye_height: parse_vector(profile.text("CameraOffset")).z + Rise::read(profile).camera(),
        health: profile.number("MaxHealth").unwrap_or_default(),
        regeneration: profile.signed("HealthRegenPerSec"),
        hit_pause: hit_pause(profile),
        invincible,
        knockback: profile.number("DamageKnockbackFactor").unwrap_or_default(),
        movement: movement(profile),
    }
}

/// Tells whether a character gets health back for its hits or kills.
pub(crate) fn heals(profile: &Settings) -> bool {
    let mut keys = ["HealthRegainedonkill", "LifeStealPercent"].into_iter();
    keys.any(|key| !profile.is_default(key))
}

/// Reads how much of its gain of health a character loses by a hit. Without a delay, hits do not
/// touch the gain. With one, the steps start again after it, so half a step is lost on top.
fn hit_pause(profile: &Settings) -> f64 {
    let delay = profile.number("HealthRegenDelay").unwrap_or_default();
    if delay > 0.0 {
        delay + HEALTH_STEP / 2.0
    } else {
        0.0
    }
}

/// Reads the main hitbox. A ball ignores its height.
fn hitbox(profile: &Settings) -> Hitbox {
    let number = |key| profile.number(key).unwrap_or_default();
    let radius = number("MainBBRadius");
    let shape = match profile.text("MainBBType") {
        "Spheroid" => Shape::Sphere,
        "Cuboid" => Shape::Box,
        _ => Shape::Cylinder,
    };
    let given_height = number("MainBBHeight");
    let height = if shape == Shape::Sphere {
        radius * 2.0
    } else {
        given_height
    };
    let head_radius = number("MainBBHeadRadius");
    let gap = profile.signed("MainBBHeadOffset") + (given_height - height) / 2.0;
    Hitbox {
        shape,
        radius,
        height,
        head: profile.flag("MainBBHasHead").then_some(Head {
            radius: head_radius,
            offset: gap + head_radius,
        }),
        only_headshots: profile.flag("HeadshotOnly"),
    }
}

/// Reads how a character moves. One that cannot jump off the ground has no jumps in the air
/// either, and a flying one has all of its acceleration whatever its control in the air is
/// (docs/porting-followup.md, C-002).
pub(crate) fn movement(profile: &Settings) -> Movement {
    let flies = profile.flag("IsFlyer");
    let number = |key| profile.number(key).unwrap_or_default();
    let old_jump = profile.number("JumpVelocity");
    let jump_speed = old_jump.unwrap_or_else(|| number("JumpVelocityMax"));
    let air_jumps = AirJumps {
        count: number("AirJumpCount") as u32,
        speed: number("AirJumpVelocity"),
    };
    let movement = Movement {
        speed: number("MaxSpeed"),
        directions: directions(profile),
        crouch_speed: number("MaxCrouchSpeed"),
        acceleration: number("Acceleration"),
        friction: number("Friction"),
        braking_friction: number("BrakingFrictionFactor"),
        braking_deceleration: number("BrakingDeceleration"),
        air_control: if flies { 1.0 } else { number("AirControl") },
        air_friction: number("AerialFriction"),
        keeps_direction: false,
        gravity: number("Gravity"),
        jump_speed,
        air_jumps: Some(air_jumps).filter(|air| air.count > 0 && jump_speed > 0.0),
        keeps_jumping: profile.flag("CanPogoJump"),
        fall_speed: Some(number("TerminalVelocity")).filter(|speed| *speed > 0.0),
        step_height: number("StepUpHeight"),
        steepest_slope: STEEPEST_SLOPE,
        bounces: profile.flag("BounceOffWalls"),
        flight: flies.then(|| Flight {
            up_speed: number("FlightVelocityUp"),
            down_speed: number("FlightVelocityDown"),
            up_acceleration: number("FlightAccelUp"),
            down_acceleration: number("FlightAccelDown"),
        }),
        jetpack: profile.flag("HasJetpack").then(|| Jetpack {
            acceleration: number("JetpackThrust"),
            speed: number("JetpackMaxZVelocity"),
            air_control: number("JetpackAirControlWithThrust"),
            delay: number("JetpackActivationDelay"),
        }),
    };
    rules::apply(profile, movement)
}

/// Reads how the direction changes the speed and the way of a character. Ahead,
/// nothing does, and on a way back and sideways a third of what is lost on the way
/// back comes again (docs/porting-followup.md, C-008).
fn directions(profile: &Settings) -> Directions {
    let factor = |key| profile.number(key).unwrap_or(1.0);
    let back = factor("BackSpeedMult");
    let part = match factor("ForwardSpeedBias") {
        bias if bias > 0.0 => bias,
        _ => 1.0,
    };
    Directions {
        sideways: factor("StrafeSpeedMult"),
        back,
        back_sideways: back + (1.0 - back) / 3.0,
        ahead_part: part,
        back_part: part,
    }
}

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

/// Reads a movement pattern for a bot that moves in some way. It jumps and uses
/// a jetpack with the same input, and flies up and down with the inputs for
/// jumping and crouching.
pub(crate) fn pattern(name: &str, weight: f64, profile: &Settings, movement: &Movement) -> Pattern {
    let swing = |toggle, keys: [&str; 2], factors: [&str; 2]| {
        let time = profile.range(keys[0], keys[1]);
        let factor = |key| profile.number(key).unwrap_or(1.0);
        profile.flag(toggle).then(|| Swing {
            there: time.times(factor(factors[0])),
            back: time.times(factor(factors[1])),
            pause: Range::default(),
        })
    };
    let sideways = swing(
        "ToggleLeftRight",
        ["MinLRTimeChange", "MaxLRTimeChange"],
        ["LeftStrafeTimeMult", "RightStrafeTimeMult"],
    );
    let [min, max] = ["MinTargetDistance", "MaxTargetDistance"].map(|key| profile.signed(key));
    let distance = Range::new(min, max.max(min));
    let keeps_distance = distance.min > 0.0 || distance.max < FARTHEST;
    let can_jump = movement.jetpack.is_some() || movement.jump_speed > 0.0;
    Pattern {
        name: name.to_owned(),
        weight,
        time: own_time(profile),
        sideways: sideways.map(|swing| Swing {
            pause: profile.range("StrafeSwapMinPause", "StrafeSwapMaxPause"),
            ..swing
        }),
        forward: swing(
            "ToggleForwardBack",
            ["MinFBTimeChange", "MaxFBTimeChange"],
            ["ForwardTimeMult", "BackTimeMult"],
        ),
        upward: movement.flight.and_then(|_| upward(profile)),
        slope: None,
        first: first(profile),
        jumps: jumps(profile).filter(|_| movement.flight.is_none() && can_jump),
        crouching: None,
        distance: keeps_distance.then_some(distance),
        turns: returns(profile, profile.flag("ToggleLeftRight")),
        walls: at_walls(profile),
        reaction: reaction(profile).filter(|_| movement.speed > 0.0),
    }
}

/// Returns how long a bot takes a pattern that has its own time for that. Only its longest time
/// decides whether it does (docs/porting-followup.md, C-013).
fn own_time(profile: &Settings) -> Option<Range> {
    let [min, max] = ["MinProfileChangeTime", "MaxProfileChangeTime"];
    let counts = profile.number(max).is_some_and(|max| max > 0.0);
    counts.then(|| profile.range(min, max))
}

/// Returns when a bot turns around because of a wall. It reacts either to each touch, or to its own low
/// speed.
fn at_walls(profile: &Settings) -> Option<WallTurn> {
    let is_touch = profile.flag("CounterStrafeOnCollision");
    let speed = profile.number("BlockedMovementPercent");
    let speed = speed.filter(|speed| !is_touch && *speed > 0.0);
    (is_touch || speed.is_some()).then(|| WallTurn {
        delay: profile.range("BlockedMovementReactionMin", "BlockedMovementReactionMax"),
        speed,
        gap: 0.0,
        ahead: false,
    })
}

/// Reads how a bot reacts to hits, if it does that more than once and it can show
/// (docs/porting-followup.md, C-014).
fn reaction(profile: &Settings) -> Option<Reaction> {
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

/// Returns the first directions of a bot, which a missing setting means too.
fn first(profile: &Settings) -> First {
    let start = |toggle, key, there, back, usual| {
        let half = match profile.text(key) {
            "Random" => return None,
            text if text == there => Half::There,
            text if text == back => Half::Back,
            _ => usual,
        };
        let returns = returns(profile, toggle == "ToggleLeftRight");
        profile.flag(toggle).then_some(Start { half, returns })
    };
    let sideways = "InitialRightMovementState";
    let forward = "InitialForwardMovementState";
    First {
        sideways: start("ToggleLeftRight", sideways, "Left", "Right", Half::Back),
        forward: start("ToggleForwardBack", forward, "Forward", "Back", Half::There),
        upward: None,
    }
}

/// Tells whether a bot takes its first direction to the sides, or ahead and back, again in each life
/// and with each change of its profile.
fn returns(profile: &Settings, sideways: bool) -> bool {
    profile.text(if sideways {
        "InitialLeftRightStrafeResetBehavior"
    } else {
        "InitialForwardBackStrafeResetBehavior"
    }) == "EverySpawn"
}

/// Reads how a bot that does not fly uses its jump key, if it does. If it takes turns with the
/// key for crouching, its chances do not matter (docs/porting-followup.md).
fn jumps(profile: &Settings) -> Option<Jumps> {
    if let Some(Swing { there, pause, .. }) = turns(profile) {
        return Some(Jumps {
            interval: there,
            held: Held::InTurns { pause },
        });
    }
    let chance = profile.number("JumpFrequency")?.min(1.0);
    (chance > 0.0).then(|| Jumps {
        interval: profile.range("MinJumpTime", "MaxJumpTime"),
        held: Held::ByChance(chance),
    })
}

/// Says what is lost of how a bot flies up and down, if it flies.
pub(crate) fn vertical_caveat(profile: &Settings, body: &Settings) -> Option<&'static str> {
    let is_used = |key| profile.signed(key) > 0.0;
    let in_turns = profile.flag("AlterateJumpCrouchInput");
    match (is_used("JumpFrequency"), is_used("CrouchInAirFrequency")) {
        _ if in_turns || !body.flag("IsFlyer") => None,
        (true, true) => Some("it flies up and down in turn instead of by chance"),
        (false, false) => None,
        _ => Some("a bot that only flies up or only down stays at its height"),
    }
}

/// Says what is lost if the jumps in the air also turn the movement of a bot.
pub(crate) fn air_jump_caveat(bot: &Bot, body: &Settings) -> Option<&'static str> {
    let mut patterns = bot.patterns.iter();
    let has_jumps = bot.character.movement.air_jumps.is_some()
        && patterns.any(|pattern| pattern.value.jumps.is_some());
    let turns = has_jumps && bot.moves_level() && body.signed("AirJumpExtraControl") != 0.0;
    turns.then_some("its jumps in the air do not turn it to its new direction at once")
}

/// Says what is lost of the jetpack of a bot, if it uses one.
pub(crate) fn jetpack_caveats(
    bot: &Bot,
    body: &Settings,
) -> impl Iterator<Item = &'static str> + use<> {
    let mut patterns = bot.patterns.iter();
    let is_used = bot.character.movement.jetpack.is_some()
        && patterns.any(|pattern| pattern.value.jumps.is_some());
    let number = |key| body.number(key).unwrap_or_default();
    let starts_late = number("JetpackActivationDelay") > FRAME;
    let ends = number("JetpackFullFuelTime") < ENDLESS;
    [
        (starts_late, "its jetpack starts without a delay"),
        (ends, "the fuel of its jetpack never ends"),
    ]
    .into_iter()
    .filter(move |(is_lost, _)| is_used && *is_lost)
    .map(|(_, caveat)| caveat)
}

/// Reads how a flying bot moves up and down, if it does both.
fn upward(profile: &Settings) -> Option<Swing> {
    let inputs = ["JumpFrequency", "CrouchInAirFrequency"];
    let does_both = inputs.iter().all(|key| profile.signed(key) > 0.0);
    let by_chance = does_both.then(|| Swing {
        there: profile.range("MinJumpTime", "MaxJumpTime"),
        back: profile.range("MinCrouchTime", "MaxCrouchTime"),
        pause: Range::default(),
    });
    turns(profile).or(by_chance)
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

/// Reads the profile of a character.
pub(crate) fn body<'a>(
    profiles: &Profiles<'a>,
    name: &str,
    named_by: &[String],
) -> Sourced<Settings<'a>> {
    let mut found = profiles.find(&CHARACTER, name, named_by);
    rules::forget_unused(&mut found);
    let jump = found.value.range("JumpVelocityMin", "JumpVelocityMax");
    let varies = found.value.is_default("JumpVelocity") && jump.min < jump.max;
    if varies {
        found.caveat("the height of its jumps varies, so the highest is used")
    } else {
        found
    }
}

/// Returns the names of the bots that can be in a slot.
pub(crate) fn slot(profiles: &Profiles, slot: &str) -> Vec<String> {
    let (name, extension) = split_extension(slot, &["bot", "rot"]);
    let is_rotation = extension.eq_ignore_ascii_case("rot");
    match is_rotation.then(|| rotation(profiles, name)).flatten() {
        Some(rotation) => {
            let kinds = rotation.value.kinds.into_iter();
            kinds.map(|kind| kind.name).collect()
        }
        None => vec![name.to_owned()],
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

/// Returns the names of the bots that a slot can have with their spawn groups: those of its
/// rotation, or the one with its name.
pub(crate) fn spawn_groups(
    profiles: &Profiles,
    name: &str,
    rotation: Option<&Sourced<Bots>>,
) -> Vec<(String, i32)> {
    let kinds = rotation.map(|rotation| rotation.value.kinds.iter());
    let names = kinds.map(|kinds| kinds.map(|kind| kind.name.clone()).collect());
    let names: Vec<String> = names.unwrap_or_else(|| vec![name.to_owned()]);
    let group = |name: &String| profiles.find(&BOT, name, &[]).value.signed("SpawnGroup") as i32;
    let groups = names.iter().map(group).collect::<Vec<_>>();
    names.into_iter().zip(groups).collect()
}

/// Returns the bots of several slots in the order in which they appear, as long as all of them live equally
/// long. This needs a rotation in each slot, and all of the same length without any chance.
pub(crate) fn one_order(profiles: &Profiles, slots: &[&str]) -> Option<Vec<BotKind>> {
    let turns = slots.iter().map(|slot| {
        let (name, extension) = split_extension(slot, &["bot", "rot"]);
        let is_rotation = extension.eq_ignore_ascii_case("rot");
        let found = is_rotation
            .then(|| rotation(profiles, name))
            .flatten()?
            .value;
        (found.order == Order::InTurn).then_some(found.kinds)
    });
    let turns: Vec<_> = turns.collect::<Option<_>>()?;
    let count = turns.first()?.len();
    let is_even = slots.len() > 1 && turns.iter().all(|kinds| kinds.len() == count);
    let order = (0..count).flat_map(|turn| turns.iter().map(move |kinds| kinds[turn].clone()));
    is_even.then(|| order.collect())
}

/// Reads the bots of a rotation, with weights that add up to 1. They only
/// appear in turn if no weight matters.
pub(crate) fn rotation(profiles: &Profiles, name: &str) -> Option<Sourced<Bots>> {
    profiles.section(&ROTATION, name)?;
    let found = profiles.find(&ROTATION, name, &[]);
    let entries = weighted(&found.value, "ProfileNames", "ProfileWeights");
    let total: f64 = entries.iter().map(|(_, weight)| weight).sum();
    let first = entries.first()?.1;
    let is_even = entries.iter().all(|(_, weight)| *weight == first);
    let is_random = found.value.flag("Randomized");
    let kinds = entries.iter().map(|(name, weight)| BotKind {
        name: (*name).to_owned(),
        weight: weight / total,
        profile: None,
    });
    let bots = Bots {
        kinds: kinds.collect(),
        order: if !is_random && is_even {
            Order::InTurn
        } else {
            Order::Random
        },
        ..Bots::default()
    };
    let first = entries.first()?.0;
    let has_others = entries.iter().any(|(name, _)| *name != first);
    let repeats = is_random && has_others && !found.value.flag("AllowRepeatEntries");
    let mut bots = found.map(|_| bots);
    if repeats {
        bots = bots.caveat("a bot of the rotation may appear twice in a row here");
    }
    Some(if is_random || is_even {
        bots
    } else {
        bots.caveat("bots of a rotation appear at random by their weight, not in turn")
    })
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

/// Returns the side to which a bot moves for a whole run, if its only movement pattern always
/// starts with the same one and keeps it for that long.
pub(crate) fn only_side(
    profiles: &Profiles,
    patterns: &[Sourced<Pattern>],
    named_by: &[String],
    run: f64,
) -> Option<Heading> {
    let [pattern] = patterns else {
        return None;
    };
    let pattern = &pattern.value;
    let turns = pattern.forward.is_some() || pattern.distance.is_some();
    let swing = pattern.sideways.filter(|_| !turns)?;
    let profile = profiles.find(&DODGE, &pattern.name, named_by).value;
    let (side, time) = match profile.text("InitialRightMovementState") {
        "Random" => return None,
        "Left" => (Heading::Left, swing.there),
        _ => (Heading::Right, swing.back),
    };
    (time.min >= run).then_some(side)
}
