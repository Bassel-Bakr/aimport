//! Answers the questions of the page. They have the same paths as those for the server of the program.

use crate::game;
use crate::run::Run;
use crate::shelf::Shelf;
use crate::zip;
use archive::ARCHIVE;
use contracts::choices::Choices;
use contracts::run::Start;
use desk::{self, Choice, Converted, Course, Fresh, Movement, Old, Plan, Stretch};
use serde::Serialize;

/// What the path of an opened file begins with. The rest of it is the name of the file.
const OPEN: &str = "/api/open?name=";

/// The paths of the questions that load a scenario or the installed game, so that the next run is a first one.
const LOADS: [&str; 3] = ["/api/game", "/api/play", "/api/build"];

/// The app.
#[derive(Default)]
pub struct App {
    /// The files that somebody has opened.
    shelf: Shelf,
    /// The run that somebody plays.
    run: Option<Run>,
    /// How many runs there were.
    runs: u64,
    /// The query and the content with which the page asked for the last one, unless it has loaded a scenario or a file since then.
    wish: Option<(String, Vec<u8>)>,
}

/// A question of the page.
struct Question<'a> {
    /// Its path without the part after the question mark.
    path: &'a str,
    /// The part after the question mark.
    query: &'a str,
    /// Its content.
    content: &'a [u8],
}

/// A file for the page to download.
#[derive(Debug, PartialEq, Serialize)]
struct Download {
    /// Its name.
    name: String,
    /// The folder where it belongs, or where it must be unpacked, seen from the `steamapps` folder.
    folder: String,
    /// The games that its files are for.
    games: Vec<&'static str>,
    /// How many files are in it.
    count: usize,
}

/// What went wrong.
#[derive(Serialize)]
struct Failure {
    /// The reason.
    error: String,
}

impl<'a> Question<'a> {
    /// Splits the line at the start from the content.
    fn read(question: &'a [u8]) -> Self {
        let end = question.iter().position(|byte| *byte == b'\n');
        let (line, content) = question.split_at(end.unwrap_or(question.len()));
        let line = std::str::from_utf8(line).unwrap_or_default();
        let (path, query) = line.split_once('?').unwrap_or((line, ""));
        Self {
            path,
            query,
            content: content.get(1..).unwrap_or_default(),
        }
    }

    /// Returns a number after the question mark.
    fn number(&self, name: &str) -> Option<f64> {
        let mut pairs = self.query.split('&').filter_map(|it| it.split_once('='));
        let (_, value) = pairs.find(|(own, _)| *own == name)?;
        value.parse().ok().filter(|number: &f64| number.is_finite())
    }

    /// Returns the number of the scenario that it is about.
    fn id(&self) -> Option<f64> {
        self.number("id")
    }
}

impl App {
    /// Answers a question.
    pub fn answer(&mut self, question: &[u8]) -> Vec<u8> {
        let name = question.strip_prefix(OPEN.as_bytes());
        if let Some(rest) = name {
            self.wish = None;
            return json(&self.open(rest));
        }
        let question = Question::read(question);
        if LOADS.contains(&question.path) {
            self.wish = None;
        }
        match question.path {
            "/api/scenarios" => json(&Ok(self.shelf.lines())),
            "/api/archive" => json(&Ok(&ARCHIVE.file)),
            "/api/game" => json(&game::take(question.number("length"))),
            "/api/play" => {
                let wish = desk::wish(|name| question.number(name));
                let converts = desk::converts(|name| question.number(name));
                json(&self.with(&question, |old| old.pair(wish, converts)))
            }
            "/api/build" => {
                let wish = desk::wish(|name| question.number(name));
                let converts = desk::converts(|name| question.number(name));
                json(&self.with_plan(&question, |old, plan| old.build(plan, wish, converts)))
            }
            "/api/traits" => json(&self.with_plan(&question, |old, plan| old.copy_traits(plan))),
            "/api/start" => json(&self.start(&question)),
            "/api/turn" => json(&self.turn(&question)),
            "/api/install" => {
                let new = self.with(&question, |old| old.convert());
                download(new.and_then(|Converted { fresh, .. }| bundle(vec![fresh])))
            }
            "/api/save" => {
                let has_both = question.number("both") == Some(1.0);
                let new = self.with_plan(&question, |old, plan| old.save(plan, has_both));
                download(new.and_then(bundle))
            }
            "/api/path" => json(&self.path(&question)),
            "/api/movement" => json(&self.movement(&question).map(|it| it.preview())),
            "/api/export" => {
                let movement = self.movement(&question);
                download(movement.and_then(|movement| {
                    Ok(Bundle {
                        name: "Movement".to_owned(),
                        games: vec![movement.game.name()],
                        files: movement.places()?,
                    })
                }))
            }
            path => json::<()>(&Err(format!("{path} is not there"))),
        }
    }

