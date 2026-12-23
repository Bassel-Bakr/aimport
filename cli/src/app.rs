//! The `app` subcommand: a page in the browser that plays scenarios and their conversions (docs/app.md).

mod building;
mod catalog;
mod install;
mod page;
mod runs;
mod server;
mod steam;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, PoisonError, RwLock};

use aimport_core::convert::{Conversion, Effort};
use aimport_core::games::{FileName, FindFile, GAMES, Game, NewScenario};
use aimport_core::report::Report;
use aimport_core::scene::{Scene, Show, Wish};
use serde::Serialize;

use crate::game_file::GameFile;
use crate::library::Library;
use building::Plan;
use catalog::Found;
use install::Outcome;
use runs::Runs;
use server::{Answer, Request};
use steam::Steam;

/// Shortest and longest time in seconds for which a scenario is played.
const TIMES: [f64; 2] = [1.0, 120.0];

/// Shortest time in seconds after which bots can die.
const SHORTEST_LIFE: f64 = 0.05;

/// The port that the page usually has.
const PORT: u16 = 4747;

/// What the user chose for the app.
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

/// A scenario and its conversion.
#[derive(Serialize)]
struct Pair {
    /// The names of both games.
    games: [&'static str; 2],
    /// The names of both scenarios.
    names: [String; 2],
    /// Both, after they have been played.
    scenes: [Scene; 2],
    /// What the conversion lost.
    report: String,
}

/// A scenario that is only in memory.
struct Fresh {
    /// Its game.
    game: &'static dyn Game,
    /// Its name.
    name: String,
    /// Its files.
    files: NewScenario,
}

/// A conversion that is only in memory.
struct Converted {
    /// The new scenario.
    fresh: Fresh,
    /// What was lost.
    report: Report,
}

/// Runs the app until the user stops it.
pub fn run(options: Options) -> Result<String, String> {
    let steam = options.steam.as_deref().map_or_else(Steam::find, Steam::at);
    let scenarios = catalog::list(&steam);
    if scenarios.is_empty() {
        return Err(format!(
            "{steam}: there are no scenarios of KovaaKs or Aimbeast; name the folder of Steam with aimport app --steam <FOLDER>"
        ));
    }
    let app = Arc::new(App {
        steam,
        scenarios: RwLock::new(scenarios.into_iter().map(Arc::new).collect()),
        runs: Runs::default(),
    });
    let version = env!("CARGO_PKG_VERSION");
    server::serve(
        server::listen(options.port, PORT)?,
        |address| {
            println!("aimport {version} runs at {address}\nClose this window to stop it.");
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
    /// Answers a request of the page. Only the page itself can change something.
    fn answer(self: &Arc<Self>, request: &Request) -> Answer {
        match (request.method.as_str(), request.path.as_str()) {
            ("POST", _) if !request.is_from_page => {
                Answer::error("only the page of the app can do that").with_status("403 Forbidden")
            }
            ("GET", "/api/scenarios") => Answer::json(&self.lines()),
            ("GET", "/api/play") => Answer::result(self.play(request)),
            ("POST", "/api/start") => Answer::result(self.start(request)),
            ("POST", "/api/turn") => Answer::result(self.runs.turn(request)),
            ("POST", "/api/install") => tell(self.install(request)),
            ("POST", "/api/build") => Answer::result(self.build(request)),
            ("POST", "/api/save") => tell(self.save(request)),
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
        let lines = scenarios.iter().enumerate().map(|(id, found)| Line {
            id,
            name: found.name.clone(),
            game: found.game.name(),
            is_shared: found.is_shared,
        });
        let mut lines: Vec<_> = lines.collect();
        lines.sort_by_cached_key(|line| line.name.to_lowercase());
        lines
    }

    /// Finds the scenario that a request is about.
    fn found(&self, request: &Request) -> Result<Arc<Found>, String> {
        let id = request.number("id").map(|id| id as usize);
        let scenarios = self
            .scenarios
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        let found = id.and_then(|id| scenarios.get(id)).cloned();
        found.ok_or_else(|| "there is no such scenario".to_owned())
    }

    /// Converts a scenario and plays both versions.
    fn play(&self, request: &Request) -> Result<Pair, String> {
        let found = self.found(request)?;
        let wish = wish_of(request);
        let file = GameFile::load(&found.path)?;
        let source = play_old(&found, &file, Show::Watch(wish))?;
        let Converted { fresh, report } = convert(&found, &file)?;
        let target = self.play_new(&fresh, Show::Watch(wish))?;
        Ok(Pair {
            games: [found.game.name(), fresh.game.name()],
            names: [found.name.clone(), fresh.name],
            scenes: [source, target],
            report: report.to_string(),
        })
    }

    /// Begins a run of a scenario or of its conversion. If the page changes a copy, that is the scenario.
    fn start(self: &Arc<Self>, request: &Request) -> Result<runs::Start, String> {
        self.found(request)?;
        let (app, request) = (Arc::clone(self), request.clone());
        let is_new = request.number("side") == Some(1.0);
        self.runs.start(move |talk| {
            let found = app.found(&request)?;
            let show = Show::Play {
                seed: seed_of(&request),
                talk,
            };
            if !request.content.is_empty() {
                let (copy, _) = building::copy(&found, &Plan::read(&request)?)?;
                let played = if is_new {
                    app.translate(&copy)?.fresh
                } else {
                    copy
                };
                return app.play_new(&played, show).map(drop);
            }
            let file = GameFile::load(&found.path)?;
            if is_new {
                app.play_new(&convert(&found, &file)?.fresh, show)?;
            } else {
                play_old(&found, &file, show)?;
            }
            Ok(())
        })
    }

    /// Plays a new scenario. Its files may name others that come with the game.
    fn play_new(&self, fresh: &Fresh, show: Show) -> Result<Scene, String> {
        let library = self.library(fresh);
        let find = |wanted: &FileName| fresh.part(wanted).or_else(|| library.find(wanted));
        let scene = fresh
            .game
            .play(&fresh.files.content, &fresh.name, &find, show);
        scene.map_err(|error| error.to_string())
    }

    /// Returns the folders with the files that a new scenario may name besides its own.
    fn library(&self, fresh: &Fresh) -> Library {
        let folder = install::scenario_folder(&self.steam, fresh.game);
        Library::new(fresh.game, &folder.join(&fresh.name), None)
    }

    /// Converts a new scenario for the other game.
    fn translate(&self, fresh: &Fresh) -> Result<Converted, String> {
        let library = self.library(fresh);
        let find = |wanted: &FileName| fresh.part(wanted).or_else(|| library.find(wanted));
        translate(fresh.game, &fresh.name, &fresh.files.content, &find)
    }

    /// Installs the conversion of a scenario.
    fn install(&self, request: &Request) -> Result<Outcome, String> {
        let found = self.found(request)?;
        let file = GameFile::load(&found.path)?;
        let Fresh { game, name, files } = convert(&found, &file)?.fresh;
        let files = install::places(&self.steam, game, &name, files)?;
        install::install(&self.steam, files, request.number("replace") == Some(1.0))
    }
}

impl Fresh {
    /// Finds a file among its own ones.
    fn part(&self, wanted: &FileName) -> Option<Vec<u8>> {
        let mut parts = self.files.parts.iter();
        let wanted = wanted.to_string();
        let own = parts.find(|part| part.file_name().eq_ignore_ascii_case(&wanted));
        own.map(|part| part.content.clone())
    }
}

/// Converts a scenario that is on this computer for the other game.
fn convert(found: &Found, file: &GameFile) -> Result<Converted, String> {
    let library = Library::new(found.game, &found.path, None);
    let find = |name: &FileName| library.find(name);
    translate(found.game, &found.name, &file.content, &find)
}

/// Converts the content of a scenario for the other game.
fn translate(
    source: &'static dyn Game,
    name: &str,
    content: &[u8],
    find: FindFile,
) -> Result<Converted, String> {
    let mut games = GAMES.iter().copied();
    let target = games.find(|game| game.extension() != source.extension());
    let target = target.ok_or("there is no other game")?;
    let describe = |error: Box<dyn std::error::Error>| error.to_string();
    let (scenario, report) = source.read(content, name, find).map_err(describe)?;
    let name = format!(
        "{}2{} {}",
        source.short_name(),
        target.short_name(),
        name.trim()
    );
    let conversion = Conversion::new(scenario, report, target, &name, Effort::default());
    let (files, report) = conversion.write().map_err(describe)?;
    let fresh = Fresh {
        game: target,
        name,
        files,
    };
    Ok(Converted { fresh, report })
}

/// Answers with what became of an installation.
fn tell(outcome: Result<Outcome, String>) -> Answer {
    match outcome {
        Ok(outcome) if outcome.is_done() => Answer::json(&outcome),
        Ok(outcome) => Answer::json(&outcome).with_status("409 Conflict"),
        Err(message) => Answer::error(&message),
    }
}

/// Plays a scenario that is on this computer.
fn play_old(found: &Found, file: &GameFile, show: Show) -> Result<Scene, String> {
    let library = Library::new(found.game, &found.path, None);
    let find = |name: &FileName| library.find(name);
    let scene = found.game.play(&file.content, &found.name, &find, show);
    scene.map_err(|error| error.to_string())
}

/// Returns how a scenario should be played for somebody who watches.
fn wish_of(request: &Request) -> Wish {
    let time = request.number("time").unwrap_or(TIMES[1] / 2.0);
    let life = request.number("life").filter(|life| *life > 0.0);
    Wish {
        time: time.clamp(TIMES[0], TIMES[1]),
        life: life.map(|life| life.max(SHORTEST_LIFE)),
        seed: seed_of(request),
    }
}

/// Returns the number from which all chance comes.
fn seed_of(request: &Request) -> u64 {
    request
        .number("seed")
        .map_or(1, |seed| seed.max(0.0) as u64)
}

/// Returns the name of a file without its extension.
fn stem(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default();
    stem.to_string_lossy().into_owned()
}
