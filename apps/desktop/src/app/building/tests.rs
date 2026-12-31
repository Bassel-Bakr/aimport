//! Tests for the copies.

use super::*;
use crate::app::Line;
use crate::app::likes::Likes;
use crate::app::runs::Runs;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

/// A scenario with a bot that slowly walks from side to side in front of the player. It has a team, a number of lives and the scale of its map, because KovaaKs makes no bot without the
/// first two (0x1411df3c0), and a map of size 0 without the last one (0x140d214d0). The player only gets a place by `PlayerCharacters`, and a bot
/// without a movement profile would have the usual one of the game.
const TEXT: &str = "Name=Old\nTimelimit=60\nPlayerProfile=Me\nPlayerCharacters=Me\nAddedBots=a.bot\nBotTeams=0\nBotMaxLives=0\nMapName=m.json\nMapScale=1\n\
    [Dodge Profile]\nName=d\nToggleLeftRight=true\nToggleForwardBack=false\nMinLRTimeChange=0.5\nMaxLRTimeChange=0.5\nMinTargetDistance=0\nMaxTargetDistance=100000\n\
    [Bot Profile]\nName=a\nCharacterProfile=body\nDodgeProfileNames=d\nDodgeProfileWeights=1.0\n[Character Profile]\nName=Me\nMaxHealth=1\n\
    [Character Profile]\nName=body\nMaxHealth=5\nMaxSpeed=100\nMainBBRadius=30\nMainBBHeight=60\n\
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
    app_in(&folder(name))
}

/// Builds an app with such a folder at a place.
fn app_in(folder: &Path) -> App {
    for game in convert::TRAINERS {
        let scenarios = folder.join(game.scenario_folders()[0]);
        fs::create_dir_all(scenarios).expect("it is new");
    }
    let steam = Steam::at(folder);
    let game = convert::find("sce").expect("the game is known");
    let path = install::scenario_folder(&steam, game).join("Old.sce");
    fs::write(path, TEXT).expect("the folder is there");
    let scenarios = catalog::list(&steam).into_iter().map(Arc::new).collect();
    App {
        steam,
        scenarios: RwLock::new(scenarios),
        runs: Runs::default(),
        likes: Likes::default(),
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

/// The program knows what a scenario looks like, and a copy can be next to it.
#[test]
fn scenarios_are_compared() {
    let app = app("similar");
    let likes = app.likes();
    assert_eq!((likes.len(), likes[0].id), (1, 0));
    assert!((likes[0].look.traits.distance - 9.0).abs() < 0.5);
    let plan = r#"{"name":"New","changes":[]}"#;
    let built = app.build(&request("time=1&beside=0", plan));
    let built = built.unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(built.pair.names, ["New", "Old"]);
    assert_eq!(built.pair.scenes.len(), 2);
    let traits = app.copy_traits(&request("", plan));
    assert_eq!(traits, Ok(Some(likes[0].look.traits)));
    assert!(app.build(&request("time=1&beside=1", plan)).is_err());
    fs::remove_dir_all(folder("similar")).expect("only this test uses the folder");
}

/// Movement goes into the folders of the player, and is replaced only if somebody wants that. Its files say from when on the bot was there, which is a moment
/// after the start of a run.
#[test]
fn movement_is_saved() {
    let app = app("movement");
    let ask = |more: &str| app.export(&request(&format!("from=0&to=2&slot=0&places=1{more}"), ""));
    assert!(ask("").expect("the bot is there").is_done());
    let saved = folder("movement").join("common/FPSAimTrainer/FPSAimTrainer/Saved/SaveGames");
    let recording = saved.join("Playbacks/Old 0.1-2 s bot 1.plbck");
    let files = fs::read_dir(saved.join("Playbacks")).expect("it was written");
    let files: Vec<_> = files.flatten().map(|file| file.path()).collect();
    assert!(files.contains(&recording), "{files:?}");
    let read = || fs::read(&recording).expect("it was written");
    let first = read();
    assert!(saved.join("Dodge/Old 0.1-2 s bot 1.dodge").is_file());
    assert!(!ask("&back=1").expect("the bot is there").is_done());
    assert_eq!(read(), first);
    fs::remove_dir_all(folder("movement")).expect("only this test uses the folder");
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

/// Reading the folders again finds new scenarios and leaves out those that are gone, and all others keep their numbers.
#[test]
fn folders_are_read_again() {
    let app = app("reread");
    let names = |lines: Vec<Line>| {
        let lines = lines.into_iter().map(|line| (line.id, line.name));
        lines.collect::<Vec<_>>()
    };
    let named = |id: usize, name: &str| (id, name.to_owned());
    let old = app.found(&request("", "")).expect("it is there");
    let new = old.path.with_file_name("New.sce");
    fs::write(&new, TEXT).expect("the folder is there");
    assert_eq!(names(app.lines()), [named(0, "Old")]);
    assert_eq!(names(app.reread()), [named(1, "New"), named(0, "Old")]);
    fs::remove_file(&old.path).expect("the test has made it");
    assert_eq!(names(app.reread()), [named(1, "New")]);
    fs::write(&old.path, TEXT).expect("the folder is there");
    assert_eq!(names(app.reread()), [named(1, "New"), named(0, "Old")]);
    fs::remove_dir_all(folder("reread")).expect("only this test uses the folder");
}

/// A scenario of the workshop only gets files from its own folder if somebody plays it, but a copy of it gets them from the folders of the game, and so do its pictures (docs/app.md, "Files that are
/// missing").
#[test]
fn shared_scenarios_are_played_with_their_own_files() {
    let steam = folder("shared").join("steamapps");
    let app = Arc::new(app_in(&steam));
    let outcome = app.install(&request("", "")).expect("it is converted");
    assert!(outcome.is_done());
    let game = convert::find("scen").expect("the game is known");
    let [own, shared] = [0, 1].map(|index| steam.join(game.scenario_folders()[index]));
    let item = shared.join("7");
    fs::create_dir_all(&item).expect("it is new");
    let name = "Kov2Beast Old.scen";
    fs::rename(own.join(name), item.join(name)).expect("the conversion is there");
    let lines = app.reread().into_iter();
    let id = lines.filter(|line| line.is_shared).map(|line| line.id);
    let [id] = id.collect::<Vec<_>>()[..] else {
        panic!("one is from the workshop")
    };
    let ask = |plan: &str| Request::for_page(&format!("/api/start?id={id}"), plan.as_bytes());
    let start = |plan: &str| app.start(&ask(plan)).map(|start| start.moments.len());
    let problem = start("").expect_err("its files are elsewhere");
    assert!(problem.contains("missing"), "{problem}");
    assert_eq!(start(r#"{"name":"New","changes":[]}"#), Ok(1));
    assert!(app.play(&ask("")).is_ok());
    let root = own.parent().expect("it is in the folder of the game");
    for part in game.part_folders() {
        for file in fs::read_dir(root.join(part))
            .into_iter()
            .flatten()
            .flatten()
        {
            if file.path().is_file() {
                fs::copy(file.path(), item.join(file.file_name())).expect("the folder is there");
            }
        }
    }
    assert_eq!(start(""), Ok(1));
    fs::remove_dir_all(folder("shared")).expect("only this test uses the folder");
}
