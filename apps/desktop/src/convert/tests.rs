//! Tests for writing files.

use super::*;

/// A write that fails halfway leaves no file.
#[test]
fn create_removes_an_incomplete_file() {
    let name = format!("aimport-incomplete-{}.scen", std::process::id());
    let path = std::env::temp_dir().join(name);
    let result = create(&path, |file| {
        file.write_all(b"half")?;
        Err(io::Error::other("the disk is full"))
    });
    let error = result.expect_err("the write fails");
    assert!(error.ends_with("the disk is full"), "{error}");
    assert!(!path.exists());
}

/// A file that cannot be written leaves none of the others.
#[test]
fn create_all_writes_all_files_or_none() {
    let folder = format!("aimport-all-or-none-{}", std::process::id());
    let folder = std::env::temp_dir().join(folder);
    fs::create_dir(&folder).expect("the folder is new");
    let first = folder.join("a.bot");
    let missing = folder.join("missing").join("b.scen");
    let files = [(first.clone(), vec![1]), (missing, vec![2])];
    create_all(&files).expect_err("the folder is missing");
    assert!(!first.exists());
    let existing = folder.join("c.scen");
    fs::write(&existing, "old").expect("the folder exists");
    let files = [(first.clone(), vec![1]), (existing.clone(), vec![2])];
    let error = create_all(&files).expect_err("the last file exists");
    assert!(
        error.ends_with("c.scen: the file exists already"),
        "{error}"
    );
    assert!(!first.exists());
    assert_eq!(fs::read(&existing).expect("the file stays"), b"old");
    fs::remove_dir_all(&folder).expect("only this test uses the folder");
}
