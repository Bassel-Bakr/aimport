//! Changes a copy of a scenario for the page (docs/builder.md).

use std::sync::{Arc, PoisonError};

use aimport_core::draft::{Change, Order, Sheet};
use aimport_core::games::FileName;
use aimport_core::scene::Show;
use serde::{Deserialize, Serialize};

use super::catalog::Found;
use super::install::{self, Outcome};
use super::server::Request;
use super::{App, Converted, Fresh, Pair, wish_of};
use crate::game_file::GameFile;
use crate::library::Library;

/// Most characters of the name of a copy. Its files have even longer ones.
const LONGEST: usize = 100;

/// What the page wants of a copy.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    /// The name of the copy.
    name: String,
    /// Its changes in their order.
    changes: Vec<Change>,
}

/// A changed copy with its conversion.
#[derive(Serialize)]
pub struct Built {
    /// Both, after they have been played.
    #[serde(flatten)]
    pair: Pair,
    /// What somebody can change about the copy.
    sheet: Sheet,
}

impl Plan {
    /// Reads the content of a request.
    pub fn read(request: &Request) -> Result<Self, String> {
        serde_json::from_slice(&request.content).map_err(|error| error.to_string())
    }
}

/// Makes the copy of a scenario, and says what else somebody can change about it.
pub fn copy(found: &Found, plan: &Plan) -> Result<(Fresh, Sheet), String> {
    let name = plan.name.trim();
    let is_short = name.chars().count() <= LONGEST;
    if !is_short || FileName::new(name, found.game.extension()).is_none() {
        return Err("a file cannot have this name".to_owned());
    }
    if name.eq_ignore_ascii_case(found.name.trim()) {
        return Err("the copy needs another name than the original".to_owned());
    }
    let file = GameFile::load(&found.path)?;
    let library = Library::new(found.game, &found.path, None);
    let order = Order {
        name,
        changes: &plan.changes,
    };
    let find = |name: &FileName| library.find(name);
    let draft = found.game.edit(&file.content, &found.name, &find, order);
    let draft = draft.map_err(|error| error.to_string())?;
    let fresh = Fresh {
        game: found.game,
        name: name.to_owned(),
        files: draft.files,
    };
    Ok((fresh, draft.sheet))
}

impl App {
    /// Makes a copy and its conversion, and plays both.
    pub(super) fn build(&self, request: &Request) -> Result<Built, String> {
        let found = self.found(request)?;
        let (copy, sheet) = copy(&found, &Plan::read(request)?)?;
        let show = || Show::Watch(wish_of(request));
        let source = self.play_new(&copy, show())?;
        let Converted { fresh, report } = self.translate(&copy)?;
        let target = self.play_new(&fresh, show())?;
        let pair = Pair {
            games: [copy.game.name(), fresh.game.name()],
            names: [copy.name, fresh.name],
            scenes: [source, target],
            report: report.to_string(),
        };
        Ok(Built { pair, sheet })
    }

    /// Puts a copy into the folders of its game, and its conversion into those of the other one if the page wants
    /// that too.
    pub(super) fn save(&self, request: &Request) -> Result<Outcome, String> {
        let found = self.found(request)?;
        let (copy, _) = copy(&found, &Plan::read(request)?)?;
        let converted = request.number("both") == Some(1.0);
        let converted = converted.then(|| self.translate(&copy)).transpose()?;
        let mut files = Vec::new();
        let mut saved = Vec::new();
        for fresh in [Some(copy), converted.map(|it| it.fresh)]
            .into_iter()
            .flatten()
        {
            let Fresh {
                game,
                name,
                files: own,
            } = fresh;
            let places = install::places(&self.steam, game, &name, own)?;
            saved.extend(places.first().map(|(path, _)| Found {
                path: path.clone(),
                name,
                game,
                is_shared: false,
            }));
            files.extend(places);
        }
        let outcome = install::install(&self.steam, files, request.number("replace") == Some(1.0))?;
        if outcome.is_done() {
            self.remember(saved);
        }
        Ok(outcome)
    }

    /// Adds scenarios to the list, unless they are in it.
    fn remember(&self, new: Vec<Found>) {
        let all = self.scenarios.write();
        let mut all = all.unwrap_or_else(PoisonError::into_inner);
        for found in new {
            if !all.iter().any(|old| old.path == found.path) {
                all.push(Arc::new(found));
            }
        }
    }
}

/// Tests for the copies.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::catalog;
    use crate::app::runs::Runs;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::RwLock;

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

    /// Builds an app with a folder that has one scenario.
    fn app(name: &str) -> App {
        let steam = std::env::temp_dir().join(format!("aimport-{name}-{}", std::process::id()));
        for game in aimport_core::games::GAMES {
            let root = steam.join(game.installed_folder().unwrap_or_default());
            fs::create_dir_all(install::scenario_folder(&steam, *game)).expect("it is new");
            for extension in game.part_extensions() {
                let folder = game.folder_of(extension).unwrap_or_default();
                fs::create_dir_all(root.join(folder)).expect("it is new");
            }
        }
        let game = aimport_core::games::find("sce").expect("the game is known");
        let path = install::scenario_folder(&steam, game).join("Old.sce");
        fs::write(path, TEXT).expect("the folder is there");
        let scenarios = catalog::list(&steam).into_iter().map(Arc::new).collect();
        App {
            steam,
            scenarios: RwLock::new(scenarios),
            runs: Runs::default(),
        }
    }

    /// Builds a request for the first scenario.
    fn request(query: &str, plan: &str) -> Request {
        Request::for_page(&format!("/api/build?id=0&{query}"), plan.as_bytes())
    }

    /// A change is in both versions, and the original stays as it is.
    #[test]
    fn copies_are_built() {
        let app = app("build");
        let plan = r#"{"name":"New","changes":[{"do":"set","group":"top","key":"Timelimit","value":"30"},
            {"do":"place","item":"1","middle":[700,100,200],"size":[1,1,1],"turn":[0,0,0]}]}"#;
        let built = app.build(&request("time=1", plan));
        let built = built.unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(built.pair.names[0], "New");
        assert_eq!(built.sheet.items[1].middle, [700.0, 100.0, 200.0]);
        for name in ["Old", " old ", "a/b", ""] {
            let plan = format!(r#"{{"name":"{name}","changes":[]}}"#);
            assert!(app.build(&request("time=1", &plan)).is_err(), "{name}");
        }
        fs::remove_dir_all(&app.steam).expect("only this test uses the folder");
    }

    /// Both versions are saved under the new name, and are in the list then.
    #[test]
    fn copies_are_saved() {
        let app = app("save");
        let outcome = app.save(&request("both=1", r#"{"name":"New","changes":[]}"#));
        assert!(outcome.expect("the copy is valid").is_done());
        let scenarios = catalog::list(&app.steam);
        let names: Vec<_> = scenarios.iter().map(|found| found.name.clone()).collect();
        assert_eq!(names, ["Kov2Beast New", "New", "Old"]);
        assert_eq!(app.lines().len(), 3);
        let old: PathBuf = app
            .found(&request("", ""))
            .expect("it is there")
            .path
            .clone();
        assert_eq!(fs::read_to_string(old).expect("it is there"), TEXT);
        fs::remove_dir_all(&app.steam).expect("only this test uses the folder");
    }
}
