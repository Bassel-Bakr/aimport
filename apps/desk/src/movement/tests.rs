//! Tests for saved movement.

use super::*;
use contracts::trainer::FileName;

/// A scenario with a bot that turns around every half second.
const TEXT: &str = "Name=Old\nTimelimit=60\nPlayerProfile=Me\nAddedBots=a.bot\nMapName=m.json\n\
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

/// Saves a movement of the usual scenario with some numbers of the page.
fn save(numbers: &[(&str, f64)]) -> Result<Movement, String> {
    save_from(TEXT, numbers)
}

/// Saves a movement of a scenario with some numbers of the page.
fn save_from(text: &str, numbers: &[(&str, f64)]) -> Result<Movement, String> {
    with(text, numbers, |old, stretch| old.movement(None, stretch))
}

/// Does something with a scenario and the stretch that some numbers of the page say.
fn with<T>(
    text: &str,
    numbers: &[(&str, f64)],
    work: impl FnOnce(&Old, &Stretch) -> Result<T, String>,
) -> Result<T, String> {
    let find = |_: &FileName| None;
    let installed = |_: &'static dyn Trainer, _: &FileName| None;
    let old = Old {
        game: convert::find("sce").expect("the game is known"),
        name: "Old",
        content: text.as_bytes(),
        find: &find,
        installed: &installed,
        uses_recordings: false,
    };
    let number = |name: &str| {
        let found = numbers.iter().find(|(own, _)| *own == name);
        found.map(|(_, number)| *number)
    };
    work(&old, &Stretch::read(number)?)
}

/// A movement can be saved for both games, from the scenario and from its conversion.
#[test]
fn stretches_are_saved_for_both_games() {
    for side in [0.0, 1.0] {
        let files = |game, count| {
            let numbers = [
                ("from", 1.0),
                ("to", 4.0),
                ("side", side),
                ("game", game),
                ("count", count),
            ];
            let movement = save(&numbers).unwrap_or_else(|error| panic!("{side} {game}: {error}"));
            movement.preview().files
        };
        assert_eq!(files(0.0, 3.0).len(), 6);
        let single = files(1.0, 1.0);
        assert!(single[0].ends_with(" 1-4 s bot 1.tds"), "{single:?}");
        let several = files(1.0, 3.0);
        assert!(several[2].ends_with(" 1-4 s bot 1 3.tds"), "{several:?}");
    }
}

/// Places can be saved for KovaaKs, and the other game says that it has none.
#[test]
fn places_are_saved_for_one_game() {
    let stretch = [("from", 1.0), ("to", 4.0), ("places", 1.0), ("back", 1.0)];
    let movement = save(&stretch).expect("the bot is there");
    assert_eq!(movement.preview().files.len(), 2);
    let numbers = [("from", 1.0), ("to", 4.0), ("places", 1.0), ("game", 1.0)];
    let error = save(&numbers).err().expect("there is no such file");
    assert!(error.contains("no places"), "{error}");
}

/// A bot that never presses a key only has places.
#[test]
fn keys_need_a_press() {
    let text = TEXT.replace("DodgeProfileNames=d\nDodgeProfileWeights=1.0\n", "");
    let stretch = [("from", 1.0), ("to", 4.0)];
    let error = save_from(&text, &stretch).err();
    assert_eq!(error.as_deref(), Some(KEYLESS));
    let places = [("from", 1.0), ("to", 4.0), ("places", 1.0)];
    assert!(save_from(&text, &places).is_ok());
}

/// The files belong into the folders of their game.
#[test]
fn files_have_their_places() {
    let movement = save(&[("from", 1.0), ("to", 4.0)]).expect("the bot is there");
    let places = movement.places().expect("the folders are known");
    let paths: Vec<_> = places.iter().map(|(path, _)| path.as_str()).collect();
    let folder = "common/FPSAimTrainer/FPSAimTrainer/Saved/SaveGames";
    let expected = [
        format!("{folder}/Playbacks/Old 1-4 s bot 1.plbck"),
        format!("{folder}/Dodge/Old 1-4 s bot 1.dodge"),
    ];
    assert_eq!(paths, expected);
}

/// A bot that dies within the stretch, one that is not there, and a stretch without a length are refused.
#[test]
fn stretches_need_a_bot() {
    for numbers in [
        [("from", 1.0), ("to", 4.0), ("life", 2.0)],
        [("from", 1.0), ("to", 4.0), ("slot", 1.0)],
        [("from", 4.0), ("to", 4.0), ("slot", 0.0)],
    ] {
        assert!(save(&numbers).is_err(), "{numbers:?}");
    }
}

