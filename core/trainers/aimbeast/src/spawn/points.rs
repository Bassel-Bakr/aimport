//! The spawn points of the bots in a new map, and which of them are blocked.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use geometry::maths::Maths;
use std::collections::BTreeSet;

use crate::spawn::write::mark;
use contracts::scenario::map::Spawn;
use contracts::scenario::profiles::{ClearView, Range};
use geometry::space::{Point, bounds};

/// Reason for bots that only block the spawn points that they stand on.
const TOO_FEW: &str = "there are too few spawn points to block those near other bots, because \
                       Aimbeast bots only appear at free ones";

/// Reason for a player whose view stays clear because the last bot did not appear elsewhere.
const AWAY_FROM_LAST: &str =
    "new bots keep away from where the last one died, not from where the player looks";

/// Reason for a player whose view does not stay clear.
const IN_VIEW: &str = "new bots may appear where the player looks";

/// Reason for bots that may meet because the body of one stays at its point while its target flies away.
const STAYS: &str = "Aimbeast only moves the target of a bot that flies straight up and down, and its body would \
                     block spawn points until it dies, so nothing blocks them, and bots may appear inside each other";

/// Which spawn points the bots block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Blocked {
    /// Radius around a bot, unless the points would run out.
    pub radius: Option<f64>,
    /// Whether a bot that died still blocks its points when the next one appears.
    pub outlasts: bool,
    /// Whether no point is blocked at all, not even one with a bot on it.
    pub nothing: bool,
}

/// Decides which spawn points a number of bots block, which also keep a radius around them free. The
/// player sees those within another radius around the last bot, if any. A dead bot only blocks its
/// points for a short time, so only the living ones can use them up. Bots that pass through each other may meet at a point if
/// they keep no radius free, or if there are fewer points than bots (docs/porting-followup.md, C-027). Any may meet if bodies that stay behind would block all points of others.
pub(crate) fn blocked(
    points: &Points,
    count: i32,
    delay: Option<Range>,
    (free_radius, meet): (f64, bool),
    seen: f64,
    reasons: &mut Vec<&'static str>,
) -> Blocked {
    let lasting = |count: i32, radius: f64| {
        let lasts = points.last(count, radius.max(mark()));
        lasts.then_some(radius)
    };
    let is_held = points.are_held(count);
    reasons.extend(is_held.then_some(STAYS));
    if seen > 0.0 {
        let looks_on = delay.is_none_or(|delay| delay.max <= AIMBEAST.spawn_points.looks_on);
        let radius = lasting(count.max(2), seen.max(free_radius));
        let radius = radius.filter(|_| (looks_on || count == 1) && !is_held);
        reasons.push(if radius.is_some() {
            AWAY_FROM_LAST
        } else {
            IN_VIEW
        });
        if radius.is_some() {
            return Blocked {
                radius,
                outlasts: true,
                nothing: false,
            };
        }
    }
    let radius = lasting(count, free_radius);
    let own = lasting(count, 0.0);
    let nothing = is_held || meet && (free_radius == 0.0 || own.is_none());
    if radius.is_none() && !nothing {
        reasons.push(TOO_FEW);
    }
    Blocked {
        radius: radius.or(own),
        outlasts: false,
        nothing,
    }
}

/// Tells whether an upright body with its middle, half of its height and its radius keeps bots from a point.
fn touches((middle, half, radius): (Point, f64, f64), point: Point) -> bool {
    let way = point - middle;
    let long = (half - radius).max(0.0);
    let inside = Point::new(0.0, 0.0, way.z.clamp(-long, long));
    (way - inside).length() <= radius + AIMBEAST.play.gate_room
}

/// Points in their order along one axis, so that those near each other are close together.
struct Row {
    /// Number of the axis along which they are farthest apart.
    axis: usize,
    /// The points.
    points: Vec<Point>,
}

impl Row {
    /// Sorts some points.
    fn new(mut points: Vec<Point>) -> Self {
        let (low, high) = bounds(&points);
        let lengths = (high - low).axes();
        let axis = (1..3).fold(0, |best, axis| {
            if lengths[axis] > lengths[best] {
                axis
            } else {
                best
            }
        });
        points.sort_by(|a, b| a.axes()[axis].total_cmp(&b.axes()[axis]));
        Self { axis, points }
    }

    /// Tells whether more than a number of them are within a radius around a center.
    fn has_more(&self, number: usize, center: Point, radius: f64) -> bool {
        let reach = radius * (1.0 + AIMBEAST.spawn_points.rim);
        let step = |point: &Point| point.axes()[self.axis] - center.axes()[self.axis];
        let start = self.points.partition_point(|point| step(point) < -reach);
        let near = self.points[start..].iter();
        let near = near.take_while(|point| step(point) <= reach);
        let mut blocked = near.filter(|point| (**point - center).length() <= radius);
        blocked.nth(number).is_some()
    }
}

