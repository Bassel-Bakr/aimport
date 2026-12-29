//! Writes the distance that a bot keeps from the player.

use crate::AIMBEAST;
use crate::common::profiles::PAUSES;
use crate::common::steering::back_factor;
use crate::common::trials::Trial;
use crate::distance::read::speed_ahead;
use crate::distance::search::{Far, Plan, Target};
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number};
use contracts::Effort;
use contracts::scenario::profiles::{Movement, Pattern, Range};
use contracts::trainer::Search;
use physics::distances::Keeper;
use physics::distances::crossing::Sweep;
use simulation::judge::Judge;
use std::sync::Arc;

/// Reason for a bot that only leaves its distance for a moment.
const PUSHED: &str = "Aimbeast moves it back to its distance in short pushes, which takes longer";

/// Reason for a bot without friction that pushes on.
const PUSHES_ON: &str = "it also pushes ahead or back on its way through its distance, because Aimbeast would only push it half of the time outside otherwise";

/// Reason for a bot that turns around at other places.
const CROSSES: &str = "once it has left its distance, Aimbeast moves it from one end of its distance to the other, whatever its times are";

/// Reason for a bot with other settings.
const ADAPTED: &str = "Aimbeast moves it from one end of its distance to the other, so it has other ends and pauses, with which it moves about like before";

/// The distance that a new bot keeps.
#[derive(Debug)]
pub(crate) struct NewDistance {
    /// How it does that by the formula.
    formula: Sweep,
    /// What is different then, if something is.
    reason: Option<&'static str>,
    /// The bot, if something better can be searched for.
    target: Option<Target>,
    /// Whether it starts closer to the player than that.
    is_too_close: bool,
    /// Whether it has the friction to stop.
    can_brake: bool,
}

impl NewDistance {
    /// Returns the distance for one that a pattern keeps, if that is any. The bot only has its new
    /// speed, and starts in some distance from the player, if that is known. A judge plays it in its room, if
    /// there is one.
    pub fn new(
        pattern: &Pattern,
        movement: &Movement,
        new_speed: f64,
        start: Option<Range>,
        effort: Effort,
        judge: impl FnOnce() -> Option<Judge>,
    ) -> Option<Self> {
        let distance = pattern.distance?;
        let formula = Sweep {
            ends: reached(pattern, distance, movement, new_speed, start),
            chance: 0.0,
            pause: Range::default(),
            rests: None,
            delay: 0.0,
        };
        let reason = if movement.pushes_on.is_some() {
            PUSHES_ON
        } else if pattern.forward.is_some() {
            CROSSES
        } else {
            PUSHED
        };
        let keeper = Keeper::new(pattern, movement).filter(|_| movement.pushes_on.is_none());
        let target = keeper.zip(Plan::new(effort)).map(|(keeper, plan)| Target {
            keeper,
            start,
            speed: new_speed,
            formula,
            judge: judge(),
            trial: None,
            plan,
        });
        Some(Self {
            formula,
            reason: (distance.min < distance.max).then_some(reason),
            target,
            is_too_close: start.is_some_and(|start| start.max < distance.min),
            can_brake: movement.friction >= AIMBEAST.distance_write.least_friction,
        })
    }

    /// Lets the bot be played by the rules of the game while its settings are chosen, if they are.
    pub fn try_with(&mut self, trial: impl FnOnce() -> Option<Trial<Far, Vec<Vec<f32>>>>) {
        if let Some(target) = &mut self.target {
            target.trial = trial();
        }
    }

    /// Tells whether something better than the formula is searched for.
    pub fn is_searched(&self) -> bool {
        self.target.is_some()
    }

    /// Returns the same distance if nothing better is searched for.
    pub fn usual(&self) -> Self {
        self.fixed(self.formula)
    }

    /// Returns the same distance with settings that are chosen already.
    pub fn fixed(&self, formula: Sweep) -> Self {
        Self {
            formula,
            target: None,
            ..*self
        }
    }

    /// Returns the records of a movement profile without a movement of its own ahead and back, with which the bot stops as
    /// soon as it is back in its distance (docs/porting-followup.md, C-038). One that slides on without friction has none.
    pub fn stop(&self) -> Option<[NamedValue; 2]> {
        let keys = if self.is_too_close {
            ["BackMinTime", "BackMaxTime"]
        } else {
            ["ForwardMinTime", "ForwardMaxTime"]
        };
        let time = number(AIMBEAST.distance_write.last_way);
        self.can_brake.then(|| keys.map(|key| (key, time.clone())))
    }

    /// Returns the search for something better, if there is one.
    pub fn search(self: Arc<Self>) -> Option<Search> {
        Some(Search {
            key: self.target.as_ref()?.key(),
            run: Box::new(move || _ = self.target.as_ref().map(Target::find)),
        })
    }

    /// Returns how the bot keeps its distance, and adds what is different.
    pub fn settle(&self, reasons: &mut Vec<&'static str>) -> Sweep {
        let found = self.target.as_ref().and_then(Target::find);
        reasons.extend(found.map_or(self.reason, |_| Some(ADAPTED)));
        found.unwrap_or(self.formula)
    }
}

/// Returns the part of a distance that a bot reaches by its own times from the end where it starts, or
/// all of it if it starts inside or has no such times. One that pushes on turns where somebody has found that it should. With its new speed, it must not cross that part before it decides
/// again (docs/porting-open-questions.md, question 6).
fn reached(
    pattern: &Pattern,
    distance: Range,
    movement: &Movement,
    new_speed: f64,
    start: Option<Range>,
) -> Range {
    if let Some(shares) = movement.pushes_on {
        let [near, far] = shares.map(|share| distance.min + share * (distance.max - distance.min));
        return Range::new(near, far);
    }
    let Some(swing) = pattern.forward else {
        return distance;
    };
    let is_diagonal = pattern.sideways.is_some();
    let speed = movement.speed * pattern.mean_speed();
    let reach = |time: Range, factor: f64, part: f64| {
        let part = is_diagonal.then_some(part);
        let own = speed_ahead(speed * factor, part) * time.mean();
        own.max(speed_ahead(new_speed, part) * AIMBEAST.distance_write.notice)
    };
    let ahead = reach(swing.there, 1.0, movement.directions.ahead_part);
    let back = reach(
        swing.back,
        back_factor(movement, is_diagonal),
        movement.directions.back_part,
    );
    let Range { min, max } = distance;
    match start {
        Some(start) if start.min >= max => Range::new(min.max(max - ahead), max),
        Some(start) if start.max <= min => Range::new(min, max.min(min + back)),
        _ => distance,
    }
}

/// Returns the records of the bot.
pub(crate) fn records(sweep: &Sweep) -> [NamedValue; 3] {
    [
        ("KeepDistanceFromPlayer?", Value::Bool(true)),
        ("DistanceFromPlayerMin", number(sweep.ends.min)),
        ("DistanceFromPlayerMax", number(sweep.ends.max)),
    ]
}

/// Returns the records of its movement profile for the pauses, if it makes any.
pub(crate) fn pauses(sweep: &Sweep) -> Vec<NamedValue> {
    if sweep.chance * sweep.pause.max <= 0.0 {
        return Vec::new();
    }
    let values = [sweep.chance, sweep.pause.min, sweep.pause.max].map(number);
    PAUSES[1].into_iter().zip(values).collect()
}
