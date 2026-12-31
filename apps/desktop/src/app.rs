//! The `app` subcommand: a page in the browser that plays scenarios and their conversions (docs/app.md).

mod building;
mod catalog;
mod likes;
mod page;
mod runs;
mod server;
mod shown;

use crate::DESKTOP;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, PoisonError, RwLock};

use crate::game_file::GameFile;
use catalog::Found;
use contracts::choices::Choices;
use contracts::run::Start;
use contracts::scene::{Traits, Wish};
use contracts::trainer::Trainer;
use desk::{self, Built, Choice, Old, Pair, Plan};
use likes::{Likes, Look};
use platform::archive;
use platform::install::{self, Outcome};
use platform::library::Library;
use platform::steam::Steam;
use runs::Runs;
use serde::Serialize;
use server::{Answer, Request};
use simulation::session::finish;

pub use shown::show;

/// What the user chose for the server.
#[derive(Default)]
pub struct Options {
    /// The folder of Steam or of one of its libraries, unless the app looks for it.
    pub steam: Option<PathBuf>,
    /// The number of the port. Without it, any free one is fine.
    pub port: Option<u16>,
    /// Whether the user opens the page.
    pub is_quiet: bool,
}

/// The app.
struct App {
    /// The libraries with the games.
    steam: Steam,
    /// All scenarios. Their places in the list stay the same.
    scenarios: RwLock<Vec<Arc<Found>>>,
    /// The run that somebody plays.
    runs: Runs,
    /// What the scenarios look like.
    likes: Likes,
}

/// What a scenario in the list looks like.
#[derive(Serialize)]
struct Like {
    /// Its number.
    id: usize,
    /// What it looks like.
    #[serde(flatten)]
    look: Look,
}

/// A scenario in the list of the page.
#[derive(Serialize)]
struct Line {
    /// Its number.
    id: usize,
    /// Its name.
    name: String,
    /// Its game.
    game: &'static str,
    /// Whether it is from the workshop.
    is_shared: bool,
}

/// Serves the app to a browser on this computer until the user stops it.
pub fn run(options: Options) -> Result<String, String> {
    let app = Arc::new(App::open_steam(options.steam.as_deref())?);
    let version = env!("CARGO_PKG_VERSION");
    server::serve(
        server::listen(options.port, DESKTOP.app.port)?,
        |address| {
            println!("AimPort {version} runs at {address}\nClose this window to stop it.");
            if !options.is_quiet {
                open(address);
            }
        },
        |request| app.answer(request),
    )
}

/// Opens an address in the browser. If that fails, the user can still do it.
fn open(address: &str) {
    let (program, arguments): (_, &[&str]) = if cfg!(windows) {
        ("rundll32", &["url.dll,FileProtocolHandler"])
    } else if cfg!(target_os = "macos") {
        ("open", &[])
    } else {
        ("xdg-open", &[])
    };
    if Command::new(program)
        .args(arguments)
        .arg(address)
        .spawn()
        .is_err()
    {
        println!("open this address in a browser");
    }
}

impl App {
    /// Lists the scenarios of a folder of Steam, or of the one that is found.
    fn open_steam(folder: Option<&Path>) -> Result<Self, String> {
        let steam = folder.map_or_else(Steam::find, Steam::at);
        let scenarios = catalog::list(&steam);
        if scenarios.is_empty() {
            return Err(format!(
                "{steam}: there are no scenarios of KovaaKs or Aimbeast; name the folder of Steam with --steam <FOLDER>"
            ));
        }
        archive::hand_over(&steam);
        Ok(Self {
            steam,
            scenarios: RwLock::new(scenarios.into_iter().map(Arc::new).collect()),
            runs: Runs::default(),
            likes: Likes::default(),
        })
    }

