//! Finds out how long the ways of a bot are whose times begin anew with each pattern (docs/porting-followup.md, C-013).

#[cfg(test)]
mod tests;

use crate::SIMULATION;
use crate::zones::{drawn, renew};
use contracts::scenario::profiles::{Bot, Pattern, Range, Start, Swing};
use physics::PHYSICS;
use physics::distances::draw;
use physics::heights::dice::Dice;
use physics::walking::Own;

/// One of the two directions in which a bot moves on the level.
#[derive(Debug, Clone, Copy)]
struct Axis {
    /// Returns the movement of a pattern there.
    swing: fn(&Pattern) -> Option<Swing>,
    /// Returns where a bot with a pattern first moves there.
    first: fn(&Pattern) -> Option<Start>,
    /// Its place in what a renewal says about directions.
    place: usize,
    /// Whether a pattern that does not move there leads to the second half.
    usual: bool,
}

/// Both directions. A movement that is upright counts as one to the sides.
const AXES: [Axis; 2] = [
    Axis {
        swing: |pattern| pattern.sideways.or(pattern.upright()),
        first: |pattern| match pattern.upright() {
            Some(_) => pattern.first.upward,
            None => pattern.first.sideways,
        },
        place: 0,
        usual: true,
    },
    Axis {
        swing: |pattern| pattern.forward,
        first: |pattern| pattern.first.forward,
        place: 1,
        usual: false,
    },
];

/// What is known about the times of some ways.
#[derive(Debug, Clone, Copy)]
struct Tally {
    /// Number of ways.
    count: f64,
    /// Sum of their times.
    sum: f64,
    /// Sum of the squares of their times.
    squares: f64,
    /// The shortest time.
    least: f64,
}

impl Default for Tally {
    fn default() -> Self {
        Self {
            count: 0.0,
            sum: 0.0,
            squares: 0.0,
            least: f64::INFINITY,
        }
    }
}

impl Tally {
    /// Adds the time of a way.
    fn add(&mut self, time: f64) {
        self.count += 1.0;
        self.sum += time;
        self.squares += time * time;
        self.least = self.least.min(time);
    }

    /// Returns the range with the same mean, and as far as possible the same spread, unless the mean is that of the own
    /// range of the bot.
    fn fitted(&self, own: Range) -> Range {
        let mean = self.sum / self.count;
        let is_same = (mean - own.mean()).abs()
            <= SIMULATION.renewals.same * own.mean() + SIMULATION.renewals.moment;
        if self.count == 0.0 || is_same || own.min >= SIMULATION.renewals.longest {
            return own;
        }
        let spread = (3.0 * (self.squares / self.count - mean * mean).max(0.0)).sqrt();
        let mean = mean.min(SIMULATION.renewals.longest);
        let half = spread.min(mean - self.least).max(0.0);
        Range::new(mean - half, mean + half)
    }
}

/// Returns the movement to the sides and ahead of each pattern of a bot, with the times that its ways really take. A bot
/// whose times go on from pattern to pattern moves in the same way with them.
pub fn real_ways(bot: &Bot) -> Vec<[Option<Swing>; 2]> {
    let [sides, ahead] = AXES.map(|axis| (axis, play(bot, axis)));
    let patterns = bot.patterns.iter().enumerate();
    let ways = patterns.map(|(index, pattern)| {
        [&sides, &ahead].map(|(axis, tallies)| {
            let swing = (axis.swing)(&pattern.value)?;
            let [there, back] = tallies[index];
            let [there, back] = [there.fitted(swing.there), back.fitted(swing.back)];
            let is_same = [there, back] == [swing.there, swing.back];
            Some(Swing {
                there,
                back,
                first: swing.first.filter(|_| is_same),
                ..swing
            })
        })
    });
    ways.collect()
}

/// Returns how long the ways of a bot last on average with all of its patterns, to the sides and ahead or back, if it moves there.
pub fn mean_ways(bot: &Bot) -> [Option<f64>; 2] {
    AXES.map(|axis| {
        let ways = play(bot, axis);
        let ways = ways.iter().flatten();
        let all = ways.map(|tally| (tally.count, tally.sum));
        let (count, sum) = all.fold((0.0, 0.0), |all, way| (all.0 + way.0, all.1 + way.1));
        (count > 0.0).then(|| sum / count)
    })
}

/// Plays the keys of a bot for one direction, and returns the times of the ways both there and back that began with each
/// pattern.
fn play(bot: &Bot, axis: Axis) -> Vec<[Tally; 2]> {
    let patterns = &bot.patterns;
    let mut tallies = vec![[Tally::default(); 2]; patterns.len()];
    let mut dice = Dice(SIMULATION.renewals.seed);
    let mut turn = first_turn(bot, &mut dice);
    let Some(pattern) = patterns.get(turn).map(|it| &it.value) else {
        return tallies;
    };
    let first = (axis.first)(pattern);
    let mut own = Own::new((axis.swing)(pattern), first, &mut dice);
    let mut change = length(bot, pattern, &mut dice);
    let (mut begun, mut since, mut now) = (turn, 0.0, 0.0);
    for _ in 0..SIMULATION.renewals.events {
        if own.swing.is_some() && own.until <= change {
            let end = own.until;
            now = end;
            tallies[begun][usize::from(own.is_back)].add(end - since);
            own.go(end, !own.is_back, true, &mut dice);
            (begun, since) = (turn, own.rests);
            continue;
        }
        now = change;
        let was_back = own.is_back;
        let moved = own.swing.is_some() && now >= own.rests;
        turn = next_turn(bot, turn, &mut dice);
        let pattern = &patterns[turn].value;
        take(&mut own, pattern, axis, now, &mut dice);
        if now < own.rests {
            since = own.rests;
        } else if !moved || own.swing.is_none() || own.is_back != was_back {
            if moved {
                tallies[begun][usize::from(was_back)].add(now - since);
            }
            (begun, since) = (turn, now);
        }
        change = now + length(bot, pattern, &mut dice).max(PHYSICS.clock.frame);
    }
    if own.swing.is_some() && now > since {
        tallies[begun][usize::from(own.is_back)].add(now - since);
    }
    tallies
}

/// Lets a bot take a pattern in one direction.
fn take(own: &mut Own, pattern: &Pattern, axis: Axis, now: f64, dice: &mut Dice) {
    own.swing = (axis.swing)(pattern);
    let Some(renewal) = pattern.renewal else {
        return;
    };
    let first = (axis.first)(pattern);
    let returns = renewal.returns[axis.place];
    renew(own, first, returns, axis.usual, now, dice);
}

/// Returns how long a bot keeps a pattern this time.
fn length(bot: &Bot, pattern: &Pattern, dice: &mut Dice) -> f64 {
    draw(pattern.time.unwrap_or(bot.pattern_time), dice)
}

/// Returns the number of the first pattern of a bot.
fn first_turn(bot: &Bot, dice: &mut Dice) -> usize {
    if bot.patterns_in_order {
        0
    } else {
        drawn(&bot.patterns, dice)
    }
}

/// Returns the number of the pattern that a bot takes after another one.
fn next_turn(bot: &Bot, last: usize, dice: &mut Dice) -> usize {
    if bot.patterns_in_order {
        (last + 1) % bot.patterns.len().max(1)
    } else {
        drawn(&bot.patterns, dice)
    }
}
