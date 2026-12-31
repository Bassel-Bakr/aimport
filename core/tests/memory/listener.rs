//! Stands between the converter and the game of a scenario, so that a file is read only once, and that a run which the converter needs is only played if it is not remembered.

use super::code::mark;
use super::{Deed, Find, Mark, Memory, Run};
use contracts::draft::{Draft, Order};
use contracts::problem::Problem;
use contracts::report::Report;
use contracts::scenario::Scenario;
use contracts::scene::{Cast, Scene, Show, Wish};
use contracts::take::{Saved, Take};
use contracts::trainer::{Alone, Figure, Playing, Search, Trainer};
use contracts::{Effort, NewScenario, Options};
use simulation::session::finish;
use std::error::Error;
use std::sync::Mutex;

/// What a game reads from a file.
type Content = (Scenario, Report);

/// The game of a scenario that is converted.
pub struct Listener<'a> {
    /// The game itself.
    game: &'a dyn Trainer,
    /// What is remembered of its runs.
    memory: &'a Memory,
    /// What it has read from a file, until somebody needs it.
    read: Mutex<Option<(Vec<u8>, Content)>>,
}

/// Writes down numbers.
fn write(numbers: &[f32], all: &mut Vec<u8>) {
    all.extend((numbers.len() as u64).to_le_bytes());
    all.extend(numbers.iter().flat_map(|it| it.to_le_bytes()));
}

/// Takes some bytes from the front of others.
fn take<'a>(all: &mut &'a [u8], count: usize) -> Option<&'a [u8]> {
    let (first, rest) = all.split_at_checked(count)?;
    *all = rest;
    Some(first)
}

/// Takes a whole number from the front of bytes.
fn take_count(all: &mut &[u8]) -> Option<usize> {
    let bytes = take(all, 8)?.try_into().ok()?;
    usize::try_from(u64::from_le_bytes(bytes)).ok()
}

/// Takes numbers from the front of bytes that [`write`] has written.
fn take_numbers(all: &mut &[u8]) -> Option<Vec<f32>> {
    let count = take_count(all)?;
    let bytes = take(all, count.checked_mul(4)?)?.as_chunks::<4>().0;
    Some(bytes.iter().map(|it| f32::from_le_bytes(*it)).collect())
}

/// Writes down what the converter needs of a scene. A test checks that it needs nothing else.
fn pack(scene: &Scene) -> Vec<u8> {
    let mut all = scene.rate.to_le_bytes().to_vec();
    write(&scene.eyes, &mut all);
    write(&scene.player, &mut all);
    all.extend((scene.bots.len() as u64).to_le_bytes());
    for bot in &scene.bots {
        all.push(u8::from(bot.is_helper));
        all.extend((bot.name.len() as u64).to_le_bytes());
        all.extend(bot.name.as_bytes());
    }
    all.extend((scene.tracks.len() as u64).to_le_bytes());
    for track in &scene.tracks {
        write(track, &mut all);
    }
    all
}

/// Returns a scene of which nothing is known but what was written down.
fn unpack(mut all: &[u8]) -> Option<Scene> {
    let all = &mut all;
    let rate = f64::from_le_bytes(take(all, 8)?.try_into().ok()?);
    let eyes = take_numbers(all)?.try_into().ok()?;
    let player = take_numbers(all)?;
    let bots = (0..take_count(all)?).map(|_| {
        let is_helper = take(all, 1)? != [0];
        let length = take_count(all)?;
        let name = String::from_utf8(take(all, length)?.to_vec()).ok()?;
        Some(Cast {
            name,
            shape: "",
            radius: f32::NAN,
            height: f32::NAN,
            head: None,
            is_helper,
            health: f64::NAN,
            is_invincible: false,
            only_headshots: false,
            waits: false,
            is_deadly: false,
        })
    });
    let bots = bots.collect::<Option<_>>()?;
    let tracks = (0..take_count(all)?).map(|_| take_numbers(all));
    Some(Scene {
        solids: Vec::new(),
        zones: Vec::new(),
        blocks: Vec::new(),
        eyes,
        ahead: [f32::NAN; 3],
        bots,
        arms: None,
        others: Vec::new(),
        score: None,
        time_limit: None,
        kill_limit: None,
        rate,
        tracks: tracks.collect::<Option<_>>()?,
        turns: Vec::new(),
        player,
        is_fixed: false,
        fields: None,
        camera: None,
        seat: None,
        looks_back: false,
        unplayed: Vec::new(),
        frame: f64::NAN,
        keys: Vec::new(),
    })
}

impl<'a> Listener<'a> {
    /// Stands before a game.
    pub fn new(game: &'a dyn Trainer, memory: &'a Memory) -> Self {
        Self {
            game,
            memory,
            read: Mutex::default(),
        }
    }

