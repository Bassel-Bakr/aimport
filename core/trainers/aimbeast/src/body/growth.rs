//! Lets a bot grow in its place instead of flying at the player.
//!
//! A bot can only fly level or up and down, so it cannot come straight at the eyes of the player. But
//! all that the player sees of such a flight is how large the bot looks, and a bot in Aimbeast can
//! change its size: evenly from a first one to a second, then to a third, and back to the first.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number, text};
use contracts::scenario::profiles::Approach;
use geometry::maths::Maths;
use simulation::zones::growth::{End, Growth};

/// Reason for a bot that does not move.
pub(crate) const IN_PLACE: &str =
    "it grows in its place instead of flying at the player, which looks nearly the same";

/// Returns the size of a bot after a time, if it goes through its three sizes once without losing any time between them.
fn size(growth: &Growth, time: f64) -> f64 {
    let [first, middle, last] = growth.sizes;
    let ways = [[first, middle], [middle, last], [last, first]];
    let mut left = time;
    for ([from, to], time) in ways.into_iter().zip(growth.times) {
        if left < time {
            return from + (to - from) * left / time;
        }
        left -= time;
    }
    first
}

/// Returns the mean share by which the sizes differ from what the player must see.
fn gap(growth: &Growth, wanted: &[(f64, f64)]) -> f64 {
    let gaps = wanted
        .iter()
        .map(|(time, seen)| (size(growth, *time) / seen).logarithm().abs());
    gaps.sum::<f64>() / wanted.len() as f64
}

/// Returns this with one of its six numbers times a factor.
fn changed(mut growth: Growth, index: usize, factor: f64) -> Growth {
    let [sizes, times] = [&mut growth.sizes, &mut growth.times];
    match sizes.get_mut(index) {
        Some(size) => *size *= factor,
        None => {
            times[index - sizes.len()] =
                (times[index - sizes.len()] * factor).max(AIMBEAST.body_growth.shortest)
        }
    }
    growth
}

/// Searches near this for the smallest gap, and returns that too.
fn improved(mut growth: Growth, wanted: &[(f64, f64)]) -> (f64, Growth) {
    let mut least = gap(&growth, wanted);
    let mut step = AIMBEAST.body_growth.first_step;
    while step > AIMBEAST.body_growth.last_step {
        let changes = (0..6).flat_map(|index| [(index, 1.0 + step), (index, 1.0 / (1.0 + step))]);
        let others = changes.map(|(index, factor)| changed(growth, index, factor));
        let others = others.map(|other| (gap(&other, wanted), other));
        match others.min_by(|one, other| one.0.total_cmp(&other.0)) {
            Some((best, other)) if best < least => (least, growth) = (best, other),
            _ => step /= 2.0,
        }
    }
    (least, growth)
}

/// Returns the sizes that look the most like a flight. A ball that is so many times nearer
/// looks so many times larger.
fn fitting(approach: &Approach) -> Growth {
    let time = approach.time();
    let size = |time| approach.start / approach.distance(time).max(1.0);
    let moments = (0..AIMBEAST.body_growth.moments)
        .map(|moment| (moment as f64 + 0.5) / AIMBEAST.body_growth.moments as f64 * time);
    let wanted: Vec<_> = moments.map(|time| (time, size(time))).collect();
    let nearest = wanted.iter().max_by(|one, other| one.1.total_cmp(&other.1));
    let nearest = nearest.map_or(time, |(time, _)| *time);
    let starts = AIMBEAST.body_growth.starts.map(|share| Growth {
        sizes: [1.0, size(share * nearest), size(nearest)],
        times: [share * nearest, (1.0 - share) * nearest, time]
            .map(|time| time.max(AIMBEAST.body_growth.shortest)),
        end: End::Stays,
    });
    let found = starts.map(|start| improved(start, &wanted));
    let best = found
        .into_iter()
        .min_by(|one, other| one.0.total_cmp(&other.0));
    let mut best = best.map_or(starts[0], |(_, best)| best);
    if approach.stays() {
        best.times[2] = AIMBEAST.body_growth.for_good;
    }
    best
}

/// Returns the records that let a bot grow like one that flies at the player.
pub(crate) fn records(approach: &Approach) -> Vec<NamedValue> {
    let Growth { sizes, times, .. } = fitting(approach);
    vec![
        ("EnableSizeShifting?", Value::Bool(true)),
        ("SizeShiftingType", text("SEQUENCE")),
        ("InitialSizeMultiplier", number(sizes[0])),
        ("MidSizeMultiplier", number(sizes[1])),
        ("EndSizeMultiplier", number(sizes[2])),
        ("InitialSizeDuration", number(times[0])),
        ("MidSizeDuration", number(times[1])),
        ("EndSizeDuration", number(times[2])),
        ("SizeShiftEndTrigger", text("NONE")),
    ]
}
