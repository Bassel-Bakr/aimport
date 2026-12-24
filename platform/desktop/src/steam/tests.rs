//! Tests for the libraries.

use super::*;
use convert::find;

/// Games are found on different drives, and where Steam has installed them rather than where files are left.
#[test]
fn games_have_their_own_libraries() {
    let root = std::env::temp_dir().join(format!("aimport-steam-{}", std::process::id()));
    let [main, second, third] = ["Steam", "Second", "Third"].map(|name| root.join(name));
    let [one, other] = ["sce", "scen"].map(|it| find(it).expect("the game is known"));
    let inner = |library: &Path| library.join(GAMES_FOLDER);
    let places = [(&main, one), (&second, one), (&third, other)];
    for (library, game) in places {
        let folder = inner(library).join(folder_of(game));
        fs::create_dir_all(folder).expect("the folder is new");
    }
    let line = |library: &Path| {
        let path = library.to_string_lossy().replace('\\', r"\\");
        format!("\t\t\"path\"\t\t\"{path}\"\n\t\t\"label\"\t\t\"\"\n")
    };
    let list: String = [&main, &second, &third].map(|it| line(it)).concat();
    fs::write(inner(&main).join(LIBRARIES), list).expect("the folder is there");
    let steam = Steam::at(&main);
    assert_eq!(steam, Steam::at(&inner(&main)));
    assert_eq!(steam.folders, [&main, &second, &third].map(|it| inner(it)));
    assert_eq!(steam.of(one), inner(&main));
    assert_eq!(steam.of(other), inner(&third));
    let manifest = manifest(one).expect("the game has a number");
    fs::write(inner(&second).join(manifest), "").expect("the folder is there");
    assert_eq!(steam.of(one), inner(&second));
    assert_eq!(steam.inside(&inner(&third).join("a/b")), Path::new("a/b"));
    let single = Steam::at(&second);
    assert!(single.has(one) && !single.has(other));
    fs::remove_dir_all(&root).expect("only this test uses the folder");
}

/// The folder of Steam is in the answer of the registry, also if it has spaces.
#[test]
fn answers_of_the_registry_are_read() {
    let answer = "\r\nHKEY_CURRENT_USER\\Software\\Valve\\Steam\r\n    SteamPath    REG_SZ    e:/my games/steam\r\n\r\n";
    let found = value_of(answer, "SteamPath");
    assert_eq!(found, Some(PathBuf::from("e:/my games/steam")));
    assert_eq!(value_of("ERROR: not found", "SteamPath"), None);
}
