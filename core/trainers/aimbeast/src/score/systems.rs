//! Chooses the Aimbeast scoring system that stands for the points of a scenario for the distance or
//! the strafes of the player, and writes its records (docs/porting-followup.md, C-050).
//!
//! The distance system adds 20 points for each second in which the player moves at its full speed.
//! So all other points get the factor that keeps their share. The movement systems check the time of
//! the current strafe again and again, and add the points of its range of times each time. So the
//! points of a strafe grow while it lasts, and are right at the end of each range.

use crate::file::parts::NamedValue;
use crate::file::parts::number;
use crate::file::parts::text;
use crate::score::factor::WHOLE_POINTS;
use contracts::model::Scenario as Model;
use contracts::model::Strafes;
use contracts::report::Report;

/// Points for each second in which the player moves at full speed, in the distance system.
const PER_SECOND: f64 = 20.0;

/// Time in seconds between two checks of a movement system, as all known files have it.
const CHECK: f64 = 0.05;

/// Reason for the distance, which only counts at full speed.
const FULL_SPEED: &str = "Aimbeast only counts the time in which the player moves at full speed, as \
     if it moved at that speed all along";

/// Reason for the points of strafes, which come while a strafe lasts.
const WHILE_IT_LASTS: &str = "Aimbeast pays the points of a strafe while it lasts, so they are \
     only right at the ends of its ranges of times";

/// Reason for the time of a strafe, which only counts at full speed.
const STRAFE_SPEED: &str = "Aimbeast only counts the time of a strafe at full speed, and starts \
     it anew when the player slows down";

/// Reason for points of strafes that shrink.
const NO_SHRINKING: &str = "the points of a strafe never shrink while it lasts";

/// Reason for a limit of the points of strafes.
const NO_LIMIT: &str = "Aimbeast has no limit for the points of strafes";

/// Reason for strafes that only count while a bot is alive.
const ALWAYS: &str = "strafes also count while no bot is alive";

/// Reason for points for the distance of a player who cannot move.
const STILL: &str = "the player cannot move, so the distance gives no points";

/// Reason for points of strafes when the distance gives points too.
const ONE_SYSTEM: &str = "Aimbeast has only one scoring system, which the distance takes";

/// What gives the extra points of a scenario.
#[derive(Debug, Clone, Copy)]
pub(crate) enum System {
    /// Nothing does.
    Normal,
    /// The distance, which needs this factor for all other points.
    Distance(f64),
    /// The strafes, with the points for each second in each range of times.
    Strafes(Strafes, [f64; 3]),
}

impl System {
    /// Chooses the system for the points of a scenario. The distance only gives points if the
    /// player can move.
    pub fn new(model: &Model) -> Self {
        let points = &model.points;
        let speed = model.player.as_ref();
        let speed = speed.map_or(0.0, |player| player.value.character.movement.speed);
        let per_second = points.per_distance.value * speed;
        if per_second > 0.0 {
            return Self::Distance(PER_SECOND / per_second);
        }
        match &points.strafes {
            Some(strafes) => Self::Strafes(strafes.value, rates(&strafes.value)),
            None => Self::Normal,
        }
    }

    /// Returns the factor that all other points need, if the system decides it.
    pub fn factor(&self) -> Option<f64> {
        match self {
            Self::Distance(factor) => Some(*factor),
            _ => None,
        }
    }

    /// Returns the points of each check of a movement system, before the factor, which must be
    /// whole after it.
    pub fn checks(&self) -> Vec<f64> {
        match self {
            Self::Strafes(_, rates) => rates.iter().map(|rate| rate * CHECK).collect(),
            _ => Vec::new(),
        }
    }

    /// Tells whether anything but events gives points.
    pub fn gives_points(&self) -> bool {
        !matches!(self, Self::Normal)
    }

