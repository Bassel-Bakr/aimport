//! Writes the distance that a bot keeps from the player.
//!
//! A bot of Aimbeast that has left its distance once crosses all of it before it turns around, whatever
//! its own times are. One of the source may rest at an end, or turn around before it. Other ends and
//! pauses let the new bot move about like that. No formula gives them, so they are searched for
//! (docs/porting-followup.md, C-038).

use crate::common::profiles::PAUSES;
use crate::common::steering::back_factor;
use crate::distance::read::speed_ahead;
use crate::distance::search::Plan;
use crate::distance::search::Target;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::number;
use contracts::Effort;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Pattern;
use contracts::model::profiles::Range;
use contracts::trainer::Search;
use physics::distances::Keeper;
use physics::distances::crossing::Sweep;

/// Time in seconds after which a bot that left its distance decides again.
const NOTICE: f64 = 0.1;

/// Reason for a bot that only leaves its distance for a moment.
const PUSHED: &str = "Aimbeast moves it back to its distance in short pushes, which takes longer";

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
}

impl NewDistance {
    /// Returns the distance for one that a pattern keeps, if that is any. The bot only has its new
    /// speed, and starts in some distance from the player, if that is known.
    pub fn new(
        pattern: &Pattern,
        movement: &Movement,
        new_speed: f64,
        start: Option<Range>,
        effort: Effort,
    ) -> Option<Self> {
        let distance = pattern.distance?;
        let formula = Sweep {
            ends: reached(pattern, distance, movement, new_speed, start),
            chance: 0.0,
            pause: Range::default(),
        };
        let reason = if pattern.forward.is_some() {
            CROSSES
        } else {
            PUSHED
        };
        let keeper = Keeper::new(pattern, movement);
        let target = keeper.zip(Plan::new(effort)).map(|(keeper, plan)| Target {
            keeper,
            start,
            speed: new_speed,
            formula,
            plan,
        });
        Some(Self {
            formula,
            reason: (distance.min < distance.max).then_some(reason),
            target,
        })
    }

    /// Returns the search for something better, if there is one.
    pub fn search(self) -> Option<Search> {
        let target = self.target?;
        Some(Search {
            key: target.key(),
            run: Box::new(move || _ = target.find()),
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
/// all of it if it starts inside. With its new speed, it must not cross that part before it decides
/// again (docs/porting-open-questions.md, question 6).
fn reached(
    pattern: &Pattern,
    distance: Range,
    movement: &Movement,
    new_speed: f64,
    start: Option<Range>,
) -> Range {
    let swing = pattern.forward.unwrap_or_default();
    let is_diagonal = pattern.sideways.is_some();
    let speed = movement.speed * pattern.mean_speed();
    let reach = |time: Range, factor: f64, part: f64| {
        let part = is_diagonal.then_some(part);
        let own = speed_ahead(speed * factor, part) * time.mean();
        own.max(speed_ahead(new_speed, part) * NOTICE)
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
pub fn records(sweep: &Sweep) -> [NamedValue; 3] {
    [
        ("KeepDistanceFromPlayer?", Value::Bool(true)),
        ("DistanceFromPlayerMin", number(sweep.ends.min)),
        ("DistanceFromPlayerMax", number(sweep.ends.max)),
    ]
}

/// Returns the records of its movement profile for the pauses, if it makes any.
pub fn pauses(sweep: &Sweep) -> Vec<NamedValue> {
    if sweep.chance * sweep.pause.max <= 0.0 {
        return Vec::new();
    }
    let values = [sweep.chance, sweep.pause.min, sweep.pause.max].map(number);
    PAUSES[1].into_iter().zip(values).collect()
}
