//! What the app does with a scenario: converts it, changes a copy of it, and plays both versions (docs/web.md).
//!
//! The app on a computer and the one in a browser share this. They only differ in where files come from, and
//! where new ones go.

mod movement;
pub mod numbers;

pub use numbers::DESK;

pub use movement::{Course, Movement, Preview, Stretch};

use contracts::choices::{self, Choices};
use contracts::draft::{Change, Order, Sheet};
use contracts::report::{Note, Report};
use contracts::run::Talk;
use contracts::scene::{Scene, Show, Traits, Wish};
use contracts::trainer::{FileName, FindFile, Trainer};
use contracts::{NewScenario, Options, Part};
use convert::{Conversion, Played, TRAINERS};
use serde::{Deserialize, Serialize};
use simulation::session::finish;
use simulation::traits::traits;

/// Finds a file of a game that a new scenario names, but that is not one of its own.
pub type FindInstalled<'a> = &'a dyn Fn(&'static dyn Trainer, &FileName) -> Option<Vec<u8>>;

/// A scenario whose files are somewhere else.
pub struct Old<'a> {
    /// Its game.
    pub game: &'static dyn Trainer,
    /// Its name.
    pub name: &'a str,
    /// The content of its file.
    pub content: &'a [u8],
    /// Finds the other files that it names.
    pub find: FindFile<'a>,
    /// Finds the files that its copies and conversions name.
    pub installed: FindInstalled<'a>,
    /// What somebody has chosen for its conversion.
    pub choices: Choices,
}

/// A scenario that is only in memory.
pub struct Fresh {
    /// Its game.
    pub game: &'static dyn Trainer,
    /// Its name.
    pub name: String,
    /// Its files.
    pub files: NewScenario,
}

/// A conversion that is only in memory.
pub struct Converted {
    /// The new scenario.
    pub fresh: Fresh,
    /// What was lost.
    pub report: Report,
}

/// A scenario, and its conversion if somebody wants one.
#[derive(Serialize)]
pub struct Pair {
    /// The names of both games, also without a conversion.
    pub games: [&'static str; 2],
    /// The name of each version.
    pub names: Vec<String>,
    /// Each version, after it has been played.
    pub scenes: Vec<Scene>,
    /// How something works in the conversion that works in another way in its game.
    pub notes: Vec<Note>,
    /// What the conversion multiplies all points by, if it does.
    pub factor: Option<f64>,
    /// What the conversion lost.
    pub report: String,
    /// What somebody can choose for the conversion.
    pub offers: Vec<Offer>,
}

/// A choice that makes a difference for a conversion (docs/porting-followup.md, C-123).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Offer {
    /// Its short name.
    pub key: &'static str,
    /// Whether its first way is chosen.
    pub is_on: bool,
    /// Whether that way is the one that is recommended.
    pub is_recommended: bool,
}

impl Offer {
    /// Says how somebody has chosen.
    fn new(choice: choices::Choice, choices: Choices) -> Self {
        Self {
            key: choice.key(),
            is_on: choices.has(choice),
            is_recommended: choice.is_recommended(),
        }
    }
}

/// What somebody wants of a copy.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    /// The name of the copy.
    pub name: String,
    /// Its changes in their order.
    pub changes: Vec<Change>,
}

/// A changed copy, and its conversion if somebody wants one.
#[derive(Serialize)]
pub struct Built {
    /// Each version, after it has been played.
    #[serde(flatten)]
    pub pair: Pair,
    /// What somebody can change about the copy.
    pub sheet: Sheet,
}

/// Which version somebody plays.
pub struct Choice {
    /// The changes, if it is a copy or the conversion of one.
    pub plan: Option<Plan>,
    /// Whether it is the conversion.
    pub is_new: bool,
    /// The number from which all chance comes.
    pub seed: u64,
}

impl Plan {
    /// Reads what the page sent.
    pub fn read(content: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(content).map_err(|error| error.to_string())
    }

    /// Reads what the page sent, or nothing if it is not about a copy.
    pub fn read_any(content: &[u8]) -> Result<Option<Self>, String> {
        let is_copy = !content.is_empty();
        is_copy.then(|| Self::read(content)).transpose()
    }
}

impl Choice {
    /// Reads what the page sent, with its numbers and its content.
    pub fn read(number: impl Fn(&str) -> Option<f64>, content: &[u8]) -> Result<Self, String> {
        Ok(Self {
            plan: Plan::read_any(content)?,
            is_new: number("side") == Some(1.0),
            seed: seed(&number),
        })
    }

    /// Tells whether it is the scenario as it is.
    pub fn is_original(&self) -> bool {
        self.plan.is_none() && !self.is_new
    }
}