    /// Answers a request of the page. Only the page itself can change something.
    fn answer(self: &Arc<Self>, request: &Request) -> Answer {
        match (request.method.as_str(), request.path.as_str()) {
            ("POST", _) if !request.is_from_page => {
                Answer::error("only the page of the app can do that").with_status("403 Forbidden")
            }
            ("GET", "/api/scenarios") => Answer::json(&self.lines()),
            ("POST", "/api/scenarios") => Answer::json(&self.reread()),
            ("GET", "/api/traits") => Answer::json(&self.likes()),
            ("POST", "/api/traits") => Answer::result(self.copy_traits(request)),
            ("GET", "/api/play") => Answer::result(self.play(request)),
            ("POST", "/api/start") => Answer::result(self.start(request)),
            ("POST", "/api/turn") => Answer::result(self.runs.turn(request)),
            ("POST", "/api/install") => tell(self.install(request)),
            ("POST", "/api/build") => Answer::result(self.build(request)),
            ("POST", "/api/save") => tell(self.save(request)),
            ("POST", "/api/path") => Answer::result(self.path(request)),
            ("POST", "/api/movement") => {
                Answer::result(self.movement(request).map(|it| it.preview()))
            }
            ("POST", "/api/export") => tell(self.export(request)),
            ("GET", path) => page::find(path).unwrap_or_else(Answer::missing),
            _ => Answer::missing(),
        }
    }

    /// Lists all scenarios.
    fn lines(&self) -> Vec<Line> {
        let scenarios = self
            .scenarios
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        let lines = scenarios.iter().enumerate();
        let lines = lines.filter(|(_, found)| !found.is_gone);
        let lines = lines.map(|(id, found)| Line {
            id,
            name: found.name.clone(),
            game: found.game.name(),
            is_shared: found.is_shared,
        });
        let mut lines: Vec<_> = lines.collect();
        lines.sort_by_cached_key(|line| line.name.to_lowercase());
        lines
    }

    /// Reads the folders again, and lists all scenarios that are there now. The others keep their places in the list, because the
    /// page and the runs name a scenario by its place.
    fn reread(&self) -> Vec<Line> {
        self.runs.forget();
        let now = catalog::list(&self.steam);
        let all = self.scenarios.write();
        let mut all = all.unwrap_or_else(PoisonError::into_inner);
        for found in all.iter_mut() {
            Arc::make_mut(found).is_gone = true;
        }
        catalog::merge(&mut all, now);
        drop(all);
        self.lines()
    }

    /// Says what each scenario looks like in which somebody sees a target.
    fn likes(&self) -> Vec<Like> {
        let scenarios = self.scenarios.read();
        let scenarios = scenarios.unwrap_or_else(PoisonError::into_inner).clone();
        let look = |found: &Found| self.open(found, Choices::default(), None, look).ok()?;
        let looks = self.likes.of(&scenarios, look).into_iter().enumerate();
        let looks = looks.filter_map(|(id, look)| Some(Like { id, look: look? }));
        looks.collect()
    }

    /// Says what a copy looks like, if somebody sees a target in it.
    fn copy_traits(&self, request: &Request) -> Result<Option<Traits>, String> {
        let plan = Plan::read(&request.content)?;
        self.with(request, |old| old.copy_traits(&plan))
    }

    /// Finds the scenario that a request is about.
    fn found(&self, request: &Request) -> Result<Arc<Found>, String> {
        self.at(request.number("id"))
    }

    /// Finds the scenario with this number.
    fn at(&self, id: Option<f64>) -> Result<Arc<Found>, String> {
        let id = id.map(|id| id as usize);
        let scenarios = self
            .scenarios
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        let found = id.and_then(|id| scenarios.get(id)).cloned();
        found.ok_or_else(|| "there is no such scenario".to_owned())
    }

    /// Does something with the scenario that a request is about.
    fn with<T>(
        &self,
        request: &Request,
        work: impl FnOnce(&Old) -> Result<T, String>,
    ) -> Result<T, String> {
        let choices = Choices::read(|name| request.number(name));
        self.open(&*self.found(request)?, choices, None, work)
    }

