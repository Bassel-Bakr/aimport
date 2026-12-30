//! Tests for saved movement.

use super::*;
use contracts::choices::Choices;
use contracts::trainer::FileName;

/// A scenario with a bot that turns around every half second. It has a team and a number of lives, because KovaaKs makes no bot for which one of these lists has
/// no entry (0x1411df3c0), and the scale of its map, without which that is 0 (0x140d214d0).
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

/// Returns the scenario with a bot that never presses a key. Without a movement profile, it would have the usual one of the game, which moves it to all sides.
fn idle() -> String {
    let still = "ToggleLeftRight=false\nToggleForwardBack=false\nMinTargetDistance=0\nMaxTargetDistance=100000\n";
    TEXT.replace("ToggleLeftRight=true\n", still)
}

/// Saves a movement of the usual scenario with some numbers of the page.
fn save(numbers: &[(&str, f64)]) -> Result<Movement, String> {
    save_from(TEXT, numbers)
}

/// Saves a movement of a scenario with some numbers of the page.
fn save_from(text: &str, numbers: &[(&str, f64)]) -> Result<Movement, String> {
    with(text, numbers, |old, stretch| old.movement(None, stretch))
}

/// Does something with a scenario and the stretch that some numbers of the page say, in a run with even frames, so that chance does not count.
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
        choices: Choices::default(),
    };
    let number = |name: &str| {
        let found = numbers.iter().find(|(own, _)| *own == name);
        found.map(|(_, number)| *number)
    };
    let mut stretch = Stretch::read(number)?;
    stretch.wish.is_uneven = false;
    work(&old, &stretch)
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
    let text = idle();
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

/// A bot that is not there and a stretch without a length are refused.
#[test]
fn stretches_need_a_bot() {
    for numbers in [
        [("from", 1.0), ("to", 4.0), ("slot", 1.0)],
        [("from", 4.0), ("to", 4.0), ("slot", 0.0)],
    ] {
        assert!(save(&numbers).is_err(), "{numbers:?}");
    }
}

/// The first bot only appears a moment after the start (offset 2036 of the Blueprint `FPSCharacter`), so its movement begins there. With a life, it also ends when the
/// bot dies. The names of the files and what somebody reads first say so.
#[test]
fn stretches_begin_and_end_with_the_bot() {
    let begins = "the bot only appears after ";
    let ends = "the bot dies or is somewhere else after ";
    for (life, reasons) in [(None, &[begins][..]), (Some(2.0), &[begins, ends])] {
        let life = life.map(|life| ("life", life));
        let numbers: Vec<_> = [("from", 0.0), ("to", 4.0)]
            .into_iter()
            .chain(life)
            .collect();
        let preview = save(&numbers).expect("the bot is there").preview();
        let times: Vec<_> = preview
            .losses
            .iter()
            .zip(reasons)
            .map(|(found, reason)| {
                let time = found
                    .strip_prefix(reason)
                    .and_then(|rest| rest.split_once(" s,"));
                time.expect("the reason has a time").0.to_owned()
            })
            .collect();
        assert_eq!(times.len(), reasons.len(), "{:?}", preview.losses);
        let end = times
            .get(1)
            .map_or("4", String::as_str)
            .trim_end_matches(".0");
        let name = format!("Old {}-{end} s bot 1.", times[0].trim_end_matches(".0"));
        assert!(
            preview.files.iter().all(|file| file.starts_with(&name)),
            "{name} {:?}",
            preview.files
        );
        let path =
            with(TEXT, &numbers, |old, stretch| old.path(None, stretch)).expect("the bot moves");
        assert_eq!(path.parts.len(), reasons.len());
    }
    assert!(
        save(&[("from", 1.0), ("to", 4.0)])
            .expect("the bot is there")
            .limits
            .is_empty()
    );
}

/// How far a bot may be beside its path, in cm. In 40 stretches, that was 16 to 49, and 29 in the middle.
const BESIDE: f64 = 40.0;

/// A stretch becomes a path with the turns of the bot, and the bot of the copy follows it, about as well as the ten looks of
/// the game each second let it.
#[test]
fn stretches_become_paths() {
    let numbers = [("from", 1.0), ("to", 4.0), ("back", 1.0)];
    let path = with(TEXT, &numbers, |old, stretch| old.path(None, stretch));
    let Course {
        change: path,
        beside,
        parts,
        is_old,
    } = path.expect("the bot moves");
    assert!(parts.is_empty(), "{parts:?}");
    assert!(beside < BESIDE && !is_old, "{beside}");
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
    let text = idle();
    let stretch = [("from", 1.0), ("to", 4.0)];
    let error = with(&text, &stretch, |old, stretch| old.path(None, stretch)).err();
    assert_eq!(error.as_deref(), Some(STILL));
}

/// A path in an old map comes with the update that it needs. How far it is beside the movement is up to chance, so the middle of several stretches counts.
#[test]
fn old_maps_are_updated_for_paths() {
    let (settings, _) = TEXT.split_once("[Map Data]").expect("it has a map");
    let spawn = |x, teams: &str| {
        format!(
            "\tentity\n\t\ttype PlayerSpawn\n\t\tVector3 position 0 200 {x}\n\t\tBool8 {teams} 0\n"
        )
    };
    let [player, bots] = [spawn(0, "teamB"), spawn(900, "teamA")];
    let settings = settings
        .replace("BotTeams=0", "BotTeams=2")
        .replace("m.json", "m.map\nPlayerTeam=1");
    let corners = [-50, 0].map(|y| {
        [[-9000, -9000], [9000, -9000], [-9000, 9000], [9000, 9000]]
            .map(|[x, z]| format!("\t\t\t{x} {y} {z}\n"))
            .concat()
    });
    let faces = [
        "0 1 3 2", "4 6 7 5", "0 4 5 1", "1 5 7 3", "3 7 6 2", "2 6 4 0",
    ];
    let faces = faces.map(|corners| format!("\t\t\t0.0 0.0 1.0 1.0 0.0 {corners} 0x00000000 \n"));
    let floor = format!(
        "\tbrush\n\t\tvertices\n{}\t\tfaces\n{}",
        corners.concat(),
        faces.concat()
    );
    let old = format!("{settings}[Map Data]\nreflex map version 8\nglobal\n{floor}{player}{bots}");
    let mut beside = [0.0, 1.0, 2.0, 3.0, 4.0].map(|from| {
        let numbers = [("from", from), ("to", from + 3.0), ("back", 1.0)];
        let path = with(&old, &numbers, |old, stretch| old.path(None, stretch));
        let path = path.expect("the bot moves");
        assert!(path.is_old, "{path:?}");
        path.beside
    });
    beside.sort_by(f64::total_cmp);
    assert!(beside[2] < BESIDE, "{beside:?}");
}

/// A fast bot goes far past its waypoints before the game notices, and the path says how far that is beside it.
#[test]
fn paths_tell_how_well_they_work() {
    let text = TEXT.replace("MaxSpeed=500", "MaxSpeed=2500");
    let path = with(&text, &[("from", 1.0), ("to", 4.0)], |old, stretch| {
        old.path(None, stretch)
    });
    let beside = path.expect("the bot moves").beside;
    assert!(beside > 30.0, "{beside}");
}
