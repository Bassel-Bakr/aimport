//! Lets a bot grow in its place instead of flying at the player.
//!
//! A bot can only fly level or up and down, so it cannot come straight at the eyes of the player. But
//! all that the player sees of such a flight is how large the bot looks, and a bot in Aimbeast can
//! change its size: evenly from a first one to a second, then to a third, and back to the first.

use crate::games::aimbeast::format::Value;
use crate::games::aimbeast::parts::{NamedValue, number, text};
use crate::model::profiles::Approach;

/// Reason for a bot that does not move.
pub(super) const IN_PLACE: &str =
    "it grows in its place instead of flying at the player, which looks nearly the same";

/// Number of moments of a flight at which the sizes are compared.
const MOMENTS: usize = 120;

/// Shortest time in seconds of a change, because the game divides by it.
const SHORTEST: f64 = 0.01;

/// Parts of the way to the player after which the second change may start. The search begins with each.
const STARTS: [f64; 3] = [0.5, 0.7, 0.9];

/// Step of the search at its start, as a share of each number.
const FIRST_STEP: f64 = 0.4;

/// Time in seconds of the last change of a bot that keeps its size at the end. It is longer than any run.
const FOR_GOOD: f64 = 1e6;

/// Step of the search at its end.
const LAST_STEP: f64 = 0.002;

/// How a bot changes its size.
#[derive(Debug, Clone, Copy)]
struct Growth {
    /// The three sizes as multiples of its own.
    sizes: [f64; 3],
    /// How long each of the three changes takes.
    times: [f64; 3],
}

impl Growth {
    /// Returns the size after a time.
    fn size(&self, time: f64) -> f64 {
        let [first, middle, last] = self.sizes;
        let ways = [[first, middle], [middle, last], [last, first]];
        let mut left = time;
        for ([from, to], time) in ways.into_iter().zip(self.times) {
            if left < time {
                return from + (to - from) * left / time;
            }
            left -= time;
        }
        first
    }

    /// Returns the mean share by which the sizes differ from what the player must see.
    fn gap(&self, wanted: &[(f64, f64)]) -> f64 {
        let gaps = wanted
            .iter()
            .map(|(time, size)| (self.size(*time) / size).ln().abs());
        gaps.sum::<f64>() / wanted.len() as f64
    }

    /// Returns this with one of its six numbers times a factor.
    fn changed(mut self, index: usize, factor: f64) -> Self {
        let [sizes, times] = [&mut self.sizes, &mut self.times];
        match sizes.get_mut(index) {
            Some(size) => *size *= factor,
            None => {
                times[index - sizes.len()] = (times[index - sizes.len()] * factor).max(SHORTEST)
            }
        }
        self
    }

    /// Searches near this for the smallest gap, and returns that too.
    fn improved(mut self, wanted: &[(f64, f64)]) -> (f64, Self) {
        let mut gap = self.gap(wanted);
        let mut step = FIRST_STEP;
        while step > LAST_STEP {
            let changes =
                (0..6).flat_map(|index| [(index, 1.0 + step), (index, 1.0 / (1.0 + step))]);
            let others = changes.map(|(index, factor)| self.changed(index, factor));
            let others = others.map(|other| (other.gap(wanted), other));
            match others.min_by(|one, other| one.0.total_cmp(&other.0)) {
                Some((best, other)) if best < gap => (gap, self) = (best, other),
                _ => step /= 2.0,
            }
        }
        (gap, self)
    }

    /// Returns the sizes that look the most like a flight. A ball that is so many times nearer
    /// looks so many times larger.
    fn new(approach: &Approach) -> Self {
        let time = approach.time();
        let size = |time| approach.start / approach.distance(time).max(1.0);
        let moments = (0..MOMENTS).map(|moment| (moment as f64 + 0.5) / MOMENTS as f64 * time);
        let wanted: Vec<_> = moments.map(|time| (time, size(time))).collect();
        let nearest = wanted.iter().max_by(|one, other| one.1.total_cmp(&other.1));
        let nearest = nearest.map_or(time, |(time, _)| *time);
        let starts = STARTS.map(|share| Self {
            sizes: [1.0, size(share * nearest), size(nearest)],
            times: [share * nearest, (1.0 - share) * nearest, time].map(|time| time.max(SHORTEST)),
        });
        let found = starts.map(|start| start.improved(&wanted));
        let best = found
            .into_iter()
            .min_by(|one, other| one.0.total_cmp(&other.0));
        let mut best = best.map_or(starts[0], |(_, best)| best);
        if approach.stays() {
            best.times[2] = FOR_GOOD;
        }
        best
    }
}

/// Returns the records that let a bot grow like one that flies at the player.
pub(super) fn records(approach: &Approach) -> Vec<NamedValue> {
    let Growth { sizes, times } = Growth::new(approach);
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

#[cfg(test)]
mod tests {
    //! Tests of the growth.

    use super::*;
    use crate::model::profiles::Leg;

    /// A bot looks nearly as large as one that flies, also if that flies back. Three even changes
    /// cannot come closer than 12 percent on average to a flight that ends right before the eyes.
    #[test]
    fn growth_looks_like_the_flight() {
        let leg = |time, speed| Leg { time, speed };
        let back = vec![leg(0.1, 0.0), leg(3.5, 5000.0), leg(1.1, -7500.0)];
        let fast = vec![leg(0.1, 0.0), leg(0.98, 10_000.0)];
        let slow = vec![leg(0.5, 0.0), leg(2.0, 2500.0)];
        for (start, legs, most) in [
            (18_400.0, back, 0.125),
            (10_000.0, fast, 0.135),
            (10_000.0, slow, 0.02),
        ] {
            let approach = Approach { start, legs };
            let growth = Growth::new(&approach);
            let time = approach.time();
            let moments = (0..1000).map(|moment| (f64::from(moment) + 0.5) / 1000.0 * time);
            let wanted = moments.map(|time| (time, start / approach.distance(time)));
            let gap = growth.gap(&Vec::from_iter(wanted));
            assert!(gap < most, "{gap} {growth:?}");
        }
    }
}
