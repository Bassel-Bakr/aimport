//! Lets a bot turn around before the walls ahead of it and behind it.
//!
//! In KovaaKs, only walls at its sides do that, so ends of its distance from the player take the place of the others
//! (docs/porting-followup.md, C-039).

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::common::ends::Setting;
use crate::distance::search::Times;
use contracts::scenario::profiles::{Bot, Pattern, Range, Swing, Trail};
use contracts::trainer::Search;
use physics::distances::Yardstick;
use physics::heights::memory::Memory;
use simulation::judge::Judge;
use support::parallel::in_parallel;

/// What the searches have found so far.
static FOUND: Memory<Option<Times>> = Memory::new();

/// Returns how far from the player a bot is with a pattern, if walls turn it around ahead or back and nothing else does.
pub(crate) fn trail(pattern: &Pattern) -> Option<&Trail> {
    let is_free = pattern.distance.is_none() && pattern.recording.is_none();
    let is_level = pattern.forward.is_some() && pattern.slope.is_none();
    pattern.trail.as_ref().filter(|_| is_free && is_level)
}

/// A bot that walls turn around ahead of it and behind it. This is all that a search depends on.
#[derive(Debug)]
pub(crate) struct Walled {
    /// The bot in its map, as it is written without ends.
    judge: Judge,
    /// Its movement ahead and back then.
    swing: Swing,
    /// How far from the player it is in the source.
    trail: Trail,
}

/// Settings of a bot, as the numbers of [`Setting`].
#[derive(Debug, Clone, Copy)]
struct Genes {
    /// How much closer the far end is.
    far: f64,
    /// How much farther the near end is, if there is one.
    near: Option<f64>,
    /// The share of its times.
    times: f64,
    /// How many times longer its time back is.
    longer: f64,
}

impl Genes {
    /// Returns them with another value for a setting.
    fn with(self, setting: Setting, value: f64) -> Self {
        match setting {
            Setting::Far => Self { far: value, ..self },
            Setting::Near => Self {
                near: Some(value),
                ..self
            },
            Setting::Times => Self {
                times: value,
                ..self
            },
            Setting::Longer => Self {
                longer: value,
                ..self
            },
        }
    }
}

impl Walled {
    /// Returns a bot with one of its patterns as it is written, and how far from the player it is in the source.
    pub(crate) fn new(judge: Judge, written: &Pattern, trail: Trail) -> Option<Self> {
        let swing = written.forward?;
        Some(Self {
            judge,
            swing,
            trail,
        })
    }

    /// Returns the search for it.
    pub(crate) fn search(self) -> Search {
        Search {
            key: format!("{self:?}"),
            run: Box::new(move || _ = self.find()),
        }
    }

    /// Returns the ends and the times that let the bot move most like in the source, unless it does without ends.
    pub(crate) fn find(&self) -> Option<Times> {
        FOUND.get(format!("{self:?}"), || self.tune())
    }

    /// Tries one setting after the other.
    fn tune(&self) -> Option<Times> {
        let numbers = &KOVAAKS.distance_walls;
        let used = used(&self.trail.0)?;
        let yardstick = Yardstick::new(used, &self.trail.0)?;
        let mut best = Genes {
            far: 0.0,
            near: None,
            times: 1.0,
            longer: 1.0,
        };
        let mut least = f64::INFINITY;
        for (setting, values) in &numbers.tries {
            let tried: Vec<_> = values
                .iter()
                .map(|value| best.with(*setting, *value))
                .collect();
            let gaps = in_parallel(&tried, |genes| {
                self.gap(self.express(*genes, used), &yardstick)
            });
            let pairs = tried.into_iter().zip(gaps);
            let (genes, gap) = pairs.min_by(|(_, one), (_, other)| one.total_cmp(other))?;
            if gap < least {
                (best, least) = (genes, gap);
            }
        }
        let without = self.gap(None, &yardstick);
        let best = self.express(best, used)?;
        (least < numbers.clearly * without).then_some(best)
    }

    /// Returns the settings for some genes in the room that the bot uses, if one end is before the other.
    fn express(&self, genes: Genes, used: Range) -> Option<Times> {
        let size = used.max - used.min;
        let near = genes.near.map_or(0.0, |share| used.min + share * size);
        let ends = Range::new(near, used.max - genes.far * size);
        let there = self.swing.there.times(genes.times);
        let swing = Swing {
            there,
            back: self.swing.back.times(genes.times * genes.longer),
            first: self.swing.first.map(|first| first.times(genes.times)),
            ..self.swing
        };
        (ends.min < ends.max).then_some(Times { ends, swing })
    }

    /// Returns how far the bot is from the source with some settings, or as it is written without.
    fn gap(&self, times: Option<Times>, yardstick: &Yardstick) -> f64 {
        let change = |bot: &mut Bot| {
            let patterns = bot.patterns.iter_mut().zip(times);
            patterns.for_each(|(pattern, times)| {
                pattern.value.distance = Some(times.ends);
                pattern.value.forward = Some(times.swing);
            });
        };
        let distances = self.judge.changed_distances(change, None);
        distances.map_or(f64::INFINITY, |distances| yardstick.gap(&distances))
    }
}

/// Returns the room that a bot uses, without its nearest and farthest distances.
fn used(distances: &[f32]) -> Option<Range> {
    let mut places = distances.to_vec();
    places.sort_by(f32::total_cmp);
    let last = places.len().checked_sub(1)? as f64;
    let unused = KOVAAKS.distance_walls.unused;
    let [near, far] =
        [unused, 1.0 - unused].map(|share| f64::from(places[(share * last) as usize]));
    (near < far).then(|| Range::new(near, far))
}
