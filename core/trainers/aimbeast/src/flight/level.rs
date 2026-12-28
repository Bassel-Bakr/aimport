//! Reads how fast bots are to the sides, ahead and back if their flight up and down takes a part of their speed.

use crate::common::events::acts::has_times;
use crate::file::files::Profile;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Movement, Pattern, Swing};
use simulation::zones::wings::level;

/// Reason for a bot that is slower on the level while it flies up or down.
const MEAN: &str = "its speed on the level is always the mean of those that its flight up and down leaves it in Aimbeast";

/// Gives a bot whose flight takes a part of its whole speed the mean of its level speeds, and returns the reason for that
/// (docs/porting-followup.md, C-076).
pub(crate) fn share(
    bot: &Profile,
    patterns: &[Sourced<Pattern>],
    movement: &mut Movement,
) -> Option<&'static str> {
    let normalizes = bot.flag("FlyNormalizeMovementSpeed") && has_times(bot);
    let flight = movement.flight.as_ref().filter(|_| normalizes)?;
    let mut swings = patterns.iter().filter_map(|it| it.value.upward.as_ref());
    let speeds = [flight.up_speed, flight.down_speed];
    let speed = mean(movement.speed, speeds, swings.next()?);
    let is_slower = speed != movement.speed;
    movement.speed = speed;
    is_slower.then_some(MEAN)
}

/// Returns the mean level speed over the times in which a bot flies up, flies down and rests before each of both.
fn mean(whole: f64, speeds: [f64; 2], swing: &Swing) -> f64 {
    let times = [&swing.there, &swing.back].map(|time| time.mean());
    let turns = times.iter().all(|time| *time > 0.0);
    let rest = if turns { swing.pause.mean() } else { 0.0 };
    let ways = times.iter().zip(speeds);
    let parts = ways.map(|(time, speed)| (time + rest, time * level(whole, speed) + rest * whole));
    let (time, way) = parts.fold((0.0, 0.0), |sum, part| (sum.0 + part.0, sum.1 + part.1));
    if time > 0.0 { way / time } else { whole }
}

#[cfg(test)]
mod tests;