    /// Does something with a scenario. If somebody plays a version of it, that gets its files like in the game, and `run` tells whether it is the scenario as it is.
    fn open<T>(
        &self,
        found: &Found,
        choices: Choices,
        run: Option<bool>,
        work: impl FnOnce(&Old) -> Result<T, String>,
    ) -> Result<T, String> {
        let file = GameFile::load(&found.path)?;
        let library = Library::new(found.game, &found.path, None);
        let library = match run {
            Some(is_original) => library.for_run(found.game, found.is_shared && is_original),
            None => library,
        };
        let installed = |game| match run {
            Some(_) => self.library(game).for_run(game, false),
            None => self.library(game),
        };
        work(&Old {
            game: found.game,
            name: &found.name,
            content: &file.content,
            find: &|wanted| library.find(wanted),
            installed: &|game, wanted| installed(game).find(wanted),
            choices,
        })
    }

    /// Plays a scenario, and its conversion too if the page wants one.
    fn play(&self, request: &Request) -> Result<Pair, String> {
        self.runs.forget();
        let mut pair = self.with(request, |old| old.pair(wish(request), converts(request)))?;
        self.add_other(request, &mut pair)?;
        Ok(pair)
    }

    /// Plays another scenario too if the page wants to compare it.
    fn add_other(&self, request: &Request, pair: &mut Pair) -> Result<(), String> {
        let Some(id) = request.number("beside") else {
            return Ok(());
        };
        let found = self.at(Some(id))?;
        let other = self.open(&found, Choices::default(), None, |old| {
            old.pair(wish(request), false)
        })?;
        pair.names.extend(other.names);
        pair.scenes.extend(other.scenes);
        Ok(())
    }

    /// Makes a copy of a scenario and plays it, and its conversion too if the page wants one.
    fn build(&self, request: &Request) -> Result<Built, String> {
        self.runs.forget();
        let plan = Plan::read(&request.content)?;
        let mut built = self.with(request, |old| {
            old.build(&plan, wish(request), converts(request))
        })?;
        self.add_other(request, &mut built.pair)?;
        Ok(built)
    }

    /// Begins a run of a scenario or of its conversion, or begins the last one again. If the page changes a copy, that is the scenario.
    fn start(self: &Arc<Self>, request: &Request) -> Result<Start, String> {
        self.found(request)?;
        let choice = Choice::read(|name| request.number(name), &request.content)?;
        let (app, wish) = (Arc::clone(self), request.clone());
        self.runs.start(request, move |talk| {
            let choices = Choices::read(|name| wish.number(name));
            let found = app.found(&wish)?;
            app.open(&found, choices, Some(choice.is_original()), |old| {
                let run = finish(old.play(choice, talk));
                run.ok_or("the run waits for nobody")?
            })
        })
    }

    /// Returns the folders with the files that new scenarios of a game may name besides their own.
    fn library(&self, game: &'static dyn Trainer) -> Library {
        let folder = install::scenario_folder(&self.steam, game);
        Library::new(game, &folder.join(game.name()), None)
    }

    /// Installs the conversion of a scenario.
    fn install(&self, request: &Request) -> Result<Outcome, String> {
        let fresh = self.with(request, |old| old.convert())?.fresh;
        let files = building::places(&self.steam, fresh)?;
        install::install(&self.steam, files, request.number("replace") == Some(1.0))
    }
}

/// Says what a scenario looks like, if somebody sees a target in it.
fn look(old: &Old) -> Result<Option<Look>, String> {
    let traits = old.traits()?;
    let tags = old.tags();
    Ok(traits.map(|traits| Look { traits, tags }))
}

/// Answers with what became of an installation.
fn tell(outcome: Result<Outcome, String>) -> Answer {
    match outcome {
        Ok(outcome) if outcome.is_done() => Answer::json(&outcome),
        Ok(outcome) => Answer::json(&outcome).with_status("409 Conflict"),
        Err(message) => Answer::error(&message),
    }
}

/// Returns how a scenario should be played for somebody who watches.
fn wish(request: &Request) -> Wish {
    desk::wish(|name| request.number(name))
}

/// Tells whether the page wants a conversion too. Another scenario takes its place.
fn converts(request: &Request) -> bool {
    request.number("beside").is_none() && desk::converts(|name| request.number(name))
}

/// Returns the name of a file without its extension.
fn stem(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default();
    stem.to_string_lossy().into_owned()
}
