//! Reads how a bot crouches from its movement profiles and its events.

use crate::common::events::read::Event;
use crate::crouch::tries::Tries;
use crate::crouch::write::CHANGE;
use crate::crouch::write::DELAY;
use crate::crouch::write::TIMES;
use crate::crouch::write::straight;
use crate::file::files::Profile;
use contracts::model::profiles::Crouching;
use contracts::model::profiles::Held;
use contracts::model::profiles::Hitbox;
use contracts::model::profiles::Range;

/// Takes such a pair of events out of a list, and returns how the bot changes its speed.
pub(crate) fn read_turns(events: &mut Vec<Event>) -> Option<Crouching> {
    let pair = events.iter().filter(|event| event.does(CHANGE[1]));
    let pair = pair.map(|event| {
        let (time, power) = event.timed(CHANGE)?;
        let is_sure = event.chance == 1.0 && time.min == time.max && power.min == power.max;
        is_sure.then_some((time.min, power.min))
    });
    let mut pair = pair.collect::<Option<Vec<_>>>()?;
    pair.sort_by(|(one, _), (other, _)| one.total_cmp(other));
    let [(time, speed), (round, own)] = pair[..] else {
        return None;
    };
    let is_round = (0.0..=2.0 * DELAY).contains(&(round - 2.0 * time));
    if !is_round || own != 1.0 || speed < 0.0 {
        return None;
    }
    events.retain(|event| !event.does(CHANGE[1]));
    Some(Crouching {
        interval: Range::new(time, time),
        held: Held::InTurns {
            pause: Range::default(),
        },
        speed,
        height: 1.0,
    })
}

/// Reads how a bot with this body crouches with a movement profile, if that changes it. The bot
/// can have its own numbers instead of those of the profile.
pub(crate) fn read(profile: &Profile, bot: &Profile, hitbox: &Hitbox) -> Option<Crouching> {
    let tries = Tries {
        timer: profile.number("CrouchTimer"),
        chance: profile.number("CrouchChance").min(1.0),
        time: profile.range("CrouchTimeMin", "CrouchTimeMax"),
    };
    let kind = bot.text("BotType").to_ascii_uppercase();
    let can_crouch = profile.flag("CanCrouch?") && !["SPHERE", "BOX"].contains(&kind.as_str());
    if !can_crouch || tries.timer <= 0.0 || tries.chance <= 0.0 {
        return None;
    }
    let part = |switch, own, shared| {
        let is_own = bot.flag(switch);
        if is_own {
            bot.number(own)
        } else {
            profile.number(shared)
        }
    };
    let left = part(
        "OverrideCrouchHeightM?",
        "OverrideCrouchHeight",
        "CrouchHeightMultiplier",
    );
    let whole = if kind == "HUMAN" {
        hitbox.height
    } else {
        straight(hitbox)
    };
    let (interval, chance) = tries.intervals();
    let crouching = Crouching {
        interval: Range::new(interval, interval),
        held: Held::ByChance(chance),
        speed: part(
            "OverrideCrouchSpeedM?",
            "OverrideCrouchSpeed",
            "CrouchSpeedMultiplier",
        ),
        height: 1.0 - whole * (1.0 - left) / hitbox.height,
    };
    Some(crouching).filter(|it| it.speed != 1.0 || it.height != 1.0)
}

/// Returns what is different about a bot that does not always crouch with a movement profile.
pub(crate) fn caveat(crouching: Option<Crouching>) -> Option<&'static str> {
    crouching.filter(|it| it.share() < 1.0).map(|_| TIMES)
}