    /// Returns the name of the system.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Normal => "NORMAL",
            Self::Distance(_) => "DISTANCE TRAVELED",
            Self::Strafes(strafes, _) if strafes.ahead => "MOVEMENT BASED (F/B)",
            Self::Strafes(..) => "MOVEMENT BASED (L/R)",
        }
    }

    /// Returns the limit of the points for the distance, after the factor of all points, or 0 for
    /// none.
    pub fn distance_limit(&self, model: &Model) -> f64 {
        let most = model.points.most_for_distance.value;
        match (self, most) {
            (Self::Distance(factor), Some(most)) => most * factor,
            _ => 0.0,
        }
    }

    /// Returns the records of the movement systems, which are off unless the strafes give points
    /// with this factor. Other values are the same in every known file.
    pub fn movement_records(&self, factor: f64) -> Vec<NamedValue> {
        let (ends, points, limit) = match self {
            Self::Strafes(strafes, rates) => (
                strafes.tiers.map(|tier| tier.end),
                rates.map(|rate| (rate * CHECK * factor).round()),
                strafes.tiers[2].end,
            ),
            _ => ([0.2, 0.4, 0.8], [2.0, 2.0, 0.5], 1.0),
        };
        let is_on = matches!(self, Self::Strafes(..));
        vec![
            ("MB_TimeRange_1", number(ends[0])),
            ("MB_TimeRange_2", number(ends[1])),
            ("MB_TimeRange_3", number(ends[2])),
            ("MB_TimeRange_4", number(if is_on { ends[2] } else { 1.0 })),
            ("MB_RangeMultiplier_1", number(points[0])),
            ("MB_RangeMultiplier_2", number(points[1])),
            ("MB_RangeMultiplier_3", number(points[2])),
            ("MB_RangeMultiplier_4", number(0.0)),
            ("MB_MinValidTime", number(if is_on { 0.0 } else { 0.1 })),
            ("MB_ValidTimeLimit", number(limit)),
            ("MB_BonusPoints", number(if is_on { 1.0 } else { 10.0 })),
            ("MB_CheckInterval", number(CHECK)),
            ("CS_BotLeftMov", text("RIGHT")),
            ("CS_BotRightMov", text("LEFT")),
            ("CS_BotForwardMov", text("ANY IS VALID")),
            ("CS_BotForwardLeftMov", text("RIGHT")),
            ("CS_BotForwardRightMov", text("LEFT")),
            ("CS_BotBackMov", text("ANY IS VALID")),
            ("CS_BotBackLeftMov", text("RIGHT")),
            ("CS_BotBackRightMov", text("LEFT")),
            ("CS_BonusPoints", number(10.0)),
            ("CS_CheckInterval", number(CHECK)),
        ]
    }

    /// Reports what became of the points for the distance and the strafes, with this factor of all
    /// points.
    pub fn report(&self, model: &Model, factor: f64, report: &mut Report) {
        let points = &model.points;
        let target = format!("ScoringSystem = {}", self.name());
        if let Self::Distance(_) = self {
            report.add_value(&points.per_distance, Some(target.clone()), &[FULL_SPEED]);
            let limit = self.distance_limit(model);
            let limit = (limit > 0.0).then(|| format!("DistanceTraveledLimit = {}", limit as f32));
            report.add_value(&points.most_for_distance, limit, &[]);
        } else {
            let reason = STILL;
            report.add_value(&points.per_distance, None, &[reason]);
            report.add_value(&points.most_for_distance, None, &[reason]);
        }
        let Some(strafes) = &points.strafes else {
            return;
        };
        match self {
            Self::Strafes(_, rates) => {
                let reasons = strafe_losses(&strafes.value, *rates, factor);
                report.add_value(strafes, Some(target), &reasons);
            }
            _ => report.add_value(strafes, None, &[ONE_SYSTEM]),
        }
    }
}

/// Returns the points for each second of a strafe in each range of times, so that a strafe that ends
/// at the end of a range has the points that it should have. Points never shrink.
fn rates(strafes: &Strafes) -> [f64; 3] {
    let mut start = (0.0, 0.0);
    strafes.tiers.map(|tier| {
        let (time, points) = start;
        if tier.end <= time {
            return 0.0;
        }
        let total = tier.end * tier.factor;
        start = (tier.end, total.max(points));
        ((total - points) / (tier.end - time)).max(0.0)
    })
}

/// Says what the movement system cannot do like the points for strafes, whose points for each check
/// get this factor.
fn strafe_losses(strafes: &Strafes, rates: [f64; 3], factor: f64) -> Vec<&'static str> {
    let shrinks = strafes.tiers.windows(2).any(|pair| {
        let [one, other] = [pair[0], pair[1]].map(|tier| tier.end * tier.factor);
        other < one
    });
    let is_whole = |rate: f64| {
        let points = rate * CHECK * factor;
        (points - points.round()).abs() < 1e-6
    };
    let losses = [
        (true, WHILE_IT_LASTS),
        (true, STRAFE_SPEED),
        (shrinks, NO_SHRINKING),
        (strafes.most.is_some(), NO_LIMIT),
        (strafes.needs_bot, ALWAYS),
        (!rates.into_iter().all(is_whole), WHOLE_POINTS),
    ];
    let losses = losses.into_iter().filter(|(is_lost, _)| *is_lost);
    losses.map(|(_, reason)| reason).collect()
}
