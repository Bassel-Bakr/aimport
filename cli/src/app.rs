//! The `app` subcommand: a page in the browser that plays scenarios and their conversions (docs/app.md).

mod catalog;
mod install;
mod runs;
mod server;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use aimport_core::convert::{Conversion, Effort};
use aimport_core::games::{FileName, GAMES, Game, NewScenario};
use aimport_core::report::Report;
use aimport_core::scene::{Scene, Show, Wish};
use serde::Serialize;

use crate::game_file::GameFile;
use crate::library::Library;
use catalog::Found;
use install::Outcome;
use runs::Runs;
use server::{Answer, Request};

/// The page.
const PAGE: &str = include_str!("app/page/index.html");

/// Its looks.
const STYLE: &str = include_str!("app/page/style.css");

/// What it does.
const SCRIPT: &str = include_str!("app/page/app.js");

/// How somebody plays a scenario in it.
const RUN: &str = include_str!("app/page/run.js");

/// How it draws a scene.
const VIEW: &str = include_str!("app/page/view.js");

/// Shortest and longest time in seconds for which a scenario is played.
const TIMES: [f64; 2] = [1.0, 120.0];

/// Shortest time in seconds after which bots can die.
const SHORTEST_LIFE: f64 = 0.05;

/// The Steam library that most computers have.
const STEAM: &str = "C:/Program Files (x86)/Steam/steamapps";

/// What the user chose for the app.
pub struct Options {
    /// The `steamapps` folder of the Steam library with the games.
    pub steam: Option<PathBuf>,
    /// The number of the port.
    pub port: u16,
    /// Whether the page opens by itself.
    pub opens: bool,
}

/// The app.
struct App {
    /// The `steamapps` folder.
    steam: PathBuf,
    /// All scenarios.
    scenarios: Vec<Found>,
    /// The run that somebody plays.
    runs: Runs,
}

/// A scenario in the list of the page.
#[derive(Serialize)]
struct Line<'a> {
    /// Its number.
    id: usize,
    /// Its name.
    name: &'a str,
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

/// A conversion that is only in memory.
struct Converted {
    /// The other game.
    target: &'static dyn Game,
    /// The name of the new scenario.
    name: String,
    /// Its files.
    files: NewScenario,
    /// What was lost.
    report: Report,
}

