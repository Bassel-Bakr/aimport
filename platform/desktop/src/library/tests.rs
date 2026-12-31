//! Tests for the folders.

use super::*;
use convert::find;

/// A file that is in several folders comes from the nearest one.
#[test]
fn nearest_files_are_found() {
    let game = find("scen").expect("the game is known");
    let root = std::env::temp_dir().join(format!("aimport-library-{}", std::process::id()));
    let steam = root.join("SteamApps");
    let scenario = steam.join("workshop/content/1/2/A.scen");
    let installed = steam.join(game.installed_folder().expect("Steam has the game"));
    let other = root.join("other");
    let places = [
        installed.join("Weapons"),
        other.join("Weapons"),
        other.clone(),
        steam.join("workshop/content/1/Weapons"),
        steam.join("workshop/content/1/2"),
    ];
    let library = Library::new(game, &scenario, Some(&other));
    let name = FileName::new("B", "weap").expect("the name is valid");
    assert_eq!(library.find(&name), None);
    for (index, place) in (0..).zip(&places) {
        fs::create_dir_all(place).expect("the folder is new");
        fs::write(place.join("B.weap"), [index]).expect("the folder is there");
        let expected = if index == 2 { 1 } else { index };
        assert_eq!(library.find(&name), Some(vec![expected]));
    }
    let outside = Library::new(game, &root.join("x/A.scen"), None);
    assert_eq!(outside.find(&name), None);
    fs::remove_dir_all(&root).expect("only this test uses the folder");
}

/// Only a run that somebody plays looks for names with folders before them, in the folder for files of their kind. A run of a scenario of the workshop only gets files that are beside it (`Load Scenario Data From
/// Custom` and `Load Scenario Data From Folder` in `Aimbeast_Functions_Lib`).
#[test]
fn runs_find_files_like_the_game() {
    let game = find("scen").expect("the game is known");
    let root = std::env::temp_dir().join(format!("aimport-runs-{}", std::process::id()));
    let steam = root.join("SteamApps");
    let trainer = steam.join(game.installed_folder().expect("Steam has the game"));
    let item = steam.join("workshop/content/1/2");
    let files = [
        trainer.join("Weapons/Own.weap"),
        trainer.join("Weapons/more/Deep.weap"),
        trainer.join("Bots/more/Lost.weap"),
        item.join("Its.weap"),
        item.join("more/Beside.weap"),
    ];
    for file in &files {
        fs::create_dir_all(file.parent().expect("it is in a folder")).expect("it is new");
        fs::write(file, []).expect("the folder is there");
    }
    let names = ["Own", "more/Deep", "more/Lost", "Its", "more/Beside"];
    let found = |library: Library| {
        names.map(|name| {
            let name = FileName::inside(name, "weap").expect("the name is valid");
            library.find(&name).is_some()
        })
    };
    let [own, shared] = [trainer.join("Scenarios/A.scen"), item.join("A.scen")];
    let library = |path| Library::new(game, path, None);
    let cases = [
        (library(&own), [true, false, false, false, false]),
        (library(&shared), [true, false, false, true, false]),
        (
            library(&own).for_run(game, false),
            [true, true, false, false, false],
        ),
        (
            library(&shared).for_run(game, true),
            [false, false, false, true, true],
        ),
        (
            library(&shared).for_run(game, false),
            [true, true, false, true, false],
        ),
    ];
    for (index, (library, expected)) in cases.into_iter().enumerate() {
        assert_eq!(found(library), expected, "{index}");
    }
    fs::remove_dir_all(&root).expect("only this test uses the folder");
}
