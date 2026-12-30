//! Saves a stretch of the movement of a bot for a game (docs/app.md).

#[cfg(test)]
mod tests;

use crate::DESK;
use crate::{Old, Plan, place, wish};
use contracts::Part;
use contracts::draft::Change;
use contracts::scene::{Press, Scene, Wish};
use contracts::take::{Moves, Take};
use contracts::trainer::{Trainer, is_allowed};
use geometry::space::{Point, off_line, thin};
use serde::Serialize;
use simulation::SIMULATION;

/// How many numbers a track has for each moment.
const PARTS: usize = 6;

/// Reason for a stretch in which the bot stays where it is.
const STILL: &str = "this bot does not move here, so there is no path";

/// Reason for a stretch without a bot.
const GONE: &str = "this bot is not there in this stretch";

/// Reason for a stretch without keys.
const KEYLESS: &str = "this bot presses no keys here, so only its places can be saved";

/// A path for a bot.
#[derive(Debug, Serialize)]
pub struct Course {
    /// The change that lets the bot follow it.
    pub change: Change,
    /// How far in centimetres the bot of the copy is beside it at most.
    pub beside: f64,
    /// What is different about the stretch, because the bot is not always there.
    pub parts: Vec<String>,
    /// Whether the map is in an old format, so that it has to be updated first.
    pub is_old: bool,
}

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
    /// The real second at which it ends.
    end: f64,
    /// How many different ones are wanted.
    count: usize,
    /// How the scenario is played, at least until the end of the stretch.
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
    /// What is different about the stretch, because the bot is not always there.
    limits: Vec<String>,
}

/// What somebody would get.
#[derive(Debug, Serialize)]
pub struct Preview {
    /// The names of the files.
    files: Vec<String>,
    /// What is different about the stretch, and what the files cannot hold.
    losses: Vec<String>,
}

