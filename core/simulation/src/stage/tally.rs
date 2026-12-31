//! Counts the points of a run (`T_HUD`, `AB_C_Trainer` `Hit`, `Miss` and `CalculateKill`).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::strides::{Gains, Pace, Step, Strides};
use crate::zones::acts::Ask;

/// What gives points in a scenario.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Points {
    /// The points for a kill.
    pub kill: f64,
    /// Whether they are divided by the seconds for which the bot has lived.
    pub is_hasty: bool,
    /// The points for a hit of the body.
    pub body: f64,
    /// The points for a hit of the head.
    pub head: f64,
    /// What the points are multiplied by, one after the other.
    pub factors: [Option<Factor>; 2],
    /// The time limit of the scenario in real seconds, which no bonus changes.
    pub limit: f64,
    /// What gives points for how the player moves.
    pub pace: Pace,
}

/// What the points of a run can be multiplied by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Factor {
    /// The part of the shots that have hit.
    Accuracy,
    /// The part of the hits that were on the head.
    Heads,
    /// The damage of all hits.
    Damage,
    /// The kills for each death of the player. Without a death, this is 0.
    Duel,
    /// The whole seconds that are left of the time limit.
    Left,
}

/// By what a bot multiplies the points that it gives.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Worth {
    /// Those of a kill.
    pub kill: f64,
    /// Those of a hit of the body.
    pub body: f64,
    /// Those of a hit of the head.
    pub head: f64,
}

impl Default for Worth {
    /// Returns a bot that changes nothing.
    fn default() -> Self {
        Self {
            kill: 1.0,
            body: 1.0,
            head: 1.0,
        }
    }
}

/// What the game counts besides points.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Counts {
    /// The kills.
    kills: f64,
    /// The deaths of the player.
    deaths: f64,
    /// The hits.
    hits: f64,
    /// Those of them on the head.
    heads: f64,
    /// The shots that have missed.
    misses: f64,
    /// The damage of all hits.
    damage: f32,
}

/// What the score is reckoned from.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Sums {
    /// The points.
    points: f64,
    /// All else that the score knows.
    known: Counts,
    /// How the player has moved.
    strides: Strides,
}

/// What has happened in a run so far.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Tally {
    /// The points so far, which are whole.
    points: f64,
    /// All else so far.
    now: Counts,
    /// What the score knows of that. The game only copies it once in a frame (`UpdateInfo` in `AB_C_Trainer`, 41243, and `UpdateStats` in `T_HUD`).
    known: Counts,
    /// How the player has moved.
    strides: Strides,
    /// What the score was reckoned from when something last ended the run. What happens after that only counts if something ends the run once more.
    last: Option<Sums>,
}

impl Tally {
    /// Counts a hit, before it does anything to the bot (AB_C_Trainer 34408 to 36905).
    pub(super) fn hit(&mut self, points: &Points, worth: &Worth, is_head: bool, damage: f64) {
        self.now.hits += 1.0;
        self.now.heads += f64::from(is_head);
        self.now.damage += damage as f32;
        let gain = if is_head {
            product(points.head, worth.head)
        } else {
            product(points.body, worth.body)
        };
        self.heed((Ask::Points, rounded(gain)));
    }

    /// Counts a kill of a bot that has lived for some time (`T_HUD` `UpdateScoreKill` 2202).
    pub(super) fn kill(&mut self, points: &Points, worth: &Worth, age: f64) {
        let gain = product(points.kill, worth.kill);
        self.now.kills += 1.0;
        self.heed((
            Ask::Points,
            rounded(match points.is_hasty {
                true if age == 0.0 => 0.0,
                true => f64::from(gain as f32 / age as f32),
                false => gain,
            }),
        ));
    }

    /// Counts a miss (AB_C_Trainer 33554).
    pub(super) fn miss(&mut self) {
        self.now.misses += 1.0;
    }

    /// Tells the score all that has happened until now, with so many deaths of the player.
    pub(crate) fn tell(&mut self, deaths: u32) {
        self.known = Counts {
            deaths: f64::from(deaths),
            ..self.now
        };
    }

    /// Stops the timers that give points for how the player moves (`T_HUD` `StopScoringTimers` 42096).
    pub(super) fn stop(&mut self) {
        self.strides.stop();
    }

    /// Reckons the score at the end of the run from what has happened until now (`T_HUD` 9044).
    pub(super) fn reckon(&mut self) {
        self.last = Some(self.sums());
    }

    /// Returns what the score would be reckoned from now.
    fn sums(&self) -> Sums {
        Sums {
            points: self.points,
            known: self.known,
            strides: self.strides,
        }
    }

