//! Movement that a person recorded, cut into pieces that each become a movement profile with a recording of
//! its own (docs/porting-followup.md, C-089).

#[cfg(test)]
mod tests;

use crate::file::recordings;
use contracts::scenario::profiles::{Bot, Half, Pattern, Range, Recording, Step};
use physics::distances::draw;
use physics::heights::dice::Dice;

/// Seed of all choices, so that a scenario always becomes the same one.
const SEED: u64 = 89;

/// How many of its mean times up or down a piece of a flying bot lasts at least. Each new piece turns the bot
/// around, so short ones would do that too often.
const TURNS: f64 = 10.0;

/// Seconds for which a recording goes on after the end of its piece, so that the bot always has a direction.
const SPARE: f64 = 1.0;

/// What a bot does from one of the places where it can start.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Piece {
    /// How often it is used compared to the others of the bot.
    pub(crate) weight: f64,
    /// The steps in their order.
    pub(crate) steps: Vec<Step>,
}

impl Piece {
    /// Returns how long it lasts.
    pub(crate) fn time(&self) -> f64 {
        self.steps.iter().map(|step| step.time).sum()
    }

    /// Returns the steps for a file. Those with the same directions in a row become one.
    pub(crate) fn recorded(&self) -> Vec<recordings::Step> {
        let mut steps: Vec<recordings::Step> = Vec::new();
        let mut time = 0.0;
        for step in &self.steps {
            let next = recordings::Step {
                time: time as f32,
                forward: way(step.forward),
                right: -way(step.sideways),
                ..recordings::Step::default()
            };
            let is_same =
                |last: &recordings::Step| last.forward == next.forward && last.right == next.right;
            if !steps.last().is_some_and(is_same) {
                steps.push(next);
            }
            time += step.time;
        }
        let last = steps.last().copied().unwrap_or_default();
        steps.push(recordings::Step {
            time: (time + SPARE) as f32,
            ..last
        });
        steps
    }
}

/// Returns 1 for the first half of a movement, -1 for the other one, and 0 for neither.
fn way(half: Option<Half>) -> f32 {
    match half {
        None => 0.0,
        Some(Half::There) => 1.0,
        Some(Half::Back) => -1.0,
    }
}

/// The recordings of a bot, and how it changes between them.
struct Tapes<'a> {
    /// Each movement pattern with its recording.
    all: Vec<(&'a Pattern, &'a Recording)>,
    /// Whether they follow each other in their order.
    in_order: bool,
    /// Time until the next one, for those without an own time.
    time: Range,
    /// Shortest time of a piece.
    shortest: f64,
}

/// Cuts the recordings of a bot into pieces, and returns those that start in each of its patterns. With
/// patterns in their order, all start in the first one. Returns nothing if the bot has other patterns, or
/// one that keeps a distance, because a recording would ignore that.
pub(crate) fn cut(bot: &Bot) -> Option<Vec<Vec<Piece>>> {
    let patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    let recorded = patterns.map(|pattern| {
        let recording = pattern.recording.as_ref();
        let recording = recording.filter(|_| pattern.distance.is_none());
        recording.map(|recording| (pattern, recording))
    });
    let tapes = Tapes {
        all: recorded.collect::<Option<_>>()?,
        in_order: bot.patterns_in_order,
        time: bot.pattern_time,
        shortest: shortest(bot),
    };
    let ends = |(pattern, _): &(&Pattern, _)| tapes.time_of(pattern).max > 0.0;
    let can_change = tapes.all.len() < 2 || tapes.all.iter().all(ends);
    (!tapes.all.is_empty() && can_change).then(|| tapes.pieces())
}

/// Returns how long a piece of a bot lasts at least.
fn shortest(bot: &Bot) -> f64 {
    let patterns = bot.patterns.iter();
    let swings = patterns.filter_map(|pattern| pattern.value.upward);
    let times = swings.map(|swing| f64::midpoint(swing.there.mean(), swing.back.mean()));
    TURNS * times.fold(0.0, f64::max)
}

