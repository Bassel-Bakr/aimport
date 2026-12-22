//! Keeps a bot that flies up and down between the floor and the ceiling (docs/porting-followup.md, C-076).
//!
//! Nothing solid stops such a flight in Aimbeast. The game looks for a floor and a ceiling once in a frame, and
//! turns the bot around if one is nearer than its range (`AB_M_BOT.txt` L3205-3230). The bot still has to
//! slow down then. A look is only as long as its range for bots of version 1.9 or later (L8508).

use super::walls::HEIGHTS;
use super::{NamedValue, number};

/// Reason for a bot whose full speed does not fit in its room.
pub(super) const SLOWER: &str = "it flies up and down more slowly, because Aimbeast does not stop it at a floor or a ceiling, and it could not turn around in time";

/// The first version of the game whose bots look as far as their ranges say.
const EXACT_LOOKS: f64 = 1.9;

/// Part of the free height in which a bot has to gain its speed and lose it again.
const USED: f64 = 0.9;

/// Largest part of the free height that a range takes, so that a bot is never too close to both ends.
const HALF: f64 = 0.5;

/// Longest time in seconds between two looks.
const FRAME: f64 = 1.0 / 60.0;

/// How a bot flies up, or how it flies down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Way {
    /// Its highest speed.
    pub speed: f64,
    /// How fast it gains that.
    pub acceleration: f64,
    /// How fast it slows down from it.
    pub deceleration: f64,
}

impl Way {
    /// Returns the same way with a speed that the bot can gain and lose again in a free height.
    fn within(self, height: f64) -> Self {
        let share = self.acceleration / (self.acceleration + self.deceleration);
        let stop = USED * height * share.min(HALF);
        let most = (2.0 * self.deceleration * stop).sqrt();
        Self {
            speed: self.speed.min(most),
            ..self
        }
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

/// Returns the ways up and down that fit in the free height of a bot, if that is known.
pub(super) fn fit(ways: [Way; 2], height: Option<f64>) -> [Way; 2] {
    let height = height.filter(|_| ways.iter().all(|way| way.stops()));
    height.map_or(ways, |height| {
        ways.map(|way| match way.speed {
            0.0 => way,
            _ => way.within(height),
        })
    })
}

/// Returns the records for how far a bot looks up and down. One that cannot stop keeps the usual ranges.
pub(super) fn records(ways: [Way; 2], height: Option<f64>) -> Vec<NamedValue> {
    if !ways.iter().all(|way| way.stops()) {
        return Vec::new();
    }
    let most = height.map_or(f64::INFINITY, |height| height * HALF);
    let ranges = ways.map(|way| number(way.range().min(most)));
    let mut records: Vec<_> = HEIGHTS.into_iter().zip(ranges).collect();
    records.push(("GameVersion", number(EXACT_LOOKS)));
    records
}

/// Tests for flights, which play the rule of the game from the head of this file.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::aimbeast::format::Value;
    use crate::heights::dice::Dice;

    /// Length of a run in frames of 1/60 s.
    const FRAMES: usize = 60 * 60;

    /// Returns a flight that is the same up and down.
    fn even(speed: f64, acceleration: f64, deceleration: f64) -> [Way; 2] {
        [Way {
            speed,
            acceleration,
            deceleration,
        }; 2]
    }

    /// Returns how far up and down a bot looks.
    fn ranges(records: &[NamedValue]) -> [f64; 2] {
        HEIGHTS.map(|name| {
            let record = records.iter().find(|(key, _)| *key == name);
            match record.map(|(_, value)| value) {
                Some(Value::Float(range)) => f64::from(*range),
                _ => 50.0,
            }
        })
    }

    /// Returns the lowest and the highest place of a bot that starts in a room from 0 to a height, and takes new
    /// directions after random times up to a longest one.
    fn play(ways: [Way; 2], ranges: [f64; 2], height: f64, longest: f64, seed: u64) -> [f64; 2] {
        let mut dice = Dice(seed);
        let (mut place, mut speed, mut is_up) = (height * dice.roll(), 0.0, dice.roll() < 0.5);
        let (mut until, mut is_turned) = (longest * dice.roll(), false);
        let mut ends = [place; 2];
        for frame in 0..FRAMES {
            let now = frame as f64 * FRAME;
            let is_near = [height - place, place].map(|gap| gap >= 0.0);
            let is_near = [
                is_near[0] && height - place < ranges[0],
                is_near[1] && place < ranges[1],
            ];
            let is_close = is_near[0] || is_near[1];
            if is_close && !is_turned {
                is_up = if is_up { !is_near[0] } else { is_near[1] };
            } else if !is_close && (is_turned || now >= until) {
                is_up ^= !is_turned;
                until = now + longest * dice.roll();
            }
            is_turned = is_close;
            let way = ways[usize::from(!is_up)];
            let aim = if is_up { way.speed } else { -way.speed };
            let is_braking = speed * aim < 0.0;
            let old = ways[usize::from(speed < 0.0)];
            let step = if is_braking {
                old.deceleration
            } else {
                way.acceleration
            } * FRAME;
            speed += (aim - speed).clamp(-step, step);
            place += speed * FRAME;
            ends = [ends[0].min(place), ends[1].max(place)];
        }
        ends
    }

    /// Bots stay in their room, whether their speed is low, too high for the room or never reached. With the usual
    /// range of 50 cm, they leave it.
    #[test]
    fn bots_stay_in_their_room() {
        for (ways, height) in [
            (even(600.0, 800.0, 800.0), 500.0),
            (even(1000.0, 1000.0, 1000.0), 812.0),
            (even(100_000.0, 900.0, 900.0), 1064.0),
            (even(600.0, 800.0, 200.0), 1500.0),
            (even(11500.0, 4500.0, 4500.0), 8500.0),
        ] {
            let own = fit(ways, Some(height));
            let ranges = ranges(&records(own, Some(height)));
            let mut leaves = false;
            for seed in 0..20 {
                let [low, high] = play(own, ranges, height, 1.5, seed);
                assert!(
                    low > -10.0 && high < height + 10.0,
                    "{ways:?}: {low} {high}"
                );
                let [low, high] = play(ways, [50.0; 2], height, 1.5, seed);
                leaves |= low < -50.0 || high > height + 50.0;
            }
            assert!(leaves, "{ways:?}");
        }
    }

    /// A bot that fits in its room keeps its speed, one without a speed looks nowhere, and one that cannot slow down
    /// stays as it is.
    #[test]
    fn other_flights_stay_the_same() {
        let ways = even(400.0, 800.0, 800.0);
        assert_eq!(fit(ways, Some(1000.0)), ways);
        assert_eq!(fit(ways, None), ways);
        let mut rises = even(2050.0, 1900.0, 2000.0);
        rises[1] = Way {
            speed: 0.0,
            acceleration: 0.0,
            deceleration: 2000.0,
        };
        let rises = fit(rises, Some(3500.0));
        assert_eq!(rises[1].speed, 0.0);
        assert_eq!(ranges(&records(rises, Some(3500.0)))[1], 0.0);
        let endless = even(2050.0, 1900.0, 0.0);
        assert_eq!(fit(endless, Some(3500.0)), endless);
        assert!(records(endless, Some(3500.0)).is_empty());
    }
}
