//! The `convert-all` subcommand.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, Sender};
use std::{fs, iter, thread};

use crate::convert::{Unsaved, read};
use crate::game_file::{extension_of, scenario_game};
use aimport_core::contracts::Effort;
use aimport_core::contracts::trainer::Search;
use aimport_core::parallel::{in_order, in_parallel};

/// Number of threads that write files. More are not faster in one folder.
const WRITERS: usize = 4;

/// What to convert, and how.
pub struct Request<'a> {
    /// Folder with the scenarios to read, which may be in folders of it.
    pub input: &'a Path,
    /// Folder for all new files.
    pub output: &'a Path,
    /// Extension of the scenarios to write, which chooses the game.
    pub extension: &'a str,
    /// Text in front of the names of all new scenarios.
    pub prefix: &'a str,
    /// Another folder with files that the scenarios need.
    pub files: Option<&'a Path>,
    /// How long each conversion may take.
    pub effort: Effort,
}

/// What became of the scenarios of a folder.
#[derive(Default)]
pub struct Outcome {
    /// The reports of all that were converted, in the order of their paths.
    pub reports: Vec<String>,
    /// Why the others were not.
    pub failures: Vec<String>,
}

/// One scenario.
struct Job {
    /// Its file.
    input: PathBuf,
    /// The scenario file to write.
    output: PathBuf,
}

/// Converts all scenarios of other games in a folder. One that fails does not stop the others.
pub fn convert_all(request: &Request) -> Result<Outcome, String> {
    let target = scenario_game(request.extension)
        .ok_or_else(|| format!("no game has .{} scenarios", request.extension))?;
    let mut inputs = Vec::new();
    collect(request.input, &mut inputs)?;
    inputs.retain(|path| {
        scenario_game(&extension_of(path))
            .is_some_and(|game| game.extension() != target.extension())
    });
    inputs.sort();
    fs::create_dir_all(request.output)
        .map_err(|error| format!("{}: {error}", request.output.display()))?;
    let mut outcome = Outcome::default();
    for result in run(&name_all(inputs, request), request) {
        match result {
            Ok(report) => outcome.reports.push(report),
            Err(failure) => outcome.failures.push(failure),
        }
    }
    Ok(outcome)
}

/// A new scenario with its place in the list, or why there is none.
type Made = (usize, Result<Unsaved, String>);

/// Converts scenarios, and returns the report or the failure of each with its path in front. Some
/// threads only write files, because creating many of them in a folder takes long however many do it.
fn run(jobs: &[Job], request: &Request) -> Vec<Result<String, String>> {
    let (sender, receiver) = mpsc::channel();
    let receiver = Mutex::new(receiver);
    let mut saved = thread::scope(|scope| {
        let writers = [(); WRITERS].map(|()| scope.spawn(|| save_all(&receiver)));
        make_all(jobs, request, sender);
        let saved = writers.map(|writer| writer.join().expect("nothing here panics"));
        saved.into_iter().flatten().collect::<Vec<_>>()
    });
    saved.sort_by_key(|(place, _)| *place);
    let results = saved.into_iter().zip(jobs);
    let results = results.map(|((_, result), job)| {
        result.map(|report| format!("{}:\n{report}", job.input.display()))
    });
    results.collect()
}

/// Writes the files of new scenarios until no more come.
fn save_all(receiver: &Mutex<Receiver<Made>>) -> Vec<(usize, Result<String, String>)> {
    let next = || receiver.lock().expect("nothing here panics").recv().ok();
    let made = iter::from_fn(next);
    made.map(|(place, new)| (place, new.and_then(Unsaved::save)))
        .collect()
}

/// Builds the files of all scenarios. First come those that need no search. Then each search that any
/// of the others needs is done only once, and they follow as soon as they have all of theirs.
fn make_all(jobs: &[Job], request: &Request, sender: Sender<Made>) {
    let send = |made| sender.send(made).expect("the writers wait for all");
    let places: Vec<_> = (0..jobs.len()).collect();
    let waiting = in_parallel(&places, |place| {
        let job = &jobs[*place];
        let scenario = match read(&job.input, &job.output, request.files, request.effort) {
            Ok(scenario) => scenario,
            Err(failure) => {
                send((*place, Err(failure)));
                return None;
            }
        };
        let searches = scenario.conversion.searches();
        if searches.is_empty() {
            send((*place, scenario.convert()));
            return None;
        }
        Some(((*place, scenario), searches))
    });
    let (searches, steps) = without_repeats(waiting.into_iter().flatten());
    in_order(
        &searches,
        &steps,
        |search| (search.run)(),
        |(place, scenario)| send((*place, scenario.convert())),
    );
}

/// Returns each search once, and what needs them with their places.
fn without_repeats<S>(
    waiting: impl Iterator<Item = (S, Vec<Search>)>,
) -> (Vec<Search>, Vec<(S, Vec<usize>)>) {
    let mut places = HashMap::new();
    let mut all = Vec::new();
    let mut place = |search: Search| {
        *places.entry(search.key.clone()).or_insert_with(|| {
            all.push(search);
            all.len() - 1
        })
    };
    let steps = waiting.map(|(step, searches)| {
        let needs = searches.into_iter().map(&mut place);
        (step, needs.collect())
    });
    let steps = steps.collect();
    (all, steps)
}

/// Lists all files in a folder and in the folders of it.
pub fn collect(folder: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let describe = |error| format!("{}: {error}", folder.display());
    for entry in fs::read_dir(folder).map_err(describe)? {
        let entry = entry.map_err(describe)?;
        if entry.file_type().map_err(describe)?.is_dir() {
            collect(&entry.path(), files)?;
        } else {
            files.push(entry.path());
        }
    }
    Ok(())
}

/// Chooses the file for each scenario. Those with the same name in other folders get a number,
/// because all new files are in one folder, where upper and lower case may be the same.
fn name_all(inputs: Vec<PathBuf>, request: &Request) -> Vec<Job> {
    let mut used = HashSet::new();
    let jobs = inputs.into_iter().map(|input| {
        let stem = input.file_stem().unwrap_or_default().to_string_lossy();
        let name = format!("{}{stem}", request.prefix);
        let numbered = (2..).map(|number| format!("{name} ({number})"));
        let name = std::iter::once(name.clone())
            .chain(numbered)
            .find(|name| used.insert(name.to_lowercase()))
            .unwrap_or_default();
        let output = request.output.join(format!("{name}.{}", request.extension));
        Job { input, output }
    });
    jobs.collect()
}