/// The places where a recording can start, in a random order like shuffled cards. So each is used as often as
/// the others.
struct Deck {
    /// All places.
    places: Vec<usize>,
    /// Number of places that were not used since they were last shuffled.
    left: usize,
    /// Number of places that were dealt so far.
    dealt: usize,
}

impl Deck {
    /// Takes the places of a recording.
    fn new(count: usize) -> Self {
        Self {
            places: (0..count).collect(),
            left: 0,
            dealt: 0,
        }
    }

    /// Tells whether each place was used at least once.
    fn is_used(&self) -> bool {
        self.dealt >= self.places.len()
    }

    /// Returns the next place.
    fn deal(&mut self, dice: &mut Dice) -> usize {
        if self.left == 0 {
            self.left = self.places.len();
            for end in (1..self.places.len()).rev() {
                self.places.swap(end, dice.pick(end + 1));
            }
        }
        self.left -= 1;
        self.dealt += 1;
        self.places[self.left]
    }
}

impl Tapes<'_> {
    /// Returns how long the bot stays with a pattern.
    fn time_of(&self, pattern: &Pattern) -> Range {
        pattern.time.unwrap_or(self.time)
    }

    /// Returns the pieces that start in each of the patterns. There are just as many as it takes until each place
    /// of each recording was used.
    fn pieces(&self) -> Vec<Vec<Piece>> {
        let mut dice = Dice(SEED);
        let recordings = self.all.iter().map(|(_, recording)| recording);
        let mut decks: Vec<_> = recordings.map(|it| Deck::new(it.places())).collect();
        let count = if self.in_order { 1 } else { self.all.len() };
        let mut rounds = Vec::new();
        while !decks.iter().all(Deck::is_used) {
            let starts = 0..count;
            let round = starts.map(|index| self.walk(index, &mut decks, &mut dice));
            rounds.push(round.collect::<Vec<_>>());
        }
        let starts = self.all.iter().take(count).enumerate();
        let pieces = starts.map(|(index, (pattern, _))| {
            let pieces = rounds.iter().map(|round| Piece {
                weight: pattern.weight / rounds.len() as f64,
                steps: round[index].clone(),
            });
            pieces.collect()
        });
        pieces.collect()
    }

    /// Returns what the bot does from the start of one of its recordings until it may start anew.
    fn walk(&self, mut index: usize, decks: &mut [Deck], dice: &mut Dice) -> Vec<Step> {
        let mut steps = Vec::new();
        let mut time = 0.0;
        loop {
            time += self.play(index, &mut steps, &mut decks[index], dice);
            index = self.next(index, dice);
            let is_round = !self.in_order || index == 0;
            if time > 0.0 && time >= self.shortest && is_round {
                return steps;
            }
        }
    }

    /// Adds what the bot does with one recording until it changes to another one, or some steps in a row if it has
    /// no other. Returns how long that lasts.
    fn play(&self, index: usize, steps: &mut Vec<Step>, deck: &mut Deck, dice: &mut Dice) -> f64 {
        let (pattern, recording) = self.all[index];
        let is_cut = self.all.len() > 1;
        let time = if is_cut {
            draw(self.time_of(pattern), dice)
        } else {
            f64::MIN_POSITIVE
        };
        let mut played = 0.0;
        while played < time {
            for step in recording.from_place(deck.deal(dice)) {
                let left = if is_cut { time - played } else { step.time };
                if left > 0.0 {
                    let time = step.time.min(left);
                    steps.push(Step { time, ..*step });
                    played += time;
                }
            }
        }
        played
    }

    /// Returns the pattern after another one.
    fn next(&self, index: usize, dice: &mut Dice) -> usize {
        if self.in_order {
            return (index + 1) % self.all.len();
        }
        let weights = self.all.iter().map(|(pattern, _)| pattern.weight);
        let mut left = dice.roll() * weights.clone().sum::<f64>();
        let mut weights = weights.into_iter();
        let found = weights.position(|weight| {
            left -= weight;
            left < 0.0
        });
        found.unwrap_or(self.all.len() - 1)
    }
}
