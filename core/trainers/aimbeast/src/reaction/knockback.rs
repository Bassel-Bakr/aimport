//! Decides how hard the hits of a new weapon push the bots.
//!
//! In the game, every hit on a bot adds the same speed along the shot, whatever its damage is.
//! One record of the weapon counts for bots whose target appears at the height of their body,
//! and another one for all others. Every new bot is of the first kind, but both records get the
//! same number (docs/porting-followup.md, C-005). For projectiles, the first one counts for bots
//! on the ground.
//!
//! A hit also lifts the bot off the ground until it lands again, where nothing slows it down and
//! it cannot jump. So a bot that only walks gets half of the push and moves freely in the air.
//! One that stands still would slide away, and one that jumps now and then would jump less
//! often, so these get none.
//!
//! The push of a hit that kills a bot waits until the same body becomes the next bot, which then
//! starts with it. One that moves by itself or touches the ground soon loses that speed. One that
//! floats and stands still keeps it for good, so no bot is pushed if there is one of these.

use crate::common::kinds::shared;
use crate::common::weapons::PUSH;
use crate::common::weapons::first_weapon;
use crate::common::weapons::merged_bullets;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::number;
use crate::reaction::hits::Hits;
use contracts::model::BotKind;
use contracts::model::Scenario;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Knockback;
use contracts::model::profiles::Range;
use contracts::model::profiles::Weapon;

/// Share of its time in the air from which a bot is hardly ever on the ground.
const NEARLY_ALWAYS: f64 = 0.9;

/// Part of its push that a bot gets if it only walks. In simulations, it then goes about as
/// far as one that stays on the ground.
const LIFTED: f64 = 0.5;

/// Control in the air of a bot that moves there as it does on the ground.
const FULL_CONTROL: f64 = 1.0;

/// Reason for bots that hits push differently.
const SHARED: &str = "all bots are pushed equally hard, so the most common one decides how hard";

/// Reason for a weapon whose pushes lift bots that only walk.
const HALF: &str =
    "a push also lifts a bot into the air, where nothing slows it down, so it is only half as hard";

/// Reason for a weapon whose pushes would change how a bot stands or jumps.
const NO_PUSH: &str = "a push lifts a bot into the air, where it would slide away or could not jump, so these hits do not push any";

/// Reason for a weapon whose pushes would let a bot drift that floats and stands still.
const NEXT_BOT: &str = "a push would also move the next bot, and nothing stops one that floats and stands still, so these hits do not push any";

/// Reason for a bot that gets full control in the air.
const FREE: &str =
    "it moves as well in the air as on the ground, because pushes lift it off the ground";

/// Reason for a weapon whose hits on the head push harder.
const HEADS: &str = "a hit on the head pushes it only as hard as one on the body";

/// Reason for a weapon whose projectiles explode.
const EXPLOSIONS: &str = "Aimbeast pushes a bot along the shot and not away from the explosion";

/// Reason for a weapon whose pushes are level.
const LEVEL: &str = "Aimbeast pushes a bot along the shot and not level";

/// Reason for a weapon whose level pushes are random.
const VARIES: &str = "each hit pushes it equally hard, with the mean of the random speeds";

/// Reason for a weapon that also pushes up or down.
const UPWARD: &str = "a hit does not push it up or down by itself";

/// Returns the records of a weapon for how hard it pushes the bots, and adds the reasons for
/// what is not the same. There are none if it moves no bot that survives a hit. What a push does also
/// depends on how much of its time each bot is in the air.
pub(crate) fn records(
    weapon: &Weapon,
    model: &Scenario,
    time_in_air: fn(&Bot) -> f64,
    reasons: &mut Vec<&'static str>,
) -> Vec<NamedValue> {
    let Some(hits) = PushingHits::new(weapon, model, time_in_air) else {
        return Vec::new();
    };
    let Some((speed, differs)) = hits.shared_speed() else {
        return Vec::new();
    };
    if !hits.bots().any(|bot| hits.moves(bot)) {
        return Vec::new();
    }
    if speed.is_some_and(|speed| speed != 0.0) && hits.would_drift() {
        reasons.push(NEXT_BOT);
        return Vec::new();
    }
    reasons.extend(differs.then_some(SHARED));
    let Some(speed) = speed else {
        reasons.push(NO_PUSH);
        return Vec::new();
    };
    let is_half = |bot| hits.only_walks(bot) && hits.speed(bot) == Some(speed);
    let Knockback { level, up, .. } = hits.knockback;
    let bullet = weapon.projectile;
    let losses = [
        (
            bullet.is_some_and(|it| it.explosion_radius > 0.0),
            EXPLOSIONS,
        ),
        (speed != 0.0 && hits.bots().any(is_half), HALF),
        (hits.bots().any(|bot| hits.depends_on_part(bot)), HEADS),
        (level != Range::default(), LEVEL),
        (level.min != level.max, VARIES),
        (up != Range::default(), UPWARD),
    ];
    let losses = losses.into_iter().filter(|(is_lost, _)| *is_lost);
    reasons.extend(losses.map(|(_, reason)| reason));
    let speed = number(speed * merged_bullets(weapon) / PUSH);
    vec![("GroundKnockback", speed.clone()), ("AirKnockback", speed)]
}

/// Returns the records of a bot that the hits of the new weapon lift off the ground although it
/// only walks, and adds the reason. Others need none.
pub(crate) fn bot_records(
    bot: &Bot,
    model: &Scenario,
    time_in_air: fn(&Bot) -> f64,
    reasons: &mut Vec<&'static str>,
) -> Vec<NamedValue> {
    let hits = first_weapon(model);
    let hits = hits.and_then(|weapon| PushingHits::new(weapon, model, time_in_air));
    if !hits.is_some_and(|hits| hits.lift(bot)) {
        return Vec::new();
    }
    reasons.push(FREE);
    vec![
        ("AirControl", number(FULL_CONTROL)),
        ("ForceMaxAirAcceleration?", Value::Bool(true)),
    ]
}

