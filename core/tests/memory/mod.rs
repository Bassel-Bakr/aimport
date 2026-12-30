//! Remembers how played runs looked, so that a test only plays those again that can have changed (docs/tests.md).
//!
//! A run is the same as long as its file, all files that it asks for, the constants, the wish and the code on which it depends are the same. Each time, a few runs that are remembered are played anyway, and
//! have to come out the same.

/// The code on which a run depends.
pub mod code;
/// A game that reads each file only once, and whose runs are remembered.
pub mod listener;
#[cfg(test)]
mod tests;

use code::mark;
use contracts::scene::Wish;
use contracts::trainer::{FileName, Trainer, extensions};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// What is remembered of a run: a text in one line without tabs, or nothing if it cannot be played.
pub type Value = Option<String>;

/// Finds a file that a run asks for.
pub type Find<'a> = &'a dyn Fn(&FileName) -> Option<Vec<u8>>;

/// A mark for something, which only the same thing has.
pub type Mark = [u64; 2];

/// The code of the runs of both games: first with that which reads a file, then without it, if [`Run::given`] says what was read.
const CODE: [(&str, [&str; 2]); 2] = [
    (
        "scen",
        [env!("WHOLE_CODE_OF_AIMBEAST"), env!("CODE_OF_AIMBEAST")],
    ),
    (
        "sce",
        [env!("WHOLE_CODE_OF_KOVAAKS"), env!("CODE_OF_KOVAAKS")],
    ),
];

/// The constants that no run reads, because only the app or the converter has them, or only the other game.
const OTHERS: [(&str, &[&str]); 2] = [
    (
        "scen",
        &["archive", "convert", "desk", "desktop", "kovaaks"],
    ),
    (
        "sce",
        &["aimbeast", "archive", "convert", "desk", "desktop"],
    ),
];

/// The code of a conversion.
const CONVERTER: &str = env!("CODE_OF_CONVERTER");

/// The constants that no conversion reads.
const APPS: &[&str] = &["archive", "desk", "desktop"];

/// For how many seconds of one core runs are played again although they are remembered.
const CHECKS: f64 = 2.0;

/// How many runs are remembered at most.
const MOST: usize = 200_000;

/// What is done with a scenario.
#[derive(Clone, Copy)]
pub enum Deed {
    /// Its game plays it like this.
    Play(Wish),
    /// It is converted, and both are compared, where values that are this part of the larger one apart are different.
    Compare(f64),
}

/// A run.
pub struct Run<'a> {
    /// Its game.
    pub game: &'a dyn Trainer,
    /// Its file.
    pub file: &'a [u8],
    /// The name of that.
    pub name: &'a str,
    /// Finds the other files that it needs.
    pub find: Find<'a>,
    /// What is done with it.
    pub deed: Deed,
    /// Whoever looks at it, because what is remembered also depends on that.
    pub viewer: &'static str,
    /// Returns a mark for what the game has read. That is only asked if the code that reads has changed.
    pub given: &'a dyn Fn() -> Mark,
}

/// What is remembered of a run.
#[derive(Clone)]
struct Entry {
    /// How it looked.
    value: Value,
    /// How many seconds it took.
    seconds: f64,
    /// All files for which it has asked, with a mark for each that was there.
    parts: Vec<(String, Option<Mark>)>,
}

