//! How a bot of Aimbeast changes its size, and whether that looks like a flight at the player.

use super::aimbeast::Records;
use super::world::Dash;
use geometry::maths::Maths;

/// Largest mean share by which the size may differ from how large a flying bot looks.
const SAME_SIZE: f64 = 0.15;

/// Largest share by which the time until the death may differ from that of the flight.
const SAME_TIME: f64 = 0.1;

/// Number of moments that are compared.
const MOMENTS: i32 = 1000;

/// Tells whether a bot lives as long as a flight with a speed takes from the first of two distances to the second one.
pub(super) fn is_in_time(life: f64, speed: f64, [distance, contact]: [f64; 2]) -> bool {
    let flight = (distance - contact) / speed;
    (life - flight).abs() <= SAME_TIME * flight
}

/// The size of a bot over its life (`AB_M_BOT`): it changes evenly from the first size to the second,
/// then to the third, and back to the first one.
#[derive(Debug, Clone, Copy)]
pub struct Growth {
    /// The three sizes as multiples of its own.
    sizes: [f64; 3],
    /// How long each change takes.
    times: [f64; 3],
    /// Time after which it dies, which is endless if it does not.
    life: f64,
}

impl Growth {
    /// Reads how a bot changes its size, if it does that once after each spawn.
    pub(super) fn read(bot: &Records) -> Option<Self> {
        let is_once = bot.flag("EnableSizeShifting?")
            && bot.text("SizeShiftingType") == "SEQUENCE"
            && bot.text("SizeShiftEndTrigger") == "NONE";
        let numbers =
            |key| ["Initial", "Mid", "End"].map(|it| bot.number(&format!("{it}{key}"), 1.0));
        is_once.then(|| Self {
            sizes: numbers("SizeMultiplier"),
            times: numbers("SizeDuration"),
            life: if bot.flag("LifeTime?") {
                bot.number("LifeTime", f64::INFINITY)
            } else {
                f64::INFINITY
            },
        })
    }

    /// Returns the size after a time.
    fn size(&self, time: f64) -> f64 {
        let [first, middle, last] = self.sizes;
        let mut start = 0.0;
        for (index, [from, to]) in [[first, middle], [middle, last], [last, first]]
            .into_iter()
            .enumerate()
        {
            let end = start + self.times[index];
            if time < end {
                return from + (to - from) * (time - start) / self.times[index];
            }
            start = end;
        }
        first
    }

    /// Tells whether the bot looks like one that flies at a player with the speed of a dash, from the
    /// first of two distances to the second one, and that dies there. The flight may begin a bit later
    /// than the life.
    pub fn looks_like(&self, dash: &Dash, [distance, contact]: [f64; 2]) -> bool {
        let speed = dash.way / dash.time;
        if !is_in_time(self.life, speed, [distance, contact]) {
            return false;
        }
        let gap = |moment: i32| {
            let time = (f64::from(moment) + 0.5) / f64::from(MOMENTS) * self.life;
            let left = (contact + speed * (self.life - time)).min(distance);
            (self.size(time) * left / distance).logarithm().abs()
        };
        (0..MOMENTS).map(gap).sum::<f64>() / f64::from(MOMENTS) <= SAME_SIZE
    }
}