    /// Adds or takes away what an event says. Only taking away never leaves less than 0 (`T_HUD` 432 and 47388).
    pub(crate) fn heed(&mut self, (ask, power): (Ask, f64)) {
        match ask {
            Ask::Points => self.points += power,
            Ask::Fine => self.points = (self.points - power).max(0.0),
            _ => {}
        }
    }

    /// Begins to count how the player moves.
    pub(super) fn begin(&mut self, pace: &Pace, beat: f64) {
        self.strides.begin(pace, beat);
    }

    /// Lets the clock of the timers for the moves go on for a frame that begins.
    pub(super) fn pass(&mut self, beat: f64) {
        self.strides.pass(beat);
    }

    /// Hears the keys of the player in a frame.
    pub(super) fn stride(&mut self, pace: &Pace, held: [bool; 4], step: &Step) {
        self.strides.heed(pace, held, step);
        self.learn(step);
    }

    /// Lets the score know all that has happened until now if something has just shown it that.
    fn learn(&mut self, step: &Step) {
        if self.strides.has_shown() {
            self.tell(step.deaths);
        }
    }

    /// Returns when the timer with a number ends that counts how the player moves, since the begin of the run.
    pub(super) fn stride_ends(&self, number: usize, beat: f64) -> f64 {
        self.strides.end(number, beat)
    }

    /// Lets that timer come, which can also take points away (`T_HUD` 49998), and tells whether it goes on by itself.
    pub(super) fn ring(&mut self, number: usize, pace: &Pace, step: &Step) -> bool {
        let (losses, goes_on) = self.strides.ring(number, pace, step);
        if let Gains::Penalty { loss, .. } = pace.gains {
            (0..losses).for_each(|_| self.heed((Ask::Fine, loss)));
        }
        self.learn(step);
        goes_on
    }

    /// Returns the score at a time in real seconds, or that of the end once the run is over (`T_HUD` `CalculateScore` 24298 to 26321). All of it is reckoned with 32 bits, one factor after the other
    /// (0x1431a2700, 0x1431a2890, 0x1431ab900), and a rounded square can have a root just below a whole number.
    pub fn score(&self, points: &Points, time: f64) -> f64 {
        let Sums {
            points: sum,
            known,
            strides,
        } = self.last.unwrap_or_else(|| self.sums());
        let Counts {
            kills,
            deaths,
            hits,
            heads,
            misses,
            damage,
        } = known;
        let moves = strides.points(&points.pace);
        let whole = united(sum, moves, &points.pace.gains);
        let factors = points.factors.iter().flatten();
        let factors = factors.map(|factor| match factor {
            Factor::Accuracy => share(hits, hits + misses),
            Factor::Heads => share(heads, hits),
            Factor::Damage => damage,
            Factor::Duel => part(kills, deaths),
            Factor::Left => points.limit as f32 - time.trunc() as f32,
        });
        let square = factors.fold(whole * whole, |square, factor| square * factor);
        f64::from(square.max(0.0).sqrt())
    }
}

/// Returns the points for bots together with those for how the player moves. All are whole and added up before they get 32 bits, but a distance has these already (`T_HUD` 24298 to 24516).
fn united(points: f64, moves: f64, gains: &Gains) -> f32 {
    if let Gains::Distance { .. } = gains {
        points as f32 + moves as f32
    } else {
        (points + moves) as f32
    }
}

/// Multiplies two numbers like the game, which keeps them and their product with 32 bits (0x1431a2890). So 100 times 0.29 is 29 and not a bit less.
pub fn product(one: f64, other: f64) -> f64 {
    f64::from(one as f32 * other as f32)
}

/// Returns a part of a whole, or 0 without one.
fn part(part: f64, whole: f64) -> f32 {
    if whole == 0.0 {
        0.0
    } else {
        part as f32 / whole as f32
    }
}

/// Returns a part of a whole that the game keeps as a percentage (AB_C_Trainer L1300 and L1784, `T_HUD` L862 and L858).
fn share(one: f64, whole: f64) -> f32 {
    part(one, whole) * 100.0 / 100.0
}

/// Rounds to a whole number, and halves up, step by step as in the game (0x1431aa972 to 0x1431aa995): twice the number and a half has 32 bits, is rounded to the nearest even one, and loses its last bit. So
/// a number just below a half can already be 1, and one that is too large is the lowest one.
pub fn rounded(points: f64) -> f64 {
    let twice = (points as f32 * 2.0 + 0.5).round_ties_even();
    let is_known = (i32::MIN as f32..-(i32::MIN as f32)).contains(&twice);
    let whole = if is_known { twice as i32 } else { i32::MIN };
    f64::from(whole >> 1)
}

#[cfg(test)]
mod tests;
