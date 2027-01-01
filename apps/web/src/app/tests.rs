//! Tests for the answers.

use super::*;
use serde_json::Value;

/// A scenario with a bot in front of the player. It has a team, a number of lives and the scale of its map, because KovaaKs makes no bot without the first two
/// (0x1411df3c0), and a map without a size without the last one (0x140d214d0).
const TEXT: &str = "Name=Old\nTimelimit=60\nPlayerProfile=Me\nAddedBots=a.bot\nBotTeams=0\nBotMaxLives=0\nMapName=m.json\nMapScale=1\n\
    [Bot Profile]\nName=a\nCharacterProfile=body\nDodgeProfileNames=d\nDodgeProfileWeights=1.0\n\
    [Dodge Profile]\nName=d\nToggleLeftRight=true\nMinLRTimeChange=0.3\nMaxLRTimeChange=0.9\n\
    [Character Profile]\nName=Me\nMaxHealth=1\n\
    [Character Profile]\nName=body\nMaxHealth=5\nMainBBRadius=30\nMainBBHeight=60\nMaxSpeed=500\n\
    Acceleration=9000\n\
    [Map Data]\n{\"version\":\"1.0.0\",\"objects\":[\
    {\"type\":\"gameObject\",\"name\":\"SpawnPoint\",\"location\":\"0.0, 0.0, 200.0\",\
    \"rotation\":\"0.0, 0.0, 0.0\",\"scale\":\"1.0, 1.0, 1.0\",\
    \"properties\":[{\"name\":\"PermittedCharacterProfiles\",\"value\":\"Me\"}]},\
    {\"type\":\"gameObject\",\"name\":\"SpawnPoint\",\"location\":\"900.0, 0.0, 200.0\",\
    \"rotation\":\"0.0, 0.0, 0.0\",\"scale\":\"1.0, 1.0, 1.0\",\
    \"properties\":[{\"name\":\"PermittedCharacterProfiles\",\"value\":\"body\"}]},\
    {\"type\":\"brush\",\"name\":\"Default\",\"mesh\":\"Cube\",\"location\":\"-5000.0, -5000.0, 0.0\",\
    \"rotation\":\"0.0, 0.0, 0.0\",\"scale\":\"200.0, 100.0, 1.0\"}]}";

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

/// A scenario of Aimbeast is played as soon as all files are open that it needs, one after the other. Until then, the page hears which ones it still needs.
#[test]
fn files_can_follow_one_by_one() {
    let mut app = app();
    let question = Question::read(b"/api/install?id=0");
    let new = app.with(&question, |old| old.convert());
    let files = new.expect("it is converted").fresh.places();
    let mut files = files.expect("each has its place").into_iter();
    let open = |app: &mut App, (path, content): (String, Vec<u8>)| {
        let (_, name) = path.rsplit_once('/').expect("it has a folder");
        let question = [OPEN.as_bytes(), name.as_bytes(), b"\n", &content].concat();
        let answer = String::from_utf8(app.answer(&question)).expect("it is a line");
        assert!(!answer.contains("error"), "{answer}");
        name.to_owned()
    };
    open(&mut app, files.next().expect("the scenario is the first"));
    let play = |app: &mut App| ask(app, "/api/play?id=1&time=1&seed=1&convert=0");
    let start = |app: &mut App| ask(app, "/api/start?id=1&side=0&seed=1");
    for file in files {
        assert_eq!(play(&mut app)["scenes"].as_array().map(Vec::len), Some(1));
        let refused = start(&mut app)["error"].to_string();
        assert!(refused.contains("are missing"), "{refused}");
        let name = open(&mut app, file);
        let answer = start(&mut app)["error"].to_string();
        assert!(!answer.contains(&name), "{name}: {answer}");
    }
    assert_eq!(play(&mut app)["scenes"].as_array().map(Vec::len), Some(1));
    assert!(start(&mut app)["moments"].is_array());
}

/// Without a conversion, there is only the scenario, and the name of the other game.
#[test]
fn scenarios_are_shown_alone() {
    let mut app = app();
    let plan = r#"{"name":"New","changes":[]}"#;
    let questions = [
        "/api/play?id=0&time=1&convert=0".to_owned(),
        format!("/api/build?id=0&time=1&convert=0\n{plan}"),
    ];
    for (question, name) in questions.iter().zip(["Old", "New"]) {
        let pair = ask(&mut app, question);
        assert_eq!(pair["names"], serde_json::json!([name]), "{pair}");
        assert_eq!(pair["scenes"].as_array().map(Vec::len), Some(1));
        assert_eq!(pair["games"][1], "Aimbeast");
        assert_eq!(pair["report"], "");
    }
}

/// Movement can be looked at first, and is downloaded with all its files. The first bots of KovaaKs only appear by a timer that starts with the run (offset 2036
/// of the Blueprint `FPSCharacter`), so nobody is there right at its start.
#[test]
fn movement_is_downloaded() {
    let mut app = app();
    let about = "id=0&from=1&to=3&slot=0";
    let preview = ask(&mut app, &format!("/api/movement?{about}&game=1"));
    assert_eq!(preview["files"][0], "Old 1-3 s bot 1.tds", "{preview}");
    let (line, _) = fetch(&mut app, &format!("/api/export?{about}&game=1"));
    assert_eq!(line["folder"], "common/Aimbeast/Aimbeast/Trainer/Bots/TDS");
    let (line, _) = fetch(&mut app, &format!("/api/export?{about}&game=0"));
    assert_eq!(
        (&line["name"], &line["count"]),
        (&"Movement.zip".into(), &2.into())
    );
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

/// If the page wants the same run once more, one of Aimbeast goes on with the bots of the last one, and one of KovaaKs is like the first, whose bots have numbers from 0 on. After the page has loaded the scenario, both are.
#[test]
fn runs_begin_again() {
    let mut app = app();
    let play = |app: &mut App, side: usize| {
        let start = ask(app, &format!("/api/start?id=0&side={side}&seed=1"));
        let number = start["number"].as_u64().expect("it has begun");
        let turn = r#"{"until":1.0,"yaw":0,"keys":[0,0],"jumps":false}"#;
        let moments = ask(app, &format!("/api/turn?run={number}\n{turn}"));
        let last = moments.as_array().and_then(|all| all.last()).cloned();
        last.expect("something has happened")["bots"][0]["number"].as_u64()
    };
    for (side, [first, next]) in [(0, [0, 0]), (1, [1, 2])] {
        let numbers = [1, 2].map(|_| play(&mut app, side));
        assert_eq!(numbers, [Some(first), Some(next)]);
        ask(&mut app, "/api/play?id=0&time=1&convert=0");
        assert_eq!(play(&mut app, side), Some(first));
    }
}

/// Writes what the program answers to the saved questions about each case, if the variable names a folder with them. `./check --change`
/// compares that with the browser version (#3).
#[test]
fn saved_cases_are_answered() {
    let Ok(all) = std::env::var("AIMPORT_SAVE") else {
        return;
    };
    for place in std::fs::read_dir(all).expect("the folder is there") {
        let place = place.expect("it is readable").path();
        let files = std::fs::read_dir(&place).expect("it is a folder");
        let mut files: Vec<_> = files
            .map(|file| file.expect("it is readable").path())
            .collect();
        files.retain(|file| file.extension().is_some_and(|it| it == "question"));
        files.sort();
        let mut app = App::default();
        let answers = files
            .iter()
            .map(|file| app.answer(&std::fs::read(file).expect("it is readable")));
        let answers = answers.collect::<Vec<_>>().concat();
        std::fs::write(place.join("answers"), answers).expect("it can be written");
    }
}
