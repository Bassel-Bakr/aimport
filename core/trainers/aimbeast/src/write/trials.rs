//! Plays new bots by the rules of the game before their settings are chosen (docs/porting-followup.md, C-084).
//!
//! A trial writes the files of one bot with some settings, reads them like the game does, and plays that bot in its new map. So nothing in
//! it is simpler than when the new scenario is shown. The rest of the scenario is the same in all trials, so it is only written once.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, OnceLock};

use crate::common::trials::Trial;
use crate::distance::search::Far;
use crate::distance::write::NewDistance;
use crate::file::files::{Files, Purpose, parse};
use crate::file::format::SaveObject;
use crate::file::parts::Parts;
use crate::file::schema::{BOT, CHARACTER, SCENARIO, WEAPON};
use crate::play::{manner, owns_of};
use crate::read;
use crate::wall::looking::Looking;
use crate::wall::search::Way;
use crate::wall::write::Turns;
use crate::write::bots::Fixtures;
use crate::write::files;
use contracts::report::Report;
use contracts::scenario::map::Map;
use contracts::scenario::profiles::{Bot, Pattern};
use contracts::scenario::{BotKind, Scenario, Sourced};
use contracts::trainer::FileName;
use contracts::{Effort, Part};
use physics::distances::crossing::Sweep;
use physics::obstacles::Obstacles;
use physics::pushing::Pushers;
use physics::walls::Room;
use simulation::judge::{Judge, Place};
use simulation::zones::actor::Manners;
use std::error::Error;

/// A bot whose settings are to be chosen.
pub(crate) struct Candidate {
    /// Name of the bot in the source.
    pub name: String,
    /// The bot in the source.
    pub bot: Sourced<Bot>,
    /// What it gets with all settings.
    pub fixtures: Fixtures,
    /// How it turns around at walls if nothing better is found.
    pub turns: Turns,
    /// The distance that it keeps if nothing better is found, if it keeps one.
    pub distance: Option<NewDistance>,
    /// Number of the movement profile that it uses most.
    pub main: usize,
    /// Its new map, once somebody has needed that.
    pub place: OnceLock<Arc<Place>>,
}

impl Candidate {
    /// Writes its files with some settings. The first one is the bot itself.
    pub fn write(&self, turns: Turns, sweep: Option<Sweep>) -> Result<Vec<Part>, Box<dyn Error>> {
        let distance = self.distance.as_ref().map(|distance| match sweep {
            Some(sweep) => distance.fixed(sweep),
            None => distance.usual(),
        });
        let mut parts = Parts::new("");
        let moves = (turns, distance.map(Arc::new));
        let mut unused = Report::default();
        let fixtures = self.fixtures.clone();
        fixtures.write((&self.name, &self.bot), moves, &mut parts, &mut unused)?;
        let mut files = parts.into_files();
        files.sort_by_key(|file| file.extension != BOT.extension);
        Ok(files)
    }
}

/// A new scenario without the bot that is tried.
struct Stage {
    /// Its settings.
    settings: SaveObject,
    /// The files of its player.
    player: Vec<Part>,
    /// The names of its bots in the source, each with that of its file.
    names: Vec<[String; 2]>,
    /// Its map as the game reads it.
    map: Map,
    /// What is solid in that.
    obstacles: Obstacles,
}

/// A scenario whose new bots can be tried.
#[derive(Clone)]
pub(crate) struct Trials {
    /// The scenario.
    scenario: Arc<Scenario>,
    /// How long searches may take that a trial needs itself.
    effort: Effort,
    /// A number for everything else in it that matters for how a bot moves, once somebody has needed that.
    stamp: Arc<OnceLock<u64>>,
    /// What all trials share, once one has needed that.
    stage: Arc<OnceLock<Option<Stage>>>,
}

impl Trials {
    /// Returns the trials for a scenario if they may take long. A bot with many choices needs up to a minute.
    pub fn new(scenario: &Scenario, effort: Effort) -> Option<Self> {
        (effort == Effort::Thorough).then(|| Self {
            scenario: Arc::new(scenario.clone()),
            effort,
            stamp: Arc::default(),
            stage: Arc::default(),
        })
    }

    /// Returns what the search for turns at walls needs to try a bot.
    pub fn turns(&self, candidate: &Arc<Candidate>) -> Option<Trial<Way, Vec<Vec<f64>>>> {
        let key = self.key(candidate)?;
        let (trials, candidate) = (self.clone(), Arc::clone(candidate));
        let play = move |way: Way| {
            let turns = Turns {
                settings: way.settings,
                ..candidate.turns.clone()
            };
            let moves = (turns, way.sweep);
            trials.play(&candidate, moves, way.number, |judge, manners| {
                judge.played(manners, way.runs)
            })
        };
        Some(Trial {
            key,
            play: Box::new(play),
        })
    }

    /// Returns what the search for a distance needs to try a bot.
    pub fn distance(&self, candidate: &Arc<Candidate>) -> Option<Trial<Far, Vec<Vec<f32>>>> {
        let key = self.key(candidate)?;
        let (trials, candidate) = (self.clone(), Arc::clone(candidate));
        let play = move |far: Far| {
            let moves = (candidate.turns.clone(), Some(far.sweep));
            trials.play(&candidate, moves, candidate.main, |judge, manners| {
                judge.played_far(manners, far.runs)
            })
        };
        Some(Trial {
            key,
            play: Box::new(play),
        })
    }