impl Stretch {
    /// Reads which movement somebody wants, by the numbers that the page sent.
    pub fn read(number: impl Fn(&str) -> Option<f64>) -> Result<Self, String> {
        let start = number("from").unwrap_or_default().max(0.0);
        let end = number("to").map(|end| end.min(DESK.general.times[1]));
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
            end,
            count: number("count")
                .unwrap_or(1.0)
                .clamp(1.0, DESK.movement.most) as usize,
            wish: Wish {
                time: end,
                ..wish(&number)
            },
        })
    }

    /// Returns the part of the stretch in which the bot is there: from the moment in which it appears until it dies or is moved somewhere else. A single moment is
    /// no movement.
    fn fitted(&self, scene: &Scene) -> Option<Self> {
        let moments = self.moments(scene)?;
        let late = moments.iter().position(|[kind, ..]| *kind >= 0.0)?;
        let mut steps = moments[late..].windows(2);
        let left = steps.position(|pair| !goes_on(&pair[0], &pair[1]));
        let count = left.unwrap_or(moments.len() - late);
        let all = scene.tracks[self.slot].as_chunks::<PARTS>().0.len();
        let first = all - moments.len() + late;
        let time = |moment: f64| moment * self.wish.time / all as f64;
        (count > 1).then(|| Self {
            start: if late > 0 {
                time(first as f64 + 0.5)
            } else {
                self.start
            },
            end: left.map_or(self.end, |left| time((first + left) as f64)),
            ..*self
        })
    }

    /// Says what is different from the stretch that somebody wanted.
    fn limits(&self, wanted: &Self) -> Vec<String> {
        let late = (self.start != wanted.start).then(|| {
            format!(
                "the bot only appears after {:.1} s, so the movement begins there",
                self.start
            )
        });
        let short = (self.end != wanted.end).then(|| {
            format!(
                "the bot dies or is somewhere else after {:.1} s, so the movement ends there",
                self.end
            )
        });
        late.into_iter().chain(short).collect()
    }

    /// Returns what the bot did during the stretch, if it was there all the time and pressed keys if they are wanted.
    fn cut(&self, scene: &Scene) -> Result<Moves, &'static str> {
        let points = self.points(scene).ok_or(GONE)?;
        if self.has_places {
            let length = scene.frame * SIMULATION.scene.every as f64;
            return Ok(Moves::places(&points, length, self.turns_back));
        }
        let presses = self.presses(scene).ok_or(KEYLESS)?;
        Ok(Moves::keys(&presses, scene.frame))
    }

    /// Returns the part of a list with something for each moment or frame that is within the stretch.
    fn part<'a, T>(&self, all: &'a [T]) -> &'a [T] {
        let at = |time: f64| all.len() as f64 * time / self.wish.time;
        let last = (at(self.end).ceil() as usize).min(all.len());
        all.get(at(self.start) as usize..last).unwrap_or_default()
    }

    /// Returns the numbers of the track of the bot for each moment of the stretch.
    fn moments<'a>(&self, scene: &'a Scene) -> Option<&'a [[f32; PARTS]]> {
        let (moments, _) = scene.tracks.get(self.slot)?.as_chunks::<PARTS>();
        Some(self.part(moments))
    }

    /// Returns the change that lets the bot repeat the stretch as a path with its mean speed.
    fn path(&self, scene: &Scene) -> Result<Change, &'static str> {
        let mut points = self.points(scene).ok_or(GONE)?;
        let [kind, ..] = self.moments(scene).ok_or(GONE)?[0];
        let time = (points.len() - 1) as f64 * scene.frame * SIMULATION.scene.every as f64;
        let speed = way(&points) / time;
        if speed.is_nan() || speed < DESK.movement.slowest {
            return Err(STILL);
        }
        if self.turns_back {
            points.extend_from_within(1..points.len() - 1);
            let turn = points.len() / 2 + 1;
            points[turn..].reverse();
        }
        let mut turns = thin(&points, DESK.movement.beside);
        if let [one, other] = turns[..] {
            turns.insert(1, (one + other) * 0.5);
        }
        Ok(Change::Path {
            bot: scene.bots[kind as usize].name.clone(),
            points: turns
                .into_iter()
                .map(|turn| turn.axes().map(rounded))
                .collect(),
            speed: rounded(speed),
        })
    }

    /// Returns where the bot was, if it was the same one all the time.
    fn points(&self, scene: &Scene) -> Option<Vec<Point>> {
        let moments = self.moments(scene)?;
        let [kind, ..] = moments.first()?;
        let mut steps = moments.windows(2);
        let is_there = *kind >= 0.0 && steps.all(|pair| goes_on(&pair[0], &pair[1]));
        is_there.then(|| moments.iter().map(place_of).collect())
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
        let [start, end] = [self.start, self.end].map(|time| (time * 10.0).round() / 10.0);
        let name = format!("{} {start}-{end} s bot {}", scenario.trim(), self.slot + 1);
        let letters = name.chars();
        letters
            .map(|letter| if is_allowed(letter) { letter } else { '_' })
            .collect()
    }
}

/// Returns where a bot is at a moment.
fn place_of([_, x, y, z, ..]: &[f32; PARTS]) -> Point {
    Point::from([x, y, z].map(|part| f64::from(*part)))
}

/// Tells whether the same bot is there at the next moment, without a jump to another place.
fn goes_on(now: &[f32; PARTS], next: &[f32; PARTS]) -> bool {
    now[0] == next[0] && (place_of(next) - place_of(now)).length() <= DESK.movement.jump
}

