//! Answers the questions of the page. They have the same paths as those for the server of the program.

use crate::run::Run;
use crate::shelf::Shelf;
use crate::zip;
use aimport_core::contracts::run::Start;
use aimport_core::desk::{self, Choice, Converted, Fresh, Old, Plan};
use serde::Serialize;

/// What the path of an opened file begins with. The rest of it is the name of the file.
const OPEN: &str = "/api/open?name=";

/// The app.
#[derive(Default)]
pub struct App {
    /// The files that somebody has opened.
    shelf: Shelf,
    /// The run that somebody plays.
    run: Option<Run>,
    /// How many runs there were.
    runs: u64,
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
            return json(&self.open(rest));
        }
        let question = Question::read(question);
        match question.path {
            "/api/scenarios" => json(&Ok(self.shelf.lines())),
            "/api/play" => {
                let wish = desk::wish(|name| question.number(name));
                json(&self.with(&question, |old| old.pair(wish)))
            }
            "/api/build" => {
                let wish = desk::wish(|name| question.number(name));
                json(&self.with_plan(&question, |old, plan| old.build(plan, wish)))
            }
            "/api/start" => json(&self.start(&question)),
            "/api/turn" => json(&self.turn(&question)),
            "/api/install" => {
                let new = self.with(&question, |old| old.convert());
                download(new.map(|Converted { fresh, .. }| vec![fresh]))
            }
            "/api/save" => {
                let has_both = question.number("both") == Some(1.0);
                download(self.with_plan(&question, |old, plan| old.save(plan, has_both)))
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
        work(&self.shelf.old(question.id(), &find, &installed)?)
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

    /// Begins a run, which ends the one before it.
    fn start(&mut self, question: &Question) -> Result<Start, String> {
        self.run = None;
        let choice = Choice::read(|name| question.number(name), question.content)?;
        let (run, moments) = Run::start(self.shelf.clone(), question.id(), choice)?;
        self.run = Some(run);
        self.runs += 1;
        Ok(Start {
            number: self.runs,
            moments,
        })
    }

    /// Plays the next turn of the run.
    fn turn(
        &mut self,
        question: &Question,
    ) -> Result<Vec<aimport_core::contracts::run::Moment>, String> {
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

/// Writes new scenarios as one file, with a line about it before that.
fn download(new: Result<Vec<Fresh>, String>) -> Vec<u8> {
    match new.and_then(pack) {
        Ok((about, content)) => [json(&Ok(about)), content].join(&b'\n'),
        Err(error) => json::<()>(&Err(error)),
    }
}

/// Puts new scenarios into one file. It is a ZIP file if there are several.
fn pack(new: Vec<Fresh>) -> Result<(Download, Vec<u8>), String> {
    let name = new.first().map(|fresh| fresh.name.clone());
    let games = new.iter().map(|fresh| fresh.game.name()).collect();
    let files: Result<Vec<_>, _> = new.into_iter().map(Fresh::places).collect();
    let mut files = files?.concat();
    let count = files.len();
    let single = (count == 1).then(|| files.remove(0));
    let (path, content) = match single {
        Some(file) => file,
        None => (
            format!("{}.zip", name.unwrap_or_default()),
            zip::write(&files),
        ),
    };
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", &path));
    let about = Download {
        name: name.to_owned(),
        folder: folder.to_owned(),
        games,
        count,
    };
    Ok((about, content))
}

/// Tests for the answers.
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// A scenario with a bot in front of the player.
    const TEXT: &str = "Name=Old\nTimelimit=60\nPlayerProfile=Me\nAddedBots=a.bot\nMapName=m.json\n\
        [Bot Profile]\nName=a\nCharacterProfile=body\n[Character Profile]\nName=Me\nMaxHealth=1\n\
        [Character Profile]\nName=body\nMaxHealth=5\nMainBBRadius=30\nMainBBHeight=60\n\
        [Map Data]\n{\"version\":\"1.0.0\",\"objects\":[\
        {\"type\":\"gameObject\",\"name\":\"SpawnPoint\",\"location\":\"0.0, 0.0, 200.0\",\
        \"rotation\":\"0.0, 0.0, 0.0\",\"scale\":\"1.0, 1.0, 1.0\",\
        \"properties\":[{\"name\":\"PermittedCharacterProfiles\",\"value\":\"Me\"}]},\
        {\"type\":\"gameObject\",\"name\":\"SpawnPoint\",\"location\":\"900.0, 0.0, 200.0\",\
        \"rotation\":\"0.0, 0.0, 0.0\",\"scale\":\"1.0, 1.0, 1.0\",\
        \"properties\":[{\"name\":\"PermittedCharacterProfiles\",\"value\":\"body\"}]},\
        {\"type\":\"brush\",\"name\":\"Default\",\"mesh\":\"Cube\",\"location\":\"-500.0, -500.0, 0.0\",\
        \"rotation\":\"0.0, 0.0, 0.0\",\"scale\":\"20.0, 10.0, 1.0\"}]}";

    /// Returns an app with an opened scenario.
    fn app() -> App {
        let mut app = App::default();
        let lines = ask(&mut app, &format!("/api/open?name=Old.sce\n{TEXT}"));
        assert_eq!(lines[0]["name"], "Old", "{lines}");
        app
    }

    /// Asks something that has no file as its answer.
    fn ask(app: &mut App, question: &str) -> Value {
        serde_json::from_slice(&app.answer(question.as_bytes())).expect("it is a line")
    }

    /// Asks for a file, and returns the line about it and its content.
    fn fetch(app: &mut App, question: &str) -> (Value, Vec<u8>) {
        let answer = app.answer(question.as_bytes());
        let end = answer.iter().position(|byte| *byte == b'\n');
        let (line, content) = answer.split_at(end.expect("there is a file"));
        let line = serde_json::from_slice(line).expect("it is a line");
        (line, content[1..].to_vec())
    }

    /// A scenario is converted, and both versions are played.
    #[test]
    fn scenarios_are_converted() {
        let mut app = app();
        let pair = ask(&mut app, "/api/play?id=0&time=1&seed=1");
        assert_eq!(pair["names"][1], "Kov2Beast Old", "{pair}");
        assert_eq!(pair["scenes"].as_array().map(Vec::len), Some(2));
        let missing = ask(&mut app, "/api/play?id=7");
        assert_eq!(missing["error"], "there is no such scenario");
        assert!(ask(&mut app, "/api/other")["error"].is_string());
    }

    /// Several files are packed with their folders, and a single one stays as it is.
    #[test]
    fn files_are_downloaded() {
        let mut app = app();
        let (about, content) = fetch(&mut app, "/api/install?id=0");
        assert_eq!(about["name"], "Kov2Beast Old.zip");
        assert_eq!(about["folder"], "");
        assert!(content.starts_with(b"PK"));
        let plan = r#"{"name":"New","changes":[]}"#;
        let (about, content) = fetch(&mut app, &format!("/api/save?id=0&both=0\n{plan}"));
        assert_eq!(about["name"], "New.sce");
        let folder = about["folder"].as_str().expect("it has a folder");
        assert!(folder.ends_with("/Scenarios"), "{folder}");
        assert!(content.starts_with(b"Name=New"));
        let (about, _) = fetch(&mut app, &format!("/api/save?id=0&both=1\n{plan}"));
        assert_eq!(about["games"].as_array().map(Vec::len), Some(2));
    }

    /// A run goes on with each turn, until another one begins.
    #[test]
    fn runs_wait_for_the_page() {
        let mut app = app();
        for side in [0, 1] {
            let start = ask(&mut app, &format!("/api/start?id=0&side={side}&seed=1"));
            let number = start["number"].as_u64().expect("it has begun");
            for until in [0.1, 0.2] {
                let turn =
                    format!(r#"{{"until":{until},"yaw":0,"keys":[0,0],"jumps":false,"hits":[]}}"#);
                let moments = ask(&mut app, &format!("/api/turn?run={number}\n{turn}"));
                let last = moments.as_array().and_then(|all| all.last());
                let time = last.and_then(|last| last["time"].as_f64());
                assert!(
                    time.is_some_and(|time| (time - until).abs() < 0.02),
                    "{moments}"
                );
            }
            let old = ask(&mut app, &format!("/api/turn?run={}\n{{}}", number - 1));
            assert!(old["error"].is_string());
        }
    }
}
