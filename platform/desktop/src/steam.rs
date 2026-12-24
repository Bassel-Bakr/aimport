//! Finds the games in the Steam libraries of this computer.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{fmt, fs};

use aimport_core::contracts::trainer::Trainer;

/// The folder of Steam on most computers.
const USUAL: &str = "C:/Program Files (x86)/Steam";

/// Name of the folder that has all games and workshop items of a library.
const GAMES_FOLDER: &str = "steamapps";

/// The file of Steam that lists all libraries.
const LIBRARIES: &str = "libraryfolders.vdf";

/// Where the registry of Windows has the folder of Steam: the key and the name of the value.
const REGISTRY: [&str; 2] = [r"HKCU\Software\Valve\Steam", "SteamPath"];

/// The Steam libraries of a computer.
#[derive(Debug, PartialEq)]
pub struct Steam {
    /// The `steamapps` folder of each one. There is at least one.
    folders: Vec<PathBuf>,
}

impl Steam {
    /// Finds all libraries of this computer.
    pub fn find() -> Self {
        let folder = registered().filter(|folder| folder.is_dir());
        Self::at(&folder.unwrap_or_else(|| PathBuf::from(USUAL)))
    }

    /// Finds the library in a folder, and all others if it is the one of Steam itself. It may also be the
    /// `steamapps` folder.
    pub fn at(folder: &Path) -> Self {
        let inner = folder.join(GAMES_FOLDER);
        let first = if inner.is_dir() {
            inner
        } else {
            folder.to_owned()
        };
        let list = fs::read_to_string(first.join(LIBRARIES)).unwrap_or_default();
        let others = listed(&list).map(|library| library.join(GAMES_FOLDER));
        let others: Vec<_> = others.filter(|other| !is_same(other, &first)).collect();
        Self {
            folders: [vec![first], others].concat(),
        }
    }

    /// Returns the `steamapps` folder that has a game, or the first one if there is none.
    pub fn of(&self, game: &dyn Trainer) -> &Path {
        let has_game = |folder: &&PathBuf| {
            let manifest = manifest(game);
            manifest.is_some_and(|manifest| folder.join(manifest).is_file())
        };
        let has_folder = |folder: &&PathBuf| is_there(folder, game);
        let mut folders = self.folders.iter();
        let found = folders.clone().find(has_game);
        let found = found.or_else(|| folders.find(has_folder));
        found.unwrap_or(&self.folders[0])
    }

    /// Tells whether a game is on this computer.
    pub fn has(&self, game: &dyn Trainer) -> bool {
        is_there(self.of(game), game)
    }

    /// Returns a path as it is inside of its library.
    pub fn inside<'a>(&self, path: &'a Path) -> &'a Path {
        let mut folders = self.folders.iter();
        let inside = folders.find_map(|folder| path.strip_prefix(folder).ok());
        inside.unwrap_or(path)
    }
}

/// Writes the folders of the libraries.
impl fmt::Display for Steam {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let folders = self.folders.iter().map(|folder| folder.to_string_lossy());
        f.write_str(&folders.collect::<Vec<_>>().join(", "))
    }
}

/// Tells whether a library has the folder of a game.
fn is_there(library: &Path, game: &dyn Trainer) -> bool {
    library.join(folder_of(game)).is_dir()
}

/// Returns the folder of a game in a library, such as `common/Aimbeast`.
fn folder_of(game: &dyn Trainer) -> PathBuf {
    let scenarios = game.scenario_folders().first().copied();
    let parts = Path::new(scenarios.unwrap_or_default()).components();
    parts.take(2).collect()
}

/// Returns the name of the file that a library has while a game is installed in it. The folder of the workshop is
/// named after the number of the game.
fn manifest(game: &dyn Trainer) -> Option<String> {
    let workshop = game.scenario_folders().get(1)?;
    let (_, number) = workshop.rsplit_once('/')?;
    Some(format!("appmanifest_{number}.acf"))
}

/// Tells whether two paths are the same folder.
fn is_same(one: &Path, other: &Path) -> bool {
    let [one, other] = [one, other].map(fs::canonicalize);
    one.is_ok_and(|one| other.is_ok_and(|other| one == other))
}

/// Returns the folders of the libraries in the list of Steam.
fn listed(list: &str) -> impl Iterator<Item = PathBuf> {
    list.lines().filter_map(|line| {
        let value = line.trim().strip_prefix("\"path\"")?.trim();
        let value = value.strip_prefix('"')?.strip_suffix('"')?;
        Some(PathBuf::from(value.replace(r"\\", r"\")))
    })
}

/// Asks the registry of Windows for the folder of Steam.
fn registered() -> Option<PathBuf> {
    let [key, name] = REGISTRY;
    let output = Command::new("reg")
        .args(["query", key, "/v", name])
        .output();
    value_of(&String::from_utf8_lossy(&output.ok()?.stdout), name)
}

/// Finds a text in the answer of the registry.
fn value_of(answer: &str, name: &str) -> Option<PathBuf> {
    let mut lines = answer.lines();
    lines.find_map(|line| {
        let rest = line.trim().strip_prefix(name)?.trim();
        let value = rest.strip_prefix("REG_SZ")?.trim();
        (!value.is_empty()).then(|| PathBuf::from(value))
    })
}

/// Tests for the libraries.
#[cfg(test)]
mod tests {
    use super::*;
    use aimport_core::convert::find;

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
}