    /// Opens a file. Its name is before the first new line, and its content after it.
    fn open(&mut self, rest: &[u8]) -> Result<Vec<crate::shelf::Line>, String> {
        let end = rest.iter().position(|byte| *byte == b'\n');
        let (name, content) = rest.split_at(end.ok_or("the file has no name")?);
        let name = String::from_utf8_lossy(name);
        self.shelf.open(&name, &content[1..])?;
        Ok(self.shelf.lines())
    }

    /// Does something with the scenario that a question is about.
    fn with<T>(
        &self,
        question: &Question,
        work: impl FnOnce(&Old) -> Result<T, String>,
    ) -> Result<T, String> {
        let find = |wanted: &_| self.shelf.find(wanted);
        let installed = |_, wanted: &_| self.shelf.find(wanted);
        let choices = Choices::read(|name| question.number(name));
        let old = self.shelf.old(question.id(), choices, &find, &installed)?;
        work(&old)
    }

    /// Does something with the scenario and the changes that a question is about.
    fn with_plan<T>(
        &self,
        question: &Question,
        work: impl FnOnce(&Old, &Plan) -> Result<T, String>,
    ) -> Result<T, String> {
        let plan = Plan::read(question.content)?;
        self.with(question, |old| work(old, &plan))
    }

    /// Saves the movement of a bot in memory.
    fn movement(&self, question: &Question) -> Result<Movement, String> {
        let stretch = Stretch::read(|name| question.number(name))?;
        let plan = Plan::read_any(question.content)?;
        self.with(question, |old| old.movement(plan.as_ref(), &stretch))
    }

    /// Returns a path that lets a bot repeat a stretch of its way.
    fn path(&self, question: &Question) -> Result<Course, String> {
        let stretch = Stretch::read(|name| question.number(name))?;
        let plan = Plan::read_any(question.content)?;
        self.with(question, |old| old.path(plan.as_ref(), &stretch))
    }

    /// Begins a run, which ends the one before it. If the page wants the same run once more, that one begins again, as long as its game keeps something of it for the next one.
    fn start(&mut self, question: &Question) -> Result<Start, String> {
        let wish = (question.query.to_owned(), question.content.to_vec());
        let is_same = self.wish.replace(wish.clone()) == Some(wish);
        let again = self.run.as_mut().filter(|_| is_same).and_then(Run::again);
        if let Some(moments) = again {
            self.runs += 1;
            return Ok(Start {
                number: self.runs,
                moments,
            });
        }
        self.run = None;
        let choice = Choice::read(|name| question.number(name), question.content)?;
        let choices = Choices::read(|name| question.number(name));
        let (run, moments) = Run::start(self.shelf.clone(), question.id(), choices, choice)?;
        self.run = Some(run);
        self.runs += 1;
        Ok(Start {
            number: self.runs,
            moments,
        })
    }

    /// Plays the next turn of the run.
    fn turn(&mut self, question: &Question) -> Result<Vec<contracts::run::Moment>, String> {
        let turn = serde_json::from_slice(question.content);
        let turn = turn.map_err(|error| error.to_string())?;
        let is_last = question.number("run") == Some(self.runs as f64);
        let run = self.run.as_mut().filter(|_| is_last);
        run.ok_or("this run is over")?.turn(turn)
    }
}

/// Writes data, or what went wrong, as a line.
fn json<T: Serialize>(data: &Result<T, String>) -> Vec<u8> {
    let line = match data {
        Ok(data) => serde_json::to_vec(data),
        Err(error) => serde_json::to_vec(&Failure {
            error: error.clone(),
        }),
    };
    line.unwrap_or_default()
}

/// Files that are downloaded together.
struct Bundle {
    /// The name for all of them, without an extension.
    name: String,
    /// The games that they are for.
    games: Vec<&'static str>,
    /// Where each belongs, and what is in it.
    files: Vec<(String, Vec<u8>)>,
}

/// Puts the files of new scenarios together.
fn bundle(new: Vec<Fresh>) -> Result<Bundle, String> {
    let name = new.first().map(|fresh| fresh.name.clone());
    let games = new.iter().map(|fresh| fresh.game.name()).collect();
    let files: Result<Vec<_>, _> = new.into_iter().map(Fresh::places).collect();
    Ok(Bundle {
        name: name.unwrap_or_default(),
        games,
        files: files?.concat(),
    })
}

/// Writes files as one, with a line about it before that.
fn download(files: Result<Bundle, String>) -> Vec<u8> {
    match files.map(pack) {
        Ok((about, content)) => [json(&Ok(about)), content].join(&b'\n'),
        Err(error) => json::<()>(&Err(error)),
    }
}

/// Puts files into one. It is a ZIP file if there are several.
fn pack(bundle: Bundle) -> (Download, Vec<u8>) {
    let Bundle {
        name,
        games,
        mut files,
    } = bundle;
    let count = files.len();
    let single = (count == 1).then(|| files.remove(0));
    let (path, content) = match single {
        Some(file) => file,
        None => (format!("{name}.zip"), zip::write(&files)),
    };
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", &path));
    let about = Download {
        name: name.to_owned(),
        folder: folder.to_owned(),
        games,
        count,
    };
    (about, content)
}

#[cfg(test)]
mod tests;
