//! Takes points from the player when a bot dies by itself at the end of its life.

use crate::common::engine::FRAME;
use crate::common::events::write::NewEvent;
use crate::score::factor::chosen_factor;
use crate::score::factor::event_points;
use crate::score::systems::System;
use crate::score::write::is_race;
use contracts::model::Scenario as Model;
use contracts::model::Sourced;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Character;
use contracts::model::profiles::Range;

/// Names of the event that takes points away after a time.
const LATE: [&str; 2] = ["TIMER", "POINTS PENALTY"];

/// What takes points away when a bot hurts the player by its own death.
pub(crate) const BLAST: &str =
    "POINTS PENALTY event of each bot that dies by itself and hurts the player";

/// Returns the event that takes these points away just before the life time of a bot ends.
pub(crate) fn event(character: &Character, penalty: f64) -> Option<NewEvent> {
    let life = character.life()?;
    let time = (life - FRAME).max(FRAME);
    (penalty > 0.0).then(|| NewEvent {
        names: LATE,
        chance: 1.0,
        power: Some(penalty),
        interval: Some(Range::new(time, time)),
    })
}

/// Returns the points that the player loses for each bot that hurts it when it dies by itself.
pub(crate) fn blasts(model: &Model) -> impl Iterator<Item = Sourced<f64>> {
    let kinds = model.bots.value.kinds.iter();
    let bots = kinds.filter_map(|kind| kind.profile.as_ref());
    let blasts = bots.map(|bot| blast(model, &bot.value));
    let lost = &model.losses.per_damage_taken;
    let blasts = blasts.filter(|points| *points > 0.0);
    blasts.map(|points| lost.clone().map(|_| points))
}

/// Returns the points that the player loses when a bot dies by itself. They are lost even if nothing
/// can kill the player.
fn blast(model: &Model, bot: &Bot) -> f64 {
    if bot.is_helper {
        0.0
    } else {
        model.losses.per_damage_taken.value * bot.blast
    }
}

/// Returns the points that a new bot takes away when it dies by itself. Nothing does in a race, which a
/// number of kills ends.
pub(crate) fn penalty(model: &Model, ends_by_kills: bool, bot: &Bot) -> f64 {
    let events = event_points(model);
    let factor = chosen_factor(&events, System::new(model)).0;
    if is_race(model, ends_by_kills) {
        0.0
    } else {
        (blast(model, bot) * factor).round()
    }
}
