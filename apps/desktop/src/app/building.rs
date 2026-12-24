//! Changes a copy of a scenario for the page (docs/builder.md).

use std::sync::{Arc, PoisonError};

use super::App;
use super::catalog::Found;
use super::install::{self, Outcome};
use super::server::Request;
use aimport_core::desk::Plan;

impl App {
    /// Puts a copy into the folders of its game, and its conversion into those of the other one if the page wants
    /// that too.
    pub(super) fn save(&self, request: &Request) -> Result<Outcome, String> {
        let plan = Plan::read(&request.content)?;
        let has_both = request.number("both") == Some(1.0);
        let new = self.with(request, |old| old.save(&plan, has_both))?;
        let mut files = Vec::new();
        let mut saved = Vec::new();
        for fresh in new {
            let (name, game) = (fresh.name.clone(), fresh.game);
            let places = install::places(&self.steam, fresh)?;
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
    use crate::app::steam::Steam;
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

    /// Returns the folder for the files of a test.
    fn folder(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("aimport-{name}-{}", std::process::id()))
    }

    /// Builds an app with a folder that has one scenario.
    fn app(name: &str) -> App {
        let folder = folder(name);
        for game in aimport_core::convert::TRAINERS {
            let scenarios = folder.join(game.scenario_folders()[0]);
            fs::create_dir_all(scenarios).expect("it is new");
        }
        let steam = Steam::at(&folder);
        let game = aimport_core::convert::find("sce").expect("the game is known");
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
        fs::remove_dir_all(folder("build")).expect("only this test uses the folder");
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
        fs::remove_dir_all(folder("save")).expect("only this test uses the folder");
    }
}