/// Where bots appear.
#[derive(Debug, Default)]
pub(crate) struct Points {
    /// The points.
    pub all: Vec<Spawn>,
    /// The place of the map from which the player's view counts for each point.
    pub places: Vec<Point>,
    /// Number of the bots that use each point.
    pub groups: Vec<i32>,
    /// Half the height of the tallest body that appears at each point.
    pub halves: Vec<f64>,
    /// Radius of the widest body that stays at each point while its target flies away, if that is so for the bots there.
    pub stays: Vec<Option<f64>>,
}

impl Points {
    /// Tells whether there is always a free point in every group, even if all
    /// other bots block as many as they can within a radius.
    pub fn last(&self, bots: i32, radius: f64) -> bool {
        let others = usize::try_from(bots).unwrap_or_default().saturating_sub(1);
        let numbers: BTreeSet<_> = self.groups.iter().copied().collect();
        let lasts = |number| {
            let points = self.all.iter().zip(&self.groups);
            let group = points.filter(|(_, group)| **group == number);
            let group = Row::new(group.map(|(point, _)| point.position).collect());
            let most = (group.points.len() - 1) / others;
            let mut centers = self.all.iter();
            centers.all(|center| !group.has_more(most, center.position, radius))
        };
        others == 0 || numbers.into_iter().all(lasts)
    }

    /// Tells whether bodies that stay behind while their targets fly away can block all points of a group for a number of bots (`AI_Spawn`
    /// `IsAnyBotInRange?`).
    fn are_held(&self, bots: i32) -> bool {
        let others = usize::try_from(bots).unwrap_or_default().saturating_sub(1);
        let numbers: BTreeSet<_> = self.groups.iter().copied().collect();
        let bodies = self.all.iter().zip(&self.halves).zip(&self.stays);
        let bodies: Vec<_> = bodies
            .filter_map(|((spawn, half), radius)| Some((spawn.position, *half, (*radius)?)))
            .collect();
        let is_held = |number| {
            let points = self.all.iter().zip(&self.groups);
            let group = points.filter(|(_, group)| **group == number);
            let group: Vec<_> = group.map(|(spawn, _)| spawn.position).collect();
            let held = bodies.iter().map(|body| {
                let near = group.iter().filter(|point| touches(*body, **point));
                near.count()
            });
            held.max().unwrap_or_default() * others >= group.len()
        };
        others > 0 && !bodies.is_empty() && numbers.into_iter().any(is_held)
    }

    /// Only keeps the points at which a view lets bots appear, seen from the middle of a player who looks along a way, if these are enough for a number of
    /// bots that keep a radius around them free. Tells whether it did.
    pub fn show(
        &mut self,
        view: &ClearView,
        player: (Point, Point),
        bots: i32,
        radius: f64,
    ) -> bool {
        let kept = self.only(|index| view.allows(player, self.places[index]));
        let numbers = |points: &Self| points.groups.iter().copied().collect::<BTreeSet<_>>();
        let is_enough = numbers(&kept) == numbers(self) && kept.last(bots, radius.max(mark()));
        if is_enough {
            *self = kept;
        }
        is_enough
    }

    /// Leaves out points that are closer than a distance to an earlier one of the same number, and tells whether there were any. The first point of each number always stays.
    pub fn part(&mut self, apart: f64) -> bool {
        let mut kept: Vec<usize> = Vec::new();
        for (index, point) in self.all.iter().enumerate() {
            let is_far = |other: &usize| {
                let away = (self.all[*other].position - point.position).length();
                self.groups[*other] != self.groups[index] || away >= apart
            };
            if kept.iter().all(is_far) {
                kept.push(index);
            }
        }
        let is_less = kept.len() < self.all.len();
        if is_less {
            *self = self.only(|index| kept.binary_search(&index).is_ok());
        }
        is_less
    }

    /// Returns some of the points.
    fn only(&self, is_kept: impl Fn(usize) -> bool) -> Self {
        let kept: Vec<_> = (0..self.all.len())
            .filter(|index| is_kept(*index))
            .collect();
        Self {
            all: kept.iter().map(|index| self.all[*index]).collect(),
            places: kept.iter().map(|index| self.places[*index]).collect(),
            groups: kept.iter().map(|index| self.groups[*index]).collect(),
            halves: kept.iter().map(|index| self.halves[*index]).collect(),
            stays: kept.iter().map(|index| self.stays[*index]).collect(),
        }
    }

    /// Returns how far what the player sees in a part of the view reaches to each side of a point,
    /// on average for the points within its reach. It is 0 if there are none.
    pub fn seen_radius(&self, view: ClearView, eyes: Point) -> f64 {
        let distances = self
            .all
            .iter()
            .map(|spawn| (spawn.position - eyes).length());
        let seen: Vec<_> = distances.filter(|it| *it <= view.reach).collect();
        if seen.is_empty() {
            return 0.0;
        }
        let distance = seen.iter().sum::<f64>() / seen.len() as f64;
        let is_whole = view.angle >= 90.0;
        distance
            * if is_whole {
                f64::INFINITY
            } else {
                view.angle.to_radians().tangent()
            }
    }
}
