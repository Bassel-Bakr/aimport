//! Tests for the installation.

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
