//! Saves a stretch of the movement of a bot for a game (docs/app.md).

#[cfg(test)]
mod tests;

use crate::{Old, Plan, TIMES, place, wish};
use contracts::Part;
use contracts::scene::{Press, Scene, Wish};
use contracts::take::{Moves, Take};
use contracts::trainer::{Trainer, is_allowed};
use geometry::space::Point;
use serde::Serialize;
use simulation::scene::EVERY;

/// How many runs are played for each movement that is wanted, because some have no new one.
const TRIES: usize = 4;

/// Most movements that are saved together, so that no request runs for hours.
const MOST: f64 = 1000.0;

/// How many numbers a track has for each moment.
const PARTS: usize = 6;

/// A way in centimetres from one moment to the next that is a jump to another place.
const JUMP: f64 = 400.0;

/// Reason for a stretch without a bot.
const GONE: &str = "this bot is not there for the whole stretch";

/// Reason for a stretch without keys.
const KEYLESS: &str = "this bot presses no keys here, so only its places can be saved";

/// Which movement somebody saves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stretch {
    /// Whether the bot is one of the conversion.
    is_new: bool,
    /// Whether the files are for the game of the conversion.
    for_new: bool,
    /// The number of the bot among those that are there at the same time.
    slot: usize,
    /// Whether the places are saved instead of the keys.
    has_places: bool,
    /// Whether the bot goes back the same way after its places, and not straight to the start.
    turns_back: bool,
    /// The real second at which it begins.
    start: f64,
    /// How many different ones are wanted.
    count: usize,
    /// How the scenario is played, until the end of the stretch.
    wish: Wish,
}

/// Files with movement that are only in memory.
pub struct Movement {
    /// The game that they are for.
    pub game: &'static dyn Trainer,
    /// The files.
    parts: Vec<Part>,
    /// What they cannot hold.
    losses: Vec<&'static str>,
}

/// What somebody would get.
#[derive(Debug, Serialize)]
pub struct Preview {
    /// The names of the files.
    files: Vec<String>,
    /// What they cannot hold.
    losses: Vec<&'static str>,
}

impl Stretch {
    /// Reads which movement somebody wants, by the numbers that the page sent.
    pub fn read(number: impl Fn(&str) -> Option<f64>) -> Result<Self, String> {
        let start = number("from").unwrap_or_default().max(0.0);
        let end = number("to").map(|end| end.min(TIMES[1]));
        let end = end.filter(|end| *end > start);
        let end = end.ok_or("the stretch has no length")?;
        let is_on = |key| number(key) == Some(1.0);
        Ok(Self {
            is_new: is_on("side"),
            for_new: is_on("game"),
            has_places: is_on("places"),
            turns_back: is_on("back"),
            slot: number("slot").unwrap_or_default().max(0.0) as usize,
            start,
            count: number("count").unwrap_or(1.0).clamp(1.0, MOST) as usize,
            wish: Wish {
                time: end,
                ..wish(&number)
            },
        })
    }