impl Old<'_> {
    /// Returns the game for which it is converted.
    fn target(&self) -> Result<&'static dyn Trainer, String> {
        let mut games = TRAINERS.iter().copied();
        let target = games.find(|game| game.extension() != self.game.extension());
        target.ok_or_else(|| "there is no other game".to_owned())
    }

    /// Converts it for the other game.
    pub fn convert(&self) -> Result<Converted, String> {
        let source = self.game;
        let target = self.target()?;
        let describe = |error: Box<dyn std::error::Error>| error.to_string();
        let name = format!(
            "{}2{} {}",
            source.short_name(),
            target.short_name(),
            self.name.trim()
        );
        let options = Options {
            choices: self.choices,
            ..Options::default()
        };
        let played = Played {
            game: source,
            file: self.content,
            name: self.name,
            find_file: self.find,
        };
        let conversion = Conversion::read(played, target, &name, options).map_err(describe)?;
        let (files, mut report) = conversion.write().map_err(describe)?;
        if conversion.can_record() {
            report.offer(choices::Choice::Recordings);
        }
        let fresh = Fresh {
            game: target,
            name,
            files,
        };
        Ok(Converted { fresh, report })
    }

    /// Makes a copy, and says what else somebody can change about it.
    pub fn copy(&self, plan: &Plan) -> Result<(Fresh, Sheet), String> {
        let name = plan.name.trim();
        let is_short = name.chars().count() <= DESK.general.longest;
        if !is_short || FileName::new(name, self.game.extension()).is_none() {
            return Err("a file cannot have this name".to_owned());
        }
        if name.eq_ignore_ascii_case(self.name.trim()) {
            return Err("the copy needs another name than the original".to_owned());
        }
        let order = Order {
            name,
            changes: &plan.changes,
        };
        let draft = self.game.edit(self.content, self.name, self.find, order);
        let draft = draft.map_err(|error| error.to_string())?;
        let fresh = Fresh {
            game: self.game,
            name: name.to_owned(),
            files: draft.files,
        };
        Ok((fresh, draft.sheet))
    }

    /// Plays it, and its conversion too if somebody wants one.
    pub fn pair(&self, wish: Wish, converts: bool) -> Result<Pair, String> {
        let mut pair = Pair {
            games: [self.game.name(), self.target()?.name()],
            names: vec![self.name.to_owned()],
            scenes: vec![self.watch(wish)?],
            notes: Vec::new(),
            factor: None,
            report: String::new(),
            offers: Vec::new(),
        };
        if converts {
            self.add_conversion(&mut pair, wish)?;
        }
        Ok(pair)
    }

    /// Converts it, and adds the conversion after it has been played.
    fn add_conversion(&self, pair: &mut Pair, wish: Wish) -> Result<(), String> {
        let new = self.convert()?;
        let scene = new.fresh.with(self, |fresh| fresh.watch(wish))?;
        pair.scenes.push(scene);
        pair.names.push(new.fresh.name);
        let mut report = new.report;
        pair.notes = std::mem::take(&mut report.notes);
        pair.factor = report.factor;
        pair.report = report.to_string();
        let offers = report.offers.iter();
        pair.offers = offers
            .map(|choice| Offer::new(*choice, self.choices))
            .collect();
        Ok(())
    }

    /// Makes a copy and plays it, and its conversion too if somebody wants one.
    pub fn build(&self, plan: &Plan, wish: Wish, converts: bool) -> Result<Built, String> {
        let (copy, sheet) = self.copy(plan)?;
        let pair = copy.with(self, |copy| copy.pair(wish, converts))?;
        Ok(Built { pair, sheet })
    }

    /// Makes a copy, and says what it looks like if somebody sees a target in it.
    pub fn copy_traits(&self, plan: &Plan) -> Result<Option<Traits>, String> {
        let (copy, _) = self.copy(plan)?;
        copy.with(self, |copy| copy.traits())
    }

    /// Makes a copy, and its conversion too if somebody wants both.
    pub fn save(&self, plan: &Plan, wants_both: bool) -> Result<Vec<Fresh>, String> {
        let (copy, _) = self.copy(plan)?;
        let new = wants_both.then(|| copy.with(self, |copy| copy.convert()));
        let new = new.transpose()?.map(|converted| converted.fresh);
        Ok([Some(copy), new].into_iter().flatten().collect())
    }

    /// Makes a copy with some changes, or the conversion of it or of the scenario. The scenario itself needs nothing.
    fn version(&self, plan: Option<&Plan>, is_new: bool) -> Result<Option<Fresh>, String> {
        let copy = plan.map(|plan| self.copy(plan));
        let copy = copy.transpose()?.map(|(copy, _)| copy);
        Ok(match (copy, is_new) {
            (Some(copy), true) => Some(copy.with(self, |copy| copy.convert())?.fresh),
            (None, true) => Some(self.convert()?.fresh),
            (copy, false) => copy,
        })
    }

    /// Lets somebody play a version of it until that is over.
    pub async fn play<'a>(&'a self, choice: Choice, talk: &'a mut Talk<'a>) -> Result<(), String> {
        let fresh = self.version(choice.plan.as_ref(), choice.is_new)?;
        let seed = choice.seed;
        let show = Show::Play { seed, talk };
        let Some(fresh) = fresh else {
            return self.show(show).await.map(drop);
        };
        let find = |wanted: &FileName| fresh.find(self.installed, wanted);
        fresh.old(&find, self).show(show).await.map(drop)
    }

    /// Says what it looks like to the player, if somebody sees a target (docs/app.md, "Similar").
    pub fn traits(&self) -> Result<Option<Traits>, String> {
        let look = |life| {
            self.watch(Wish {
                time: DESK.general.look,
                life,
                seed: DESK.general.same,
                frames: None,
                is_plain: false,
                is_uneven: false,
            })
        };
        let scene = look(None)?;
        let is_click = scene.score.as_ref().is_some_and(|it| it.style.is_click());
        let alive = traits(&scene);
        let others = match alive {
            Some(alive) if is_click => {
                traits(&look(Some(DESK.general.clicked))?).map(|others| Traits {
                    speed: alive.speed,
                    turns: alive.turns,
                    ..others
                })
            }
            _ => None,
        };
        Ok(others.or(alive))
    }

    /// Returns its tags for a search.
    pub fn tags(&self) -> Vec<String> {
        self.game.tags(self.content)
    }

    /// Plays it for somebody who watches.
    fn watch(&self, wish: Wish) -> Result<Scene, String> {
        let scene = finish(self.show(Show::Watch(wish)));
        scene.ok_or("nobody plays this")?
    }

    /// Plays it by the rules of its game.
    async fn show<'a>(&'a self, show: Show<'a>) -> Result<Scene, String> {
        let playing = self.game.play(self.content, self.name, self.find, show);
        playing.await.map_err(|error| error.to_string())
    }
}

