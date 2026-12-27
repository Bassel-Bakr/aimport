//! Keeps a bot that flies up and down between the floor and the ceiling (docs/porting-followup.md, C-076).
//!
//! Nothing solid stops such a flight in Aimbeast. The game looks for a floor and a ceiling once in a frame, and
//! turns the bot around if one is nearer than its range (`AB_M_BOT.txt` L3205-3230). The bot still has to
//! slow down then. A look is only as long as its range for bots of version 1.9 or later (L8508).

#[cfg(test)]
mod tests;

use crate::common::looks::HEIGHTS;
use crate::file::parts::{NamedValue, number};

/// Reason for a bot whose full speed does not fit in its room.
pub(crate) const SLOWER: &str = "it flies up and down more slowly, because Aimbeast does not stop it at a floor or a ceiling, and it could not turn around in time";

/// The first version of the game whose bots look as far as their ranges say.
const EXACT_LOOKS: f64 = 1.9;

/// Part of the free height in which a bot has to gain its speed and lose it again.
const USED: f64 = 0.9;

/// Longest time in seconds between two looks: a single frame of a computer that stutters, whatever its frame rate is
/// otherwise. The game looks for a floor and a ceiling once in a frame. A bot that passes its whole range in one frame flies out
/// of the map and never comes back, which cannot happen to that of the source. So this is no copy of a stutter, but room
/// for one (docs/porting-followup.md, C-076).
const FRAME: f64 = 0.1;

/// How a bot flies up, or how it flies down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Way {
    /// Its highest speed.
    pub speed: f64,
    /// How fast it gains that.
    pub acceleration: f64,
    /// How fast it slows down from it.
    pub deceleration: f64,
}

impl Way {
    /// Returns the same way with a speed that the bot can gain and lose again in a free height. Beside its range up and
    /// down, that has a part between them that the bot does not cross in a single frame.
    fn within(self, height: f64) -> Self {
        let share = self.acceleration / (self.acceleration + self.deceleration);
        let gained = (2.0 * self.deceleration * USED * height * share).sqrt();
        self.up_to(gained)
            .with_range(height / 2.0, FRAME + FRAME / 2.0)
    }

    /// Returns the same way with a speed that is not higher than another one.
    fn up_to(self, most: f64) -> Self {
        Self {
            speed: self.speed.min(most),
            ..self
        }
    }

    /// Returns the same way with a speed whose range is not longer than some way, if the bot goes on for some time before
    /// it slows down.
    fn with_range(self, way: f64, delay: f64) -> Self {
        let slowed = (delay * delay + 2.0 * way / self.deceleration).sqrt() - delay;
        self.up_to(self.deceleration * slowed)
    }

    /// Returns how far from something the bot has to turn around so that it stops before that.
    fn range(self) -> f64 {
        if self.speed == 0.0 {
            return 0.0;
        }
        self.speed * self.speed / (2.0 * self.deceleration) + self.speed * FRAME
    }

    /// Tells whether the bot can stop.
    fn stops(self) -> bool {
        self.speed == 0.0 || self.deceleration > 0.0
    }
}

/// Returns the longest range of a bot with these ways in a free height, so that it is not close to the floor in one frame and
/// to the ceiling in the next one. The game would not turn it around then.
fn longest(ways: [Way; 2], height: f64) -> f64 {
    let fastest = ways[0].speed.max(ways[1].speed);
    ((height - fastest * FRAME) / 2.0).max(0.0)
}

/// Returns the ways up and down that fit in the free height of a bot, if that is known.
pub(crate) fn fit(ways: [Way; 2], height: Option<f64>) -> [Way; 2] {
    let height = height.filter(|_| ways.iter().all(|way| way.stops()));
    height.map_or(ways, |height| {
        let own = ways.map(|way| match way.speed {
            0.0 => way,
            _ => way.within(height),
        });
        own.map(|way| match way.speed {
            0.0 => way,
            _ => way.with_range(longest(own, height), FRAME),
        })
    })
}

/// Returns the records for how far a bot looks up and down. One that cannot stop keeps the usual ranges.
pub(crate) fn records(ways: [Way; 2], height: Option<f64>) -> Vec<NamedValue> {
    if !ways.iter().all(|way| way.stops()) {
        return Vec::new();
    }
    let most = height.map_or(f64::INFINITY, |height| longest(ways, height));
    let ranges = ways.map(|way| number(way.range().min(most)));
    let mut records: Vec<_> = HEIGHTS.into_iter().zip(ranges).collect();
    records.push(("GameVersion", number(EXACT_LOOKS)));
    records
}
