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