impl Fresh {
    /// Finds a file among its own ones, or else elsewhere.
    fn find(&self, installed: FindInstalled, wanted: &FileName) -> Option<Vec<u8>> {
        let name = wanted.to_string();
        let mut parts = self.files.parts.iter();
        let own = parts.find(|part| part.file_name().eq_ignore_ascii_case(&name));
        own.map(|part| part.content.clone())
            .or_else(|| installed(self.game, wanted))
    }

    /// Returns it like the one from which it was made.
    fn old<'a>(&'a self, find: FindFile<'a>, origin: &Old<'a>) -> Old<'a> {
        Old {
            game: self.game,
            name: &self.name,
            content: &self.files.content,
            find,
            ..*origin
        }
    }

    /// Does something with it like with the one from which it was made.
    fn with<T>(&self, origin: &Old, work: impl FnOnce(&Old) -> T) -> T {
        let find = |wanted: &FileName| self.find(origin.installed, wanted);
        work(&self.old(&find, origin))
    }

    /// Returns where its files belong, seen from the `steamapps` folder of a Steam library, and what is in them. The
    /// first one is the scenario itself.
    pub fn places(self) -> Result<Vec<(String, Vec<u8>)>, String> {
        let Self { game, name, files } = self;
        let folder = game.scenario_folders().first().copied().unwrap_or_default();
        let scenario = format!("{folder}/{name}.{}", game.extension());
        let parts = files.parts.into_iter().map(|part| place(game, part));
        std::iter::once(Ok((scenario, files.content)))
            .chain(parts)
            .collect()
    }
}

/// Returns where a file of a game belongs, seen from the `steamapps` folder of a Steam library, and what is in it.
fn place(game: &dyn Trainer, part: Part) -> Result<(String, Vec<u8>), String> {
    let root = game.installed_folder().unwrap_or_default();
    let folder = game.folder_of(part.extension);
    let folder = folder.ok_or_else(|| format!("no folder is known for {}", part.extension))?;
    let path = format!("{root}/{folder}/{}", part.file_name());
    Ok((path, part.content))
}

/// Returns how a scenario should be played for somebody who watches, by the numbers that the page sent.
pub fn wish(number: impl Fn(&str) -> Option<f64>) -> Wish {
    let time = number("time").unwrap_or(DESK.general.times[1] / 2.0);
    let life = number("life").filter(|life| *life > 0.0);
    Wish {
        time: time.clamp(DESK.general.times[0], DESK.general.times[1]),
        life: life.map(|life| life.max(DESK.general.shortest_life)),
        seed: seed(number),
        frames: None,
        is_plain: false,
        is_uneven: true,
    }
}

/// Tells whether somebody wants a conversion too, by the numbers that the page sent.
pub fn converts(number: impl Fn(&str) -> Option<f64>) -> bool {
    number("convert") != Some(0.0)
}

/// Returns the number from which all chance comes.
fn seed(number: impl Fn(&str) -> Option<f64>) -> u64 {
    number("seed").map_or(1, |seed| seed.max(0.0) as u64)
}