impl Old<'_> {
    /// Saves the movement of a bot in the scenario, in a copy of it, or in the conversion of either.
    pub fn movement(&self, plan: Option<&Plan>, stretch: &Stretch) -> Result<Movement, String> {
        let (takes, limits) = match self.version(plan, stretch.is_new)? {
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
            limits,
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

    /// Returns the change of the scenario, or of a copy of it, that lets a bot repeat a stretch of its way, and how well it
    /// does.
    pub fn path(&self, plan: Option<&Plan>, stretch: &Stretch) -> Result<Course, String> {
        let find = |old: &Old| -> Result<(Change, Vec<String>), String> {
            let scene = old.watch(stretch.wish)?;
            let fitted = stretch.fitted(&scene).ok_or(GONE)?;
            Ok((fitted.path(&scene)?, fitted.limits(stretch)))
        };
        let (change, parts) = match self.version(plan, false)? {
            Some(fresh) => fresh.with(self, find)?,
            None => find(self)?,
        };
        let mut plan = Plan {
            name: "Path".to_owned(),
            changes: plan.map_or_else(Vec::new, |plan| plan.changes.clone()),
        };
        let is_old = self.copy(&plan)?.1.is_old;
        plan.changes.extend(is_old.then_some(Change::Update));
        plan.changes.push(change.clone());
        let (copy, _) = self.copy(&plan)?;
        let beside = copy.with(self, |copy| strays(copy, &change, stretch.wish.seed))?;
        Ok(Course {
            change,
            beside,
            parts,
            is_old,
        })
    }

    /// Plays it with one seed after the other until there are as many different movements as somebody wants. The first
    /// one has to be there, because it is the one that somebody saw. It decides from when and until when the others count too, and also returns what
    /// is different about that.
    fn takes(&self, wanted: &Stretch) -> Result<(Vec<Take>, Vec<String>), String> {
        let seen = self.watch(wanted.wish)?;
        let stretch = &wanted.fitted(&seen).ok_or(GONE)?;
        let mut all = vec![stretch.cut(&seen)?];
        for seed in (stretch.wish.seed..)
            .take(stretch.count * DESK.movement.tries)
            .skip(1)
        {
            if all.len() == stretch.count {
                break;
            }
            let scene = self.watch(Wish {
                seed,
                ..stretch.wish
            })?;
            all.extend(
                stretch
                    .cut(&scene)
                    .ok()
                    .filter(|moves| !all.contains(moves)),
            );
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
        Ok((takes.collect(), stretch.limits(wanted)))
    }
}

impl Movement {
    /// Returns what somebody would get.
    pub fn preview(&self) -> Preview {
        Preview {
            files: self.parts.iter().map(Part::file_name).collect(),
            losses: self
                .limits
                .iter()
                .cloned()
                .chain(self.losses.iter().map(|&loss| loss.to_owned()))
                .collect(),
        }
    }

    /// Returns where its files belong, seen from the `steamapps` folder of a Steam library, and what is in them.
    pub fn places(self) -> Result<Vec<(String, Vec<u8>)>, String> {
        let parts = self.parts.into_iter();
        parts.map(|part| place(self.game, part)).collect()
    }
}

/// Returns how far in centimetres the bot of a path is beside it at most, in the first round.
fn strays(copy: &Old, change: &Change, seed: u64) -> Result<f64, String> {
    let Change::Path { bot, points, speed } = change else {
        return Ok(0.0);
    };
    let mut corners: Vec<_> = points.iter().copied().map(Point::from).collect();
    corners.extend_from_within(..1);
    let time = (way(&corners) / speed).clamp(DESK.general.times[0], DESK.general.times[1]);
    let life = Some(time);
    let scene = copy.watch(Wish {
        time,
        life,
        seed,
        frames: None,
        is_plain: false,
        is_uneven: false,
    })?;
    let is_own = |kind: f32| {
        scene
            .bots
            .get(kind as usize)
            .is_some_and(|it| it.name == *bot)
    };
    let moments = scene
        .tracks
        .iter()
        .flat_map(|track| track.as_chunks::<PARTS>().0);
    let own = moments.filter(|[kind, ..]| *kind >= 0.0 && is_own(*kind));
    let places = own.map(|&[_, x, y, z, ..]| Point::from([x, y, z].map(f64::from)));
    let distances = places.map(|place| beside(place, &corners));
    distances.reduce(f64::max).ok_or_else(|| GONE.to_owned())
}

/// Returns how far a place is from a way along points.
fn beside(place: Point, points: &[Point]) -> f64 {
    let steps = points.windows(2);
    let distances = steps.map(|ends| off_line(place, ends[0], ends[1]));
    distances.fold(f64::INFINITY, f64::min)
}

/// Returns the length of a way along points.
fn way(points: &[Point]) -> f64 {
    let steps = points.windows(2);
    steps.map(|pair| (pair[1] - pair[0]).length()).sum()
}

/// Returns a length in whole tenths of a millimetre, so that a change stays short.
fn rounded(length: f64) -> f64 {
    (length * 100.0).round() / 100.0
}
