//! Plays small scenarios of our own, one for each behaviour (docs/tests.md).

mod case;
mod claims;
mod conversion;
mod files;
#[path = "../common/lift.rs"]
mod lift;
mod story;

use case::{Case, State};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

/// The variable that lets the runner write what comes out.
const RECORD: &str = "AIMPORT_RECORD";

/// The variable with a part of the names of the only cases that are played.
const ONLY: &str = "AIMPORT_ONLY";

/// The variable that names a folder for the questions about all cases.
const SAVE: &str = "AIMPORT_SAVE";

/// What is asked about each case: how both versions play, and the files of the conversion.
const ASKED: [&str; 2] = ["/api/play?id=0&time=10&seed=1", "/api/install?id=0"];

/// Lists all cases below a folder.
fn list(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("the folder is there") {
        let path = entry.expect("the folder is readable").path();
        if path.is_dir() {
            list(&path, found);
        } else if path.extension().is_some_and(|it| it == "json") {
            found.push(path);
        }
    }
}

/// Returns the first line in which two texts differ, with both.
fn difference(old: &str, new: &str) -> Option<String> {
    let count = old.lines().count().max(new.lines().count());
    let line = |text: &str, index| text.lines().nth(index).unwrap_or("nothing").to_owned();
    (0..count)
        .map(|index| [line(old, index), line(new, index)])
        .find(|[old, new]| old != new)
        .map(|[old, new]| format!("was: {old}\n    is:  {new}"))
}

/// Writes what came out into the file beside a case, if somebody wants that.
fn record(path: &Path, story: &str) -> Result<(), String> {
    if std::env::var_os(RECORD).is_none() {
        return Ok(());
    }
    let written = fs::write(path.with_extension("txt"), story);
    written.map_err(|error| error.to_string())
}

/// Compares what came out with the file beside a case.
fn compare(path: &Path, story: &str) -> Result<(), String> {
    let old = fs::read_to_string(path.with_extension("txt"))
        .map_err(|_| "nothing is recorded".to_owned())?;
    match difference(&old.replace("\r\n", "\n"), story) {
        Some(difference) => Err(format!("the run has changed\n    {difference}")),
        None => Ok(()),
    }
}

/// Writes what somebody asks the browser version about a case into a folder, if the variable names one (docs/checks.md).
fn save(path: &Path, case: &Case, files: &files::Files) -> Result<(), String> {
    let Ok(all) = std::env::var(SAVE) else {
        return Ok(());
    };
    let group = path.parent().and_then(Path::file_name).unwrap_or_default();
    let name = path.file_stem().unwrap_or_default();
    let place = Path::new(&all).join([group, name].join("-".as_ref()));
    let scenario = format!("File.{}", case.trainer().extension());
    let opened = [(&scenario, &files.scenario)];
    let opened = opened.into_iter().chain(&files.parts);
    let open = opened
        .map(|(name, content)| [b"/api/open?name=", name.as_bytes(), b"\n", content].concat());
    let ask = ASKED.iter().map(|question| question.as_bytes().to_vec());
    fs::create_dir_all(&place).map_err(|error| error.to_string())?;
    for (number, question) in open.chain(ask).enumerate() {
        let file = place.join(format!("{number:03}.question"));
        fs::write(file, question).map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// Checks a case and returns its state.
fn check(path: &Path) -> Result<State, String> {
    let text = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let case: Case = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    case.check()?;
    let file = files::write(&case);
    save(path, &case, &file)?;
    let run = story::play(case.trainer(), &file, &case);
    let mut story = story::tell(&run);
    let mut wrong = claims::broken(&case.expects, &run);
    if let Some(conversion) = &case.conversion {
        let (more, broken) = conversion::check(&case, conversion, &file, &run);
        story.push_str(&more);
        wrong.extend(broken);
    }
    record(path, &story)?;
    let is_known = case.state == State::Suspicious;
    if is_known && wrong.is_empty() {
        return Err("it does what it should now. FIX: it is not suspicious any more".to_owned());
    }
    if !is_known && !wrong.is_empty() {
        return Err(wrong.join("\n  "));
    }
    compare(path, &story)?;
    Ok(case.state)
}

/// Each case gives what it should, and the same as when it was recorded.
#[test]
fn cases_come_out_as_they_should() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("cases");
    let mut paths = Vec::new();
    list(&folder, &mut paths);
    paths.sort();
    let name = |path: &Path| {
        let name = path
            .strip_prefix(&folder)
            .unwrap_or(path)
            .with_extension("");
        name.to_string_lossy().replace('\\', "/")
    };
    if let Ok(only) = std::env::var(ONLY) {
        paths.retain(|path| name(path).contains(&only));
    }
    let (next, found) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    let work = || {
        while let Some(path) = paths.get(next.fetch_add(1, Ordering::Relaxed)) {
            let result = check(path);
            found
                .lock()
                .expect("nobody fails")
                .push((name(path), result));
        }
    };
    let workers = thread::available_parallelism().map_or(1, usize::from);
    thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(work);
        }
    });
    let mut found = found.into_inner().expect("nobody fails");
    found.sort_by(|(one, _), (other, _)| one.cmp(other));
    for state in [State::FromTheGame, State::Unchecked, State::Suspicious] {
        let count = found.iter().filter(|(_, it)| *it == Ok(state)).count();
        println!("{state:?}: {count}");
    }
    let wrong = found.iter().filter_map(|(name, result)| {
        let error = result.as_ref().err()?;
        Some(format!("{name}\n  {error}"))
    });
    let wrong: Vec<_> = wrong.collect();
    assert!(
        wrong.is_empty() && !found.is_empty(),
        "{} of {} cases:\n{}",
        wrong.len(),
        found.len(),
        wrong.join("\n")
    );
}