    /// Returns a mark for what the game reads from a file. The next one who reads it gets the same.
    pub fn given(&self, file: &[u8], name: &str, find: Find) -> Mark {
        let content = self.read(file, name, find).ok();
        let own = mark(
            &content
                .as_ref()
                .map(|(scenario, _)| format!("{scenario:?}")),
        );
        let mut read = self.read.lock().expect("nobody panics here");
        *read = content.map(|content| (file.to_vec(), content));
        own
    }

    /// Plays a run for the converter, or remembers it.
    fn watch(&self, (file, name): (&[u8], &str), find: Find, wish: Wish) -> Option<Scene> {
        let run = Run {
            game: self.game,
            file,
            name,
            find,
            deed: Deed::Play(wish),
            viewer: include_str!("listener.rs"),
            given: &|| self.given(file, name, find),
        };
        let play = |find: Find| {
            let scene = finish(self.game.play(file, name, find, Show::Watch(wish)))?.ok()?;
            Some(self.memory.keep(&pack(&scene)))
        };
        let own = self.memory.look(&run, play)?;
        let packed = self.memory.kept(&own).or_else(|| {
            play(find)?;
            self.memory.kept(&own)
        });
        unpack(&packed?)
    }
}

impl Trainer for Listener<'_> {
    fn name(&self) -> &'static str {
        self.game.name()
    }

    fn short_name(&self) -> &'static str {
        self.game.short_name()
    }

    fn scenario_folders(&self) -> &'static [&'static str] {
        self.game.scenario_folders()
    }

    fn folder_of(&self, extension: &str) -> Option<&'static str> {
        self.game.folder_of(extension)
    }

    fn extension(&self) -> &'static str {
        self.game.extension()
    }

    fn part_extensions(&self) -> &'static [&'static str] {
        self.game.part_extensions()
    }

    fn part_folders(&self) -> &'static [&'static str] {
        self.game.part_folders()
    }

    fn installed_folder(&self) -> Option<&'static str> {
        self.game.installed_folder()
    }

    fn body(&self) -> Option<Figure> {
        self.game.body()
    }

    fn enlarged(&self, file: &[u8], factor: f64) -> Option<Vec<u8>> {
        self.game.enlarged(file, factor)
    }

    fn settled(&self, file: &[u8]) -> Option<(Vec<u8>, [f64; 2])> {
        self.game.settled(file)
    }

    fn check(&self, file: &[u8], extension: &str) -> Result<Vec<Problem>, Problem> {
        self.game.check(file, extension)
    }

    fn describe(&self, file: &[u8], extension: &str) -> Result<String, Problem> {
        self.game.describe(file, extension)
    }

    fn read(&self, file: &[u8], name: &str, find: Find) -> Result<Content, Box<dyn Error>> {
        let read = self.read.lock().expect("nobody panics here").take();
        match read.filter(|(known, _)| known == file) {
            Some((_, content)) => Ok(content),
            None => self.game.read(file, name, find),
        }
    }

    fn play<'a>(
        &'a self,
        file: &'a [u8],
        name: &'a str,
        find: Find<'a>,
        show: Show<'a>,
    ) -> Playing<'a> {
        match show {
            Show::Watch(wish) => Box::pin(async move {
                let scene = self.watch((file, name), find, wish);
                scene.ok_or_else(|| "it cannot be played".into())
            }),
            Show::Play { .. } => self.game.play(file, name, find, show),
        }
    }

    fn play_alone<'a>(
        &'a self,
        file: &'a [u8],
        name: &'a str,
        find: Find<'a>,
        who: Alone<'a>,
        show: Show<'a>,
    ) -> Option<Playing<'a>> {
        self.game.play_alone(file, name, find, who, show)
    }

    fn edit(
        &self,
        file: &[u8],
        name: &str,
        find: Find,
        order: Order,
    ) -> Result<Draft, Box<dyn Error>> {
        self.game.edit(file, name, find, order)
    }

    fn tags(&self, file: &[u8]) -> Vec<String> {
        self.game.tags(file)
    }

    fn save(&self, take: &Take) -> Result<Saved, Box<dyn Error>> {
        self.game.save(take)
    }

    fn searches(&self, scenario: &Scenario, effort: Effort) -> Vec<Search> {
        self.game.searches(scenario, effort)
    }

    fn can_record(&self, scenario: &Scenario) -> bool {
        self.game.can_record(scenario)
    }

    fn write(
        &self,
        scenario: &Scenario,
        options: Options,
        report: &mut Report,
    ) -> Result<NewScenario, Box<dyn Error>> {
        self.game.write(scenario, options, report)
    }
}