/// All that is remembered.
pub struct Memory {
    /// Where that is.
    path: PathBuf,
    /// The runs before this one. Several can have the same file and other parts.
    known: HashMap<Mark, Vec<Entry>>,
    /// The runs that count now.
    used: Mutex<Vec<(Mark, Entry)>>,
    /// Marks for the constants of both games.
    constants: [(&'static str, Mark); 2],
    /// A mark for those of a conversion.
    all_constants: Mark,
    /// How many runs were played, how many were remembered, and how many of these were played again.
    counts: [AtomicUsize; 3],
    /// How many millionths of a second are left for playing remembered runs again.
    left: AtomicU64,
    /// Which of the remembered runs are played again.
    luck: u64,
}

/// Returns a mark for the constants in a folder that a game may read.
fn constants(folder: &Path, others: &[&str]) -> Mark {
    let mut all = Vec::new();
    let mut open = vec![folder.to_path_buf()];
    while let Some(folder) = open.pop() {
        let entries = fs::read_dir(&folder).expect("the folder is readable");
        for path in entries.map(|entry| entry.expect("the folder is readable").path()) {
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            if others.contains(&&*name) {
                continue;
            }
            if path.is_dir() {
                open.push(path);
            } else {
                all.push((path.clone(), fs::read(&path).expect("the file is readable")));
            }
        }
    }
    all.sort();
    mark(&all)
}

/// Writes a mark as text.
fn written([one, other]: Mark) -> String {
    format!("{one:016x}{other:016x}")
}

/// Reads a mark from text.
fn read_mark(text: &str) -> Option<Mark> {
    let half = |range: std::ops::Range<usize>| u64::from_str_radix(text.get(range)?, 16).ok();
    Some([half(0..16)?, half(16..32)?])
}

/// Sorts what is remembered by marks.
fn by_marks(all: impl Iterator<Item = (Mark, Entry)>) -> HashMap<Mark, Vec<Entry>> {
    let mut sorted = HashMap::<_, Vec<_>>::new();
    for (own, entry) in all {
        sorted.entry(own).or_default().push(entry);
    }
    sorted
}

/// Reads what a line says about a run.
fn read(line: &str) -> Option<(Mark, Entry)> {
    let mut cells = line.split('\t');
    let own = read_mark(cells.next()?)?;
    let seconds = cells.next()?.parse().ok()?;
    let value = match cells.next()? {
        "-" => None,
        text => Some(text.to_owned()),
    };
    let parts = cells.map(|cell| {
        let (name, mark) = cell.rsplit_once('=')?;
        Some((name.to_owned(), read_mark(mark)))
    });
    let entry = Entry {
        value,
        seconds,
        parts: parts.collect::<Option<_>>()?,
    };
    Some((own, entry))
}

/// Writes a line about a run.
fn line(own: Mark, entry: &Entry) -> String {
    let value = entry.value.as_deref().unwrap_or("-");
    let parts = entry.parts.iter().map(|(name, mark)| {
        let mark = mark.map_or("-".to_owned(), written);
        format!("\t{name}={mark}")
    });
    let parts: String = parts.collect();
    format!("{}\t{:.6}\t{value}{parts}\n", written(own), entry.seconds)
}

impl Memory {
    /// Opens the one with a name. It is empty if `AIMPORT_FRESH` is set.
    pub fn open(name: &str) -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let path = root.join("target/memory").join(name);
        Self::at(
            path,
            &root.join("constants"),
            std::env::var_os("AIMPORT_FRESH").is_some(),
        )
    }

    /// Opens the one in a file, with the constants of a folder.
    fn at(path: PathBuf, folder: &Path, is_fresh: bool) -> Self {
        let text = fs::read_to_string(&path).unwrap_or_default();
        let lines = text.lines().filter(|_| !is_fresh);
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        Self {
            known: by_marks(lines.filter_map(read)),
            path,
            used: Mutex::default(),
            constants: OTHERS.map(|(game, others)| (game, constants(folder, others))),
            all_constants: constants(folder, APPS),
            counts: Default::default(),
            left: AtomicU64::new((CHECKS * 1e6) as u64),
            luck: now.map_or(0, |now| now.as_nanos() as u64),
        }
    }

    /// Returns the mark of a run with some of the [`CODE`], without the files for which it asks.
    fn mark(&self, run: &Run, code: usize, given: Mark) -> Mark {
        let own = run.game.extension();
        let known = CODE.iter().find(|(game, _)| *game == own);
        let constants = self.constants.iter().find(|(game, _)| *game == own);
        let (_, all) = known.expect("the game is known");
        let (_, constants) = constants.expect("the game is known");
        let (code, constants, deed) = match run.deed {
            Deed::Play(wish) => (all[code], constants, format!("{wish:?}")),
            Deed::Compare(far) => (CONVERTER, &self.all_constants, format!("{far:?}")),
        };
        let viewed = (code, run.viewer);
        mark(&(viewed, constants, run.file, run.name, deed, given))
    }

    /// Returns what is remembered of a run with a mark, if all files for which it has asked are still the same.
    fn known(&self, run: &Run, own: Mark) -> Option<&Entry> {
        let is_same = |(name, known): &(String, Option<Mark>)| {
            let found = file_name(run.game, name);
            found.is_some_and(|name| (run.find)(&name).map(|part| mark(&part)) == *known)
        };
        let mut same = self.known.get(&own)?.iter();
        same.find(|entry| entry.parts.iter().all(is_same))
    }

    /// Tells whether a remembered run is played again, which only a few short ones are.
    fn is_checked(&self, [one, _]: Mark, seconds: f64) -> bool {
        let cost = (seconds * 1e6) as u64 + 1;
        let is_drawn = (one ^ self.luck).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 56 == 0;
        let take = |left: u64| left.checked_sub(cost);
        is_drawn
            && self
                .left
                .try_update(Ordering::Relaxed, Ordering::Relaxed, take)
                .is_ok()
    }

    /// Returns what somebody saw of a run. It is only played if it is not remembered, and gets something that finds its files.
    pub fn look(&self, run: &Run, play: impl Fn(Find) -> Value) -> Value {
        let mut marks = vec![self.mark(run, 0, [0; 2])];
        let mut known = self.known(run, marks[0]);
        if known.is_none() {
            marks.push(self.mark(run, 1, (run.given)()));
            known = self.known(run, marks[1]);
        }
        let is_checked = known.is_some_and(|entry| self.is_checked(marks[0], entry.seconds));
        self.counts[usize::from(known.is_some())].fetch_add(1, Ordering::Relaxed);
        self.counts[2].fetch_add(usize::from(is_checked), Ordering::Relaxed);
        let entry = match known.filter(|_| !is_checked) {
            Some(entry) => entry.clone(),
            None => played(run, play),
        };
        if let Some(known) = known {
            assert!(
                known.value == entry.value,
                "BLOCKED: \"{}\" plays differently than remembered, although nothing has changed on which it should depend: {:?} instead of {:?}.\nFIX: `core/tests/memory/code.rs` misses some code. Until then, set AIMPORT_FRESH=1.",
                run.name,
                entry.value,
                known.value
            );
        }
        let value = entry.value.clone();
        let mut used = self.used.lock().expect("nobody panics here");
        used.extend(marks.into_iter().map(|own| (own, entry.clone())));
        value
    }

    /// Returns the file of something large with a name.
    fn large(&self, name: &str) -> PathBuf {
        self.path.with_extension("large").join(name)
    }

    /// Keeps something large in a file of its own, and returns the name of that. The same thing has the same name.
    pub fn keep(&self, thing: &[u8]) -> String {
        let name = written(mark(thing));
        let path = self.large(&name);
        let folder = path.parent().unwrap_or(&path);
        let fresh = path.with_extension(std::process::id().to_string());
        let written = fs::create_dir_all(folder)
            .and_then(|()| fs::write(&fresh, thing))
            .and_then(|()| fs::rename(&fresh, &path));
        written.expect("the folder is writable");
        name
    }

    /// Returns something large with a name, if it is still there and whole.
    pub fn kept(&self, name: &str) -> Option<Vec<u8>> {
        let thing = fs::read(self.large(name)).ok()?;
        (written(mark(&thing)) == name).then_some(thing)
    }

    /// Returns everything to keep: what counts now, and what counted before, as long as there is room.
    fn text(&self) -> String {
        let used = self.used.lock().expect("nobody panics here");
        let used = used.iter().map(|(own, entry)| (*own, entry));
        let known = self.known.iter();
        let known = known.flat_map(|(own, all)| all.iter().map(|entry| (*own, entry)));
        let mut seen = HashSet::new();
        let new = used
            .chain(known)
            .filter(|(own, entry)| seen.insert((*own, &entry.parts)));
        new.take(MOST)
            .map(|(own, entry)| line(own, entry))
            .collect()
    }
}

impl Drop for Memory {
    /// Keeps what it knows for the next time, also if a test has failed, and says how much was remembered.
    fn drop(&mut self) {
        let counts = self.counts.each_ref();
        let [played, remembered, checked] = counts.map(|it| it.load(Ordering::Relaxed));
        println!("  {remembered} runs remembered, {checked} of them checked, {played} played");
        let folder = self.path.parent().unwrap_or(&self.path);
        let fresh = self.path.with_extension(std::process::id().to_string());
        let written = fs::create_dir_all(folder)
            .and_then(|()| fs::write(&fresh, self.text()))
            .and_then(|()| fs::rename(&fresh, &self.path));
        if let Err(error) = written {
            println!("  nothing was kept: {error}");
        }
    }
}

/// Returns the name of a file of a game.
fn file_name(game: &dyn Trainer, name: &str) -> Option<FileName> {
    let (stem, extension) = name.rsplit_once('.')?;
    let mut known = extensions(game).into_iter();
    FileName::new(stem, known.find(|it| *it == extension)?)
}

/// Plays a run and notes for which files it asks.
fn played(run: &Run, play: impl Fn(Find) -> Value) -> Entry {
    let parts = Mutex::new(Vec::new());
    let find = |name: &FileName| {
        let found = (run.find)(name);
        let own = (name.to_string(), found.as_ref().map(mark));
        let mut parts = parts.lock().expect("nobody panics here");
        if !parts.contains(&own) {
            parts.push(own);
        }
        found
    };
    let start = Instant::now();
    let value = play(&find);
    Entry {
        value,
        seconds: start.elapsed().as_secs_f64(),
        parts: parts.into_inner().expect("nobody panics here"),
    }
}