/// Tells whether the hits of the first weapon move a bot in the source.
pub(crate) fn is_moved(bot: &Bot, model: &Scenario, time_in_air: fn(&Bot) -> f64) -> bool {
    let hits = first_weapon(model);
    let hits = hits.and_then(|weapon| PushingHits::new(weapon, model, time_in_air));
    hits.is_some_and(|hits| hits.hits.is_survivor(bot) && hits.moves(bot))
}

/// Tells whether a bot stays at its place in the air, where nothing would stop it. One that cannot
/// speed up there does too, whatever its movement profiles are, and one that waits for a hit does
/// until then.
fn hovers(bot: &Bot) -> bool {
    let movement = &bot.character.movement;
    let steers = bot.moves_level() && movement.acceleration * movement.air_control > 0.0;
    movement.floats() && (bot.waits || !steers && !bot.moves_up())
}

/// How the hits of a weapon push the bots of a scenario.
struct PushingHits<'a> {
    /// The hits.
    hits: Hits<'a>,
    /// How they push.
    knockback: Knockback,
    /// All bots.
    kinds: &'a [BotKind],
    /// Returns how much of its time a bot is in the air.
    time_in_air: fn(&Bot) -> f64,
}

impl<'a> PushingHits<'a> {
    /// Takes a weapon and the bots of a scenario, if its hits push at all.
    fn new(weapon: &'a Weapon, model: &'a Scenario, time_in_air: fn(&Bot) -> f64) -> Option<Self> {
        Some(Self {
            hits: Hits::new(weapon, model),
            knockback: weapon.knockback?,
            kinds: &model.bots.value.kinds,
            time_in_air,
        })
    }

    /// Tells whether a bot moves and never leaves the ground by itself. Without any pattern, it
    /// stands still.
    fn only_walks(&self, bot: &Bot) -> bool {
        !bot.patterns.is_empty() && (self.time_in_air)(bot) == 0.0
    }

    /// Returns the targets that a single hit does not kill.
    fn survivors(&self) -> impl Iterator<Item = &'a BotKind> {
        self.kinds.iter().filter(|kind| {
            let bot = kind.profile.as_ref().map(|bot| &bot.value);
            bot.is_some_and(|bot| self.hits.is_survivor(bot))
        })
    }

    /// Returns the profiles of these bots.
    fn bots(&self) -> impl Iterator<Item = &'a Bot> {
        let bots = self.survivors().filter_map(|kind| kind.profile.as_ref());
        bots.map(|bot| &bot.value)
    }

    /// Returns the speed that a hit adds to every bot, and whether some should get another one.
    /// There is no speed if the most common bot must not be pushed.
    fn shared_speed(&self) -> Option<(Option<f64>, bool)> {
        shared(&self.survivors().collect::<Vec<_>>(), |bot| self.speed(bot))
    }

    /// Tells whether any bot would drift for good if it started with a push. Bots that a single hit
    /// kills count too, but not those that are left out.
    fn would_drift(&self) -> bool {
        let bots = self.kinds.iter().filter_map(|kind| kind.profile.as_ref());
        let mut targets = bots.map(|bot| &bot.value).filter(|bot| !bot.is_helper);
        targets.any(hovers)
    }

    /// Returns the speed that a hit should add to a bot. There is none if the source pushes the
    /// bot, but here it would slide away or be kept from jumping.
    fn speed(&self, bot: &Bot) -> Option<f64> {
        let level = self.knockback.level.mean();
        let [ground, air] = self.speeds(bot).map(|speed| speed + level);
        let time_in_air = (self.time_in_air)(bot);
        if self.only_walks(bot) || (time_in_air == 0.0 && ground == 0.0) {
            return Some(LIFTED * ground);
        }
        let is_kept = time_in_air >= NEARLY_ALWAYS || [ground, air] == [0.0; 2];
        is_kept.then_some(air)
    }

    /// Returns the speeds that depend on the bot, on the ground and in the air.
    fn speeds(&self, bot: &Bot) -> [f64; 2] {
        let part = if self.hits.only_heads_count(bot) {
            self.knockback.head_factor
        } else {
            1.0
        };
        let speeds = [self.knockback.ground, self.knockback.air];
        speeds.map(|speed| speed * part * bot.character.knockback)
    }

    /// Tells whether a hit moves a bot in the source in any way.
    fn moves(&self, bot: &Bot) -> bool {
        self.speed(bot) != Some(0.0) || self.knockback.up != Range::default()
    }

    /// Tells whether hits in the game lift a bot off the ground that only walks.
    fn lift(&self, bot: &Bot) -> bool {
        let is_target = self.hits.is_survivor(bot) && self.only_walks(bot);
        let speed = self.shared_speed().and_then(|(speed, _)| speed);
        is_target && speed.is_some_and(|speed| speed != 0.0) && !self.would_drift()
    }

    /// Tells whether hits on the head and on the body count for a bot, survive both, and push
    /// it differently.
    fn depends_on_part(&self, bot: &Bot) -> bool {
        let has_both = bot.character.hitbox.head.is_some() && !self.hits.only_heads_count(bot);
        let differs = self.knockback.head_factor != 1.0 && self.speeds(bot) != [0.0; 2];
        has_both && differs && self.hits.is_survived(bot, true)
    }
}
