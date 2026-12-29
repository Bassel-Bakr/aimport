//! Reads how a bot draws its next direction if it does not take two of them in turns (docs/porting-followup.md, C-101).

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::profiles::avoids_repeating;
use crate::file::files::Profile;
use contracts::scenario::profiles::{Draws, Range, Swing};
use geometry::maths::Maths;

/// One way of a bot: to the sides, or ahead and back.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Way {
    /// The names of its two directions.
    pub directions: [&'static str; 2],
    /// The names of the directions whose weights also count, though they lead another way.
    others: &'static [&'static str],
    /// How often the game asks for both directions until it rests.
    tries: i32,
    /// The switch with which the bot never rests.
    pub forced: &'static str,
}

/// To the left and to the right.
pub(crate) const SIDES: Way = Way {
    directions: ["Left", "Right"],
    others: &[],
    tries: 2,
    forced: "ForcedLR?",
};

/// Ahead and back.
pub(crate) const ENDS: Way = Way {
    directions: ["Forward", "Back"],
    others: &["Left", "Right"],
    tries: 1,
    forced: "ForcedFB?",
};

impl Way {
    /// Returns how long each direction lasts that a bot can take, and no time for others. A bot that surely takes both in
    /// turns can take them without any weight.
    pub fn times(&self, profile: &Profile, takes_turns: bool) -> [Range; 2] {
        let draws = self.draws(profile, None);
        [0, 1].map(|index| {
            if takes_turns || draws.chances[index] > 0.0 {
                draws.times[index]
            } else {
                Range::default()
            }
        })
    }

    /// Returns how a bot draws its next direction on this way, if it does not take both in turns. If a change of its movement profile
    /// asks for the opposite one, this needs the time for which it keeps this one.
    pub fn draws(&self, profile: &Profile, stay: Option<Range>) -> Draws {
        let weight = |name: &&str| profile.number(&format!("{name}Weight")).max(0.0);
        let own = self.directions.each_ref().map(weight);
        let all = own.iter().sum::<f64>() + self.others.iter().map(weight).sum::<f64>();
        let shares = own.map(|own| if all > 0.0 { own / all } else { 0.0 });
        let times = self.directions.map(|name| {
            lasting(profile.range(&format!("{name}MinTime"), &format!("{name}MaxTime")))
        });
        let [there, back] = times;
        Draws {
            chances: chances(shares, self.tries, profile.flag(self.forced)),
            turns: if profile.flag(self.forced) {
                [1.0; 2]
            } else {
                shares
            },
            sure: times.map(|time| match stay {
                _ if avoids_repeating(profile) => 1.0,
                Some(stay) => changed(time, stay),
                None => 0.0,
            }),
            times,
            rest: Range::new(
                f64::midpoint(there.min, back.min),
                f64::midpoint(there.max, back.max),
            ),
        }
    }
}

/// Returns how long a direction that a bot takes lasts with such a time.
pub(crate) fn lasting(time: Range) -> Range {
    if time.max > 0.0 {
        time
    } else {
        Range::new(
            AIMBEAST.movement_draws.lasting,
            AIMBEAST.movement_draws.lasting,
        )
    }
}

/// Returns in which part of its ways a bot changes its movement profile, if it keeps each for some time and a way begins at any moment
/// of that. The engine sets no timer for a time of 0. The integral of the chance to keep the profile gives the mean over all ways.
pub(crate) fn changed(way: Range, stay: Range) -> f64 {
    let (mean, spread) = (stay.mean(), stay.max - stay.min);
    if mean <= 0.0 {
        return 0.0;
    }
    let until_least = |time: f64| time - time * time / (2.0 * mean);
    let kept = |time: f64| {
        if time <= stay.min {
            until_least(time)
        } else {
            let left = (stay.max - time).max(0.0);
            let later = if spread > 0.0 {
                (spread.whole_power(3) - left.whole_power(3)) / (6.0 * mean * spread)
            } else {
                0.0
            };
            until_least(stay.min) + later
        }
    };
    let is_same = way.max <= way.min;
    let still = if is_same {
        still_there(way.min, stay)
    } else {
        (kept(way.max) - kept(way.min)) / (way.max - way.min)
    };
    1.0 - still
}

/// Returns how often a bot still has its movement profile some time after any moment.
fn still_there(time: f64, stay: Range) -> f64 {
    if time <= stay.min {
        1.0 - time / stay.mean()
    } else if time < stay.max {
        (stay.max - time).whole_power(2) / ((stay.max - stay.min) * (stay.max + stay.min))
    } else {
        0.0
    }
}

/// Returns the chances of two directions with these shares of the weights. The game asks for one after the other some
/// times, in either order, and then takes any of them if the bot must not rest.
fn chances([there, back]: [f64; 2], tries: i32, is_forced: bool) -> [f64; 2] {
    let missed = (1.0 - there) * (1.0 - back);
    let all_missed = missed.whole_power(tries);
    let rounds = if missed < 1.0 {
        (1.0 - all_missed) / (1.0 - missed)
    } else {
        0.0
    };
    let any = if is_forced { all_missed / 2.0 } else { 0.0 };
    let one = |own: f64, other: f64| own * (1.0 - other / 2.0) * rounds + any;
    [one(there, back), one(back, there)]
}

/// Returns a movement in turns that is similar to such draws: each way lasts as long as all in a row in one direction, and each
/// pause as long as the rests between them.
pub(crate) fn similar(draws: &Draws, pause: Range) -> Swing {
    use contracts::scenario::profiles::Half::{Back, There};
    let rests = |chances: [f64; 2]| (1.0 - chances[0] - chances[1]).max(0.0);
    let all_rests = draws.rest.mean() / (1.0 - rests(draws.chances));
    let halves = [There, Back].map(|half| {
        let index = usize::from(half == Back);
        let next = draws.after(Some(half));
        let others = 1.0 - next[index];
        let time = draws.times[index];
        let way = Range::new(time.min, 2.0 * time.mean() / others - time.min);
        (way, rests(next) / others * all_rests)
    });
    let [(there, one), (back, other)] = halves;
    Swing {
        there,
        back,
        pause: Range::new(pause.min, pause.max + one + other),
        ..Swing::default()
    }
}