/// A stretch becomes a path with the turns of the bot, and the bot of the copy follows it.
#[test]
fn stretches_become_paths() {
    let numbers = [("from", 1.0), ("to", 4.0), ("back", 1.0)];
    let path = with(TEXT, &numbers, |old, stretch| old.path(None, stretch));
    let Course {
        change: path,
        beside,
        is_old,
    } = path.expect("the bot moves");
    assert!(beside < 10.0 && !is_old, "{beside}");
    let Change::Path { bot, points, speed } = &path else {
        panic!("{path:?}");
    };
    assert_eq!(bot, "a");
    assert!((3..200).contains(&points.len()), "{points:?}");
    assert!((400.0..=500.0).contains(speed), "{speed}");
    let sides = points.iter().map(|[_, y, _]| *y);
    let ends = [
        sides.clone().fold(f64::MAX, f64::min),
        sides.fold(f64::MIN, f64::max),
    ];
    let plan = Plan {
        name: "New".to_owned(),
        changes: vec![path.clone()],
    };
    let again = with(TEXT, &numbers, |old, stretch| {
        old.path(Some(&plan), stretch)
    });
    let again = again.expect("the bot moves").change;
    let Change::Path { points, .. } = &again else {
        panic!("{again:?}");
    };
    let is_within = |y: f64| y > ends[0] - 5.0 && y < ends[1] + 5.0;
    assert!(
        points.iter().all(|[_, y, _]| is_within(*y)),
        "{points:?} {ends:?}"
    );
}

/// A bot that stands still has no path.
#[test]
fn paths_need_a_way() {
    let text = TEXT.replace("DodgeProfileNames=d\nDodgeProfileWeights=1.0\n", "");
    let stretch = [("from", 1.0), ("to", 4.0)];
    let error = with(&text, &stretch, |old, stretch| old.path(None, stretch)).err();
    assert_eq!(error.as_deref(), Some(STILL));
}

/// A path in an old map comes with the update that it needs.
#[test]
fn old_maps_are_updated_for_paths() {
    let (settings, _) = TEXT.split_once("[Map Data]").expect("it has a map");
    let spawn = |x, teams: &str| {
        format!(
            "\tentity\n\t\ttype PlayerSpawn\n\t\tVector3 position 0 200 {x}\n\t\tBool8 {teams} 0\n"
        )
    };
    let [player, bots] = [spawn(0, "teamB"), spawn(900, "teamA")];
    let settings = settings.replace("m.json", "m.map\nPlayerTeam=1\nBotTeams=2");
    let corners = [-50, 0].map(|y| {
        [[-9000, -9000], [9000, -9000], [-9000, 9000], [9000, 9000]]
            .map(|[x, z]| format!("\t\t\t{x} {y} {z}\n"))
            .concat()
    });
    let floor = format!("\tbrush\n\t\tvertices\n{}\t\tfaces\n", corners.concat());
    let old = format!("{settings}[Map Data]\nreflex map version 8\nglobal\n{floor}{player}{bots}");
    let numbers = [("from", 1.0), ("to", 4.0), ("back", 1.0)];
    let path = with(&old, &numbers, |old, stretch| old.path(None, stretch));
    let path = path.expect("the bot moves");
    assert!(path.is_old && path.beside < 10.0, "{path:?}");
}

/// A body that is too high to fly along waypoints stays at one height, and the path says how far that is beside it.
#[test]
fn paths_tell_how_well_they_work() {
    let text = TEXT.replace("MainBBHeight=60", "MainBBHeight=300");
    let text = text.replace(
        "ToggleLeftRight=true",
        "ToggleLeftRight=true\nJumpFrequency=0.5\nMinJumpTime=0.1\nMaxJumpTime=0.2",
    );
    let text = text.replace(
        "MaxSpeed=500",
        "MaxSpeed=500\nGravity=3\nJumpVelocityMin=800\nJumpVelocityMax=800",
    );
    let path = with(&text, &[("from", 1.0), ("to", 4.0)], |old, stretch| {
        old.path(None, stretch)
    });
    let beside = path.expect("the bot moves").beside;
    assert!(beside > 30.0, "{beside}");
}