/// Runs the app until the user stops it.
pub fn run(options: Options) -> Result<String, String> {
    let steam = options.steam.unwrap_or_else(|| PathBuf::from(STEAM));
    let scenarios = catalog::list(&steam);
    if scenarios.is_empty() {
        return Err(format!(
            "{}: there are no scenarios; choose the steamapps folder with --steam",
            steam.display()
        ));
    }
    let app = Arc::new(App {
        steam,
        scenarios,
        runs: Runs::default(),
    });
    server::serve(
        options.port,
        |address| {
            println!("aimport runs at {address} (Ctrl+C stops it)");
            if options.opens {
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
            ("GET", "/") => Answer::file("text/html", PAGE),
            ("GET", "/style.css") => Answer::file("text/css", STYLE),
            ("GET", "/app.js") => Answer::file("text/javascript", SCRIPT),
            ("GET", "/run.js") => Answer::file("text/javascript", RUN),
            ("GET", "/view.js") => Answer::file("text/javascript", VIEW),
            ("GET", "/api/scenarios") => Answer::json(&self.lines()),
            ("GET", "/api/play") => Answer::result(self.play(request)),
            ("POST", "/api/start") => Answer::result(self.start(request)),
            ("POST", "/api/turn") => Answer::result(self.runs.turn(request)),
            ("POST", "/api/install") => match self.install(request) {
                Ok(outcome) if outcome.is_done() => Answer::json(&outcome),
                Ok(outcome) => Answer::json(&outcome).with_status("409 Conflict"),
                Err(message) => Answer::error(&message),
            },
            _ => Answer::missing(),
        }
    }

    /// Lists all scenarios.
    fn lines(&self) -> Vec<Line<'_>> {
        let scenarios = self.scenarios.iter().enumerate();
        let lines = scenarios.map(|(id, found)| Line {
            id,
            name: &found.name,
            game: found.game.name(),
            is_shared: found.is_shared,
        });
        lines.collect()
    }

    /// Finds the scenario that a request is about.
    fn found(&self, request: &Request) -> Result<&Found, String> {
        let id = request.number("id").map(|id| id as usize);
        let found = id.and_then(|id| self.scenarios.get(id));
        found.ok_or_else(|| "there is no such scenario".to_owned())
    }

    /// Converts a scenario and plays both versions.
    fn play(&self, request: &Request) -> Result<Pair, String> {
        let found = self.found(request)?;
        let time = request.number("time").unwrap_or(TIMES[1] / 2.0);
        let life = request.number("life").filter(|life| *life > 0.0);
        let wish = Wish {
            time: time.clamp(TIMES[0], TIMES[1]),
            life: life.map(|life| life.max(SHORTEST_LIFE)),
            seed: seed_of(request),
        };
        let file = GameFile::load(&found.path)?;
        let source = play_old(found, &file, Show::Watch(wish))?;
        let converted = self.convert(found, &file)?;
        let target = self.play_new(&converted, Show::Watch(wish))?;
        Ok(Pair {
            games: [found.game.name(), converted.target.name()],
            names: [found.name.clone(), converted.name],
            scenes: [source, target],
            report: converted.report.to_string(),
        })
    }

    /// Begins a run of a scenario or of its conversion.
    fn start(self: &Arc<Self>, request: &Request) -> Result<runs::Start, String> {
        self.found(request)?;
        let (app, request) = (Arc::clone(self), request.clone());
        let is_new = request.number("side") == Some(1.0);
        self.runs.start(move |talk| {
            let found = app.found(&request)?;
            let file = GameFile::load(&found.path)?;
            let show = Show::Play {
                seed: seed_of(&request),
                talk,
            };
            if is_new {
                let converted = app.convert(found, &file)?;
                app.play_new(&converted, show)?;
            } else {
                play_old(found, &file, show)?;
            }
            Ok(())
        })
    }

    /// Plays a new scenario. Its files may name others that come with the game.
    fn play_new(&self, converted: &Converted, show: Show) -> Result<Scene, String> {
        let Converted {
            target,
            name,
            files,
            ..
        } = converted;
        let folder = install::scenario_folder(&self.steam, *target);
        let library = Library::new(*target, &folder.join(name), None);
        let find = |wanted: &FileName| {
            let mut parts = files.parts.iter();
            let wanted_name = wanted.to_string();
            let own = parts.find(|part| part.file_name().eq_ignore_ascii_case(&wanted_name));
            own.map(|part| part.content.clone())
                .or_else(|| library.find(wanted))
        };
        target
            .play(&files.content, name, &find, show)
            .map_err(|error| error.to_string())
    }

    /// Converts a scenario for the other game.
    fn convert(&self, found: &Found, file: &GameFile) -> Result<Converted, String> {
        let mut games = GAMES.iter().copied();
        let target = games.find(|game| game.extension() != found.game.extension());
        let target = target.ok_or("there is no other game")?;
        let library = Library::new(found.game, &found.path, None);
        let describe = |error: Box<dyn std::error::Error>| error.to_string();
        let (scenario, report) = found
            .game
            .read(&file.content, &found.name, &|name| library.find(name))
            .map_err(describe)?;
        let name = format!(
            "{}2{} {}",
            found.game.short_name(),
            target.short_name(),
            found.name.trim()
        );
        let conversion = Conversion::new(scenario, report, target, &name, Effort::default());
        let (files, report) = conversion.write().map_err(describe)?;
        Ok(Converted {
            target,
            name,
            files,
            report,
        })
    }

    /// Installs the conversion of a scenario.
    fn install(&self, request: &Request) -> Result<Outcome, String> {
        let found = self.found(request)?;
        let file = GameFile::load(&found.path)?;
        let converted = self.convert(found, &file)?;
        let files = install::places(
            &self.steam,
            converted.target,
            &converted.name,
            converted.files,
        )?;
        install::install(&self.steam, files, request.number("replace") == Some(1.0))
    }
}

/// Plays a scenario that is on this computer.
fn play_old(found: &Found, file: &GameFile, show: Show) -> Result<Scene, String> {
    let library = Library::new(found.game, &found.path, None);
    let find = |name: &FileName| library.find(name);
    let scene = found.game.play(&file.content, &found.name, &find, show);
    scene.map_err(|error| error.to_string())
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
