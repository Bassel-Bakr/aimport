//! Puts the files of a conversion into the folders of its game.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use aimport_core::games::{Game, NewScenario};
use serde::Serialize;

use super::steam::Steam;

/// The folder in the home folder of the user for files that were replaced.
const BACKUP: &str = "aimport-backup";

/// What became of an installation.
#[derive(Debug, PartialEq, Serialize)]
pub struct Outcome {
    /// The files that were written.
    written: Vec<PathBuf>,
    /// The files that are there already with something else in them, if that stopped it.
    existing: Vec<PathBuf>,
    /// The folder with the files that were replaced, if there are any.
    backup: Option<PathBuf>,
}

impl Outcome {
    /// Tells whether everything is installed.
    pub fn is_done(&self) -> bool {
        self.existing.is_empty()
    }
}

/// Returns the folder for new scenarios of a game.
pub fn scenario_folder(steam: &Steam, game: &dyn Game) -> PathBuf {
    let folders = game.scenario_folders();
    steam
        .of(game)
        .join(folders.first().copied().unwrap_or_default())
}

/// Returns where the files of a new scenario belong, if its game is on this computer.
pub fn places(
    steam: &Steam,
    game: &dyn Game,
    name: &str,
    files: NewScenario,
) -> Result<Vec<(PathBuf, Vec<u8>)>, String> {
    if !steam.has(game) {
        return Err(format!("{} is not installed", game.name()));
    }
    let scenario = format!("{name}.{}", game.extension());
    let scenario = scenario_folder(steam, game).join(scenario);
    let root = steam
        .of(game)
        .join(game.installed_folder().unwrap_or_default());
    let parts = files.parts.into_iter().map(|part| {
        let folder = game.folder_of(part.extension);
        let folder = folder.ok_or_else(|| format!("no folder is known for {}", part.extension))?;
        Ok((root.join(folder).join(part.file_name()), part.content))
    });
    std::iter::once(Ok((scenario, files.content)))
        .chain(parts)
        .collect()
}

/// Writes files into the folders of games that are there. If some exist with something else in them, nothing
/// happens unless they may be replaced, and then they are copied to a new folder first.
pub fn install(
    steam: &Steam,
    files: Vec<(PathBuf, Vec<u8>)>,
    replaces: bool,
) -> Result<Outcome, String> {
    let home = std::env::home_dir().ok_or("there is no home folder for replaced files")?;
    let time = SystemTime::now().duration_since(UNIX_EPOCH);
    let time = time.map_or(0, |time| time.as_secs());
    write(
        steam,
        files,
        replaces,
        &home.join(BACKUP).join(time.to_string()),
    )
}

/// Writes files like [`install`], with a folder for those that are replaced.
fn write(
    steam: &Steam,
    files: Vec<(PathBuf, Vec<u8>)>,
    replaces: bool,
    backup: &Path,
) -> Result<Outcome, String> {
    let describe = |path: &Path, error| format!("{}: {error}", path.display());
    let differs = |path: &Path, content: &[u8]| fs::read(path).is_ok_and(|old| old != content);
    let existing = files
        .iter()
        .filter(|(path, content)| differs(path, content));
    let existing: Vec<_> = existing.map(|(path, _)| path.clone()).collect();
    if !existing.is_empty() && !replaces {
        return Ok(Outcome {
            written: Vec::new(),
            existing,
            backup: None,
        });
    }
    for path in &existing {
        let kept = backup.join(steam.inside(path));
        let folder = kept.parent().unwrap_or(backup);
        fs::create_dir_all(folder).map_err(|error| describe(folder, error))?;
        fs::copy(path, &kept).map_err(|error| describe(&kept, error))?;
    }
    for (path, content) in &files {
        let folder = path.parent().unwrap_or(path);
        fs::create_dir_all(folder).map_err(|error| describe(folder, error))?;
        fs::write(path, content).map_err(|error| describe(path, error))?;
    }
    Ok(Outcome {
        written: files.into_iter().map(|(path, _)| path).collect(),
        backup: (!existing.is_empty()).then(|| backup.to_owned()),
        existing: Vec::new(),
    })
}

/// Tests for the installation.
#[cfg(test)]
mod tests {
    use super::*;

    /// Files are only replaced if that is wanted, and the old ones are kept.
    #[test]
    fn replaced_files_are_kept() {
        let root = std::env::temp_dir().join(format!("aimport-install-{}", std::process::id()));
        let (library, backup) = (root.join("steamapps"), root.join("backup"));
        let folder = library.join("Bots");
        fs::create_dir_all(&folder).expect("the folder is new");
        let steam = Steam::at(&library);
        let [same, other] = ["same.bot", "other.bot"].map(|it| folder.join(it));
        let new = library.join("Scenarios/new.scen");
        fs::write(&same, "1").expect("the folder is there");
        fs::write(&other, "old").expect("the folder is there");
        let files = || {
            let files = [(&same, "1"), (&other, "2"), (&new, "3")];
            let files = files.map(|(path, text)| (path.clone(), text.as_bytes().to_vec()));
            files.to_vec()
        };
        let refused = write(&steam, files(), false, &backup).expect("the files can be read");
        assert!(!refused.is_done());
        assert_eq!(refused.existing, std::slice::from_ref(&other));
        assert_eq!(fs::read(&other).expect("it is still there"), b"old");
        assert!(!new.exists());
        let done = write(&steam, files(), true, &backup).expect("the files can be written");
        assert!(done.is_done());
        assert_eq!(done.backup.as_ref(), Some(&backup));
        assert_eq!(fs::read(&other).expect("it is there"), b"2");
        assert_eq!(fs::read(&new).expect("it is there"), b"3");
        assert_eq!(
            fs::read(backup.join("Bots/other.bot")).expect("it is kept"),
            b"old"
        );
        assert!(!backup.join("Bots/same.bot").exists());
        fs::remove_dir_all(&root).expect("only this test uses the folder");
    }
}
