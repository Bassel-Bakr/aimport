//! Reads the sprints of a bot from the abilities of its character, as a steady change of its speed.
//!
//! A sprint multiplies the highest speed of a bot by `SpeedModifier` for `AbilityDuration`. The bot
//! tries it like a dash (see [`super::dashes`]), so it sprints for a share of its time. Ahead, it always
//! does, and in the other directions only where the ability allows it. Within one sprint, its
//! acceleration limits how much faster or slower it gets. The model has no sprints, so the bot gets
//! the mean speed in each direction for good (docs/porting-followup.md, C-047).

use crate::dash::read::NO_LIMITS;
use crate::dash::read::hurts;
use crate::dash::read::is_limited;
use crate::dash::read::is_used;
use crate::dash::read::pause;
use contracts::model::Sourced;
use contracts::model::profiles::Character;
use contracts::model::profiles::Movement;
use support::settings::Settings;

/// Reason for sprints that become a steady speed.
const STEADY: &str = "its sprints become a steady speed that is as fast on average";

/// Reason for a bot that hits make sprint more often.
const HITS: &str = "hits do not make it sprint";

/// Smallest factor of the speed, so that slow sprints never stop a bot for good.
const LEAST: f64 = 0.01;

/// Keys that allow a sprint sideways, back and sideways at once, and back.
const SIDES: [&str; 3] = ["90DegreeSprint", "135DegreeSprint", "180DegreeSprint"];

/// What sprints add to the speed of a bot on average, as shares of its own speed.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Gains {
    /// Ahead.
    ahead: f64,
    /// Sideways, back and sideways at once, and back.
    sides: [f64; 3],
}

/// Changes the speed of a bot with this character by its sprints, and returns where that comes from.
/// There is nothing if it has none.
pub(crate) fn apply(
    abilities: &[Sourced<Settings>],
    bot: &Settings,
    character: &mut Character,
) -> Option<Sourced<()>> {
    if abilities.is_empty() {
        return None;
    }
    let movement = &character.movement;
    let works = |ability: &Settings| {
        let key = if movement.floats() {
            "AIUseInAir"
        } else {
            "AIUseOnGround"
        };
        is_used(ability, bot) && ability.flag(key)
    };
    let mut gains = Gains::default();
    let mut result = Sourced::unsourced(());
    for ability in abilities {
        result = result.with(ability);
        let settings = &ability.value;
        if !works(settings) {
            result = caveat_if(result, hurts(settings) && !character.invincible, HITS);
            continue;
        }
        let (gain, share) = gain(settings, bot, movement);
        gains.ahead += gain;
        for (side, key) in gains.sides.iter_mut().zip(SIDES) {
            *side += if settings.flag(key) { gain } else { 0.0 };
        }
        let more = hurts(settings) && share < 1.0 && !character.invincible;
        result = caveat_if(result, more, HITS);
        result = caveat_if(result, is_limited(settings), NO_LIMITS);
    }
    if gains != Gains::default() {
        change(&mut character.movement, gains);
        result = result.caveat(STEADY);
    }
    Some(result)
}

/// Adds a caveat to a value if it applies.
fn caveat_if(value: Sourced<()>, applies: bool, caveat: &'static str) -> Sourced<()> {
    if applies && !value.caveats.contains(&caveat) {
        value.caveat(caveat)
    } else {
        value
    }
}

/// Returns what a sprint adds to the speed of a bot that moves like this on average, as a share of
/// that speed, and the share of its time in which it sprints.
fn gain(ability: &Settings, bot: &Settings, movement: &Movement) -> (f64, f64) {
    let time = ability.number("AbilityDuration").unwrap_or_default();
    let share = (time / pause(ability, bot).mean()).min(1.0);
    if movement.speed <= 0.0 || !share.is_finite() {
        return (0.0, 0.0);
    }
    let reach = movement.acceleration * time / movement.speed;
    let factor = ability
        .signed("SpeedModifier")
        .clamp(1.0 - reach, 1.0 + reach);
    (share * (factor - 1.0), share)
}

/// Changes a speed and its factors for the directions by what sprints add to them.
fn change(movement: &mut Movement, gains: Gains) {
    let ahead = (1.0 + gains.ahead).max(LEAST);
    let [sideways, back_sideways, back] = gains.sides.map(|gain| (1.0 + gain).max(LEAST) / ahead);
    movement.speed *= ahead;
    let directions = &mut movement.directions;
    directions.sideways *= sideways;
    directions.back_sideways *= back_sideways;
    directions.back *= back;
}