    /// Returns what all trials share.
    fn stage(&self) -> Option<&Stage> {
        self.stage.get_or_init(|| self.written()).as_ref()
    }

    /// Writes that. No file has the name of the scenario, so that equal bots in several scenarios are only tried once.
    fn written(&self) -> Option<Stage> {
        let mut unused = Report::default();
        let written = files(&self.scenario, (self.effort, true), "", &mut unused).ok()?;
        let settings = parse(&written.new.content, &SCENARIO).ok()?;
        let parts = written.new.parts;
        let read = read::read(&settings, "", &|it| found(parts.iter(), it), Purpose::Trial);
        let map = read.ok()?.0.geometry?.value;
        let is_player =
            |part: &Part| [CHARACTER.extension, WEAPON.extension].contains(&part.extension);
        Some(Stage {
            settings,
            names: written.names,
            obstacles: Obstacles::of(&map),
            map,
            player: parts.into_iter().filter(is_player).collect(),
        })
    }

    /// Returns a number for everything that a trial of a bot depends on besides the settings that are tried and its map in the source, which
    /// each search has in its own key.
    fn key(&self, candidate: &Candidate) -> Option<String> {
        let files = candidate.write(candidate.turns.clone(), None).ok()?;
        let mut hasher = DefaultHasher::new();
        self.stamp().hash(&mut hasher);
        for file in &files {
            (&file.name, file.extension, &file.content).hash(&mut hasher);
        }
        Some(format!("{:016x}", hasher.finish()))
    }

    /// Returns a number for the bodies of the scenario. They decide where its bots appear in the new map.
    fn stamp(&self) -> u64 {
        *self.stamp.get_or_init(|| {
            let player = self.scenario.player.as_ref();
            let player = player.map(|player| &player.value.character);
            let mut hasher = DefaultHasher::new();
            format!("{player:?} {:?}", self.scenario.bots.value.kinds).hash(&mut hasher);
            hasher.finish()
        })
    }

    /// Reads the files of a bot like the game does. Returns the scenario without its map, and the bot in it.
    fn read(&self, candidate: &Candidate, files: &[Part]) -> Option<(Scenario, BotKind)> {
        let stage = self.stage()?;
        let mut names = stage.names.iter();
        let [_, name] = names.find(|[name, _]| *name == candidate.name)?;
        let own = format!("{name}.{}", BOT.extension);
        let find = |wanted: &FileName| {
            if wanted.to_string().eq_ignore_ascii_case(&own) {
                return Some(files.first()?.content.clone());
            }
            found(files.iter().chain(&stage.player), wanted)
        };
        let (scenario, _) = read::read(&stage.settings, "", &find, Purpose::Trial).ok()?;
        let mut kinds = scenario.bots.value.kinds.iter();
        let kind = kinds.find(|kind| {
            let bot = kind.profile.as_ref();
            bot.is_some_and(|bot| bot.value.character.name.eq_ignore_ascii_case(name))
        });
        let kind = kind?.clone();
        Some((scenario, kind))
    }

    /// Writes a bot with a way to turn around and to keep its distance, and plays it with the movement profile with a number. A bot that has
    /// only one in the source may have another one before it, and then plays with both.
    fn play<T>(
        &self,
        candidate: &Candidate,
        (turns, distance): (Turns, Option<Sweep>),
        number: usize,
        see: impl FnOnce(&Judge, Manners<Looking>) -> Option<T>,
    ) -> Option<T> {
        let is_alone = turns.begins_opposite.len() == 1;
        let files = candidate.write(turns, distance).ok()?;
        let (scenario, kind) = self.read(candidate, &files)?;
        let bot = &kind.profile.as_ref()?.value;
        let mut unused = Report::default();
        let find = |wanted: &FileName| {
            let own = format!("{}.{}", bot.character.name, BOT.extension);
            if wanted.to_string().eq_ignore_ascii_case(&own) {
                return Some(files.first()?.content.clone());
            }
            found(files.iter(), wanted)
        };
        let owns = owns_of(
            [bot],
            None,
            &mut Files::new(&find, &mut unused).with(Purpose::Trial),
        );
        let stage = self.stage()?;
        let place = candidate.place.get_or_init(|| {
            let kinds = &scenario.bots.value.kinds;
            Arc::new(Place::new(&Room {
                map: &stage.map,
                obstacles: &stage.obstacles,
                pushers: Pushers::of(&kind.name, kinds, &stage.map, &stage.obstacles),
            }))
        });
        let judge = Judge::of(&kind, Arc::clone(place));
        let judge = if is_alone {
            judge
        } else {
            judge.with_pattern(number)?
        };
        let manners = |bot: &Bot, pattern: Option<&Pattern>| manner(&owns, bot, pattern);
        see(&judge, &manners)
    }
}

/// Finds a file by its name, in any case as on Windows.
fn found<'a>(mut files: impl Iterator<Item = &'a Part>, wanted: &FileName) -> Option<Vec<u8>> {
    let wanted = wanted.to_string();
    let file = files.find(|file| file.file_name().eq_ignore_ascii_case(&wanted));
    file.map(|file| file.content.clone())
}