    /// Returns what the bot did during the stretch, if it was there all the time and pressed keys if they are wanted.
    fn cut(&self, scene: &Scene) -> Result<Moves, &'static str> {
        let points = self.points(scene).ok_or(GONE)?;
        if self.has_places {
            let length = scene.frame * EVERY as f64;
            return Ok(Moves::places(&points, length, self.turns_back));
        }
        let presses = self.presses(scene).ok_or(KEYLESS)?;
        Ok(Moves::keys(&presses, scene.frame))
    }

    /// Returns the part of a list with something for each moment or frame that is within the stretch.
    fn part<'a, T>(&self, all: &'a [T]) -> &'a [T] {
        let first = (all.len() as f64 * self.start / self.wish.time) as usize;
        all.get(first..).unwrap_or_default()
    }

    /// Returns where the bot was, if it was the same one all the time.
    fn points(&self, scene: &Scene) -> Option<Vec<Point>> {
        let (moments, _) = scene.tracks.get(self.slot)?.as_chunks::<PARTS>();
        let moments = self.part(moments);
        let [kind, ..] = moments.first()?;
        let is_same = *kind >= 0.0 && moments.iter().all(|moment| moment[0] == *kind);
        let points = moments.iter().map(|[_, x, y, z, ..]| {
            let [x, y, z] = [x, y, z].map(|part| f64::from(*part));
            Point::new(x, y, z)
        });
        let points: Vec<_> = points.collect();
        let mut steps = points.windows(2);
        (is_same && steps.all(|pair| (pair[1] - pair[0]).length() <= JUMP)).then_some(points)
    }

    /// Returns what the bot pressed, if it always had keys and used them.
    fn presses(&self, scene: &Scene) -> Option<Vec<Press>> {
        let keys = self.part(scene.keys.get(self.slot)?).iter().copied();
        let presses = keys.collect::<Option<Vec<_>>>()?;
        let is_used = presses.iter().any(|press| *press != Press::default());
        is_used.then_some(presses)
    }

    /// Returns the name for the files of a scenario.
    fn name(&self, scenario: &str) -> String {
        let [start, end] = [self.start, self.wish.time].map(|time| (time * 10.0).round() / 10.0);
        let name = format!("{} {start}-{end} s bot {}", scenario.trim(), self.slot + 1);
        let letters = name.chars();
        letters
            .map(|letter| if is_allowed(letter) { letter } else { '_' })
            .collect()
    }
}

impl Old<'_> {
    /// Saves the movement of a bot in the scenario, in a copy of it, or in the conversion of either.
    pub fn movement(&self, plan: Option<&Plan>, stretch: &Stretch) -> Result<Movement, String> {
        let takes = match self.version(plan, stretch.is_new)? {
            Some(fresh) => fresh.with(self, |new| new.takes(stretch))?,
            None => self.takes(stretch)?,
        };
        let game = if stretch.for_new {
            self.target()?
        } else {
            self.game
        };
        let mut movement = Movement {
            game,
            parts: Vec::new(),
            losses: Vec::new(),
        };
        for take in &takes {
            let saved = game.save(take).map_err(|error| error.to_string())?;
            movement.parts.extend(saved.parts);
            movement.losses.extend(saved.losses);
        }
        movement.losses.sort_unstable();
        movement.losses.dedup();
        Ok(movement)
    }

    /// Plays it with one seed after the other until there are as many different movements as somebody wants. The first
    /// one has to be there, because it is the one that somebody saw.
    fn takes(&self, stretch: &Stretch) -> Result<Vec<Take>, String> {
        let mut all: Vec<Moves> = Vec::new();
        for seed in (stretch.wish.seed..).take(stretch.count * TRIES) {
            let scene = self.watch(Wish {
                seed,
                ..stretch.wish
            })?;
            match stretch.cut(&scene) {
                Err(reason) if all.is_empty() => return Err(reason.to_owned()),
                Ok(moves) if !all.contains(&moves) => all.push(moves),
                _ => {}
            }
            if all.len() == stretch.count {
                break;
            }
        }
        let name = stretch.name(self.name);
        let is_single = all.len() == 1;
        let takes = all.into_iter().zip(1..).map(|(moves, number)| Take {
            name: if is_single {
                name.clone()
            } else {
                format!("{name} {number}")
            },
            moves,
        });
        Ok(takes.collect())
    }
}

impl Movement {
    /// Returns what somebody would get.
    pub fn preview(&self) -> Preview {
        Preview {
            files: self.parts.iter().map(Part::file_name).collect(),
            losses: self.losses.clone(),
        }
    }

    /// Returns where its files belong, seen from the `steamapps` folder of a Steam library, and what is in them.
    pub fn places(self) -> Result<Vec<(String, Vec<u8>)>, String> {
        let parts = self.parts.into_iter();
        parts.map(|part| place(self.game, part)).collect()
    }
}
