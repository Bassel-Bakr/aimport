//! Shows which functions allocate most.
use contracts::Effort;
use contracts::trainer::FileName;
use convert::convert;
use convert::find;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
    time::Instant,
};
/// How the names of our own functions begin.
const OWN: [&str; 8] = [
    "geometry::",
    "contracts::",
    "support::",
    "physics::",
    "simulation::",
    "kovaaks::",
    "aimbeast::",
    "convert::",
];
struct Counting;
static COUNT: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);
static BUMP: AtomicUsize = AtomicUsize::new(0);
static TRACES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
const EVERY: usize = 20_011;
thread_local! { static PLACE: Cell<(usize, usize)> = const { Cell::new((0, 0)) }; static MINE: Cell<(usize, usize)> = const { Cell::new((0, 0)) }; static BUSY: Cell<bool> = const { Cell::new(false) }; }
const CHUNK: usize = 64 << 20;
fn bump(layout: Layout) -> *mut u8 {
    PLACE.with(|place| {
        let (at, end) = place.get();
        let start = at.next_multiple_of(layout.align().max(16));
        if at != 0 && start + layout.size() <= end {
            place.set((start + layout.size(), end));
            return start as *mut u8;
        }
        let size = CHUNK.max(layout.size() + 64);
        let chunk = unsafe { System.alloc(Layout::from_size_align(size, 64).unwrap()) } as usize;
        place.set((chunk + layout.size(), chunk + size));
        chunk as *mut u8
    })
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        MINE.with(|mine| {
            let (n, b) = mine.get();
            mine.set((n + 1, b + layout.size()));
        });
        if BUMP.load(Relaxed) == 2 && !BUSY.get() && MINE.get().0 % EVERY == 0 {
            BUSY.set(true);
            let trace = std::backtrace::Backtrace::force_capture().to_string();
            TRACES.lock().unwrap().push(trace);
            BUSY.set(false);
        }
        if BUMP.load(Relaxed) == 1 {
            bump(layout)
        } else {
            unsafe { System.alloc(layout) }
        }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        if BUMP.load(Relaxed) != 1 {
            unsafe { System.dealloc(at, layout) }
        }
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;
fn files(folder: &Path, all: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, all)
        } else if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("sce"))
        {
            all.push(path)
        }
    }
}
fn main() {
    let threads: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    let mut paths = Vec::new();
    for folder in [
        "common/FPSAimTrainer/FPSAimTrainer/Saved/SaveGames/Scenarios",
        "workshop/content/824270",
    ] {
        files(
            &Path::new("C:/Program Files (x86)/Steam/steamapps").join(folder),
            &mut paths,
        );
    }
    paths.sort();
    let contents: Vec<_> = paths.iter().map(|p| fs::read(p).unwrap()).collect();
    if std::env::args().nth(2).is_some() {
        BUMP.store(2, Relaxed);
    }
    let [from, to] = ["sce", "scen"].map(|e| find(e).unwrap());
    let nothing = |_: &FileName| -> Option<Vec<u8>> { None };
    let next = AtomicUsize::new(0);
    let start = Instant::now();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(c) = contents.get(next.fetch_add(1, Relaxed)) {
                    convert(from, to, c, "File", "File", &nothing, Effort::Quick).unwrap();
                }
                let (n, b) = MINE.get();
                COUNT.fetch_add(n, Relaxed);
                BYTES.fetch_add(b, Relaxed);
            });
        }
    });
    println!(
        "{threads} threads: {:.2?}, {} million allocations, {} MB",
        start.elapsed(),
        COUNT.load(Relaxed) / 1_000_000,
        BYTES.load(Relaxed) >> 20
    );
    BUMP.store(0, Relaxed);
    let traces = TRACES.lock().unwrap();
    let mut counts = std::collections::HashMap::<String, usize>::new();
    let mut nearest = std::collections::HashMap::<String, usize>::new();
    for trace in traces.iter() {
        let names = trace
            .lines()
            .filter_map(|line| line.trim().split_once(": "))
            .map(|(_, name)| name.to_owned());
        let own: Vec<_> = names
            .filter(|name| OWN.iter().any(|own| name.contains(own)))
            .collect();
        if let Some(first) = own.first() {
            *nearest.entry(first.clone()).or_default() += 1;
        }
        let set: std::collections::BTreeSet<_> = own.into_iter().collect();
        for name in set {
            *counts.entry(name).or_default() += 1;
        }
    }
    for (title, map) in [("directly", nearest), ("with all that it calls", counts)] {
        let mut rows: Vec<_> = map.into_iter().collect();
        rows.sort_by_key(|row| std::cmp::Reverse(row.1));
        println!("== {title}");
        for (name, count) in rows.iter().take(34) {
            println!(
                "{:5.1}% {}",
                *count as f64 * 100.0 / traces.len() as f64,
                name.chars().take(150).collect::<String>()
            );
        }
    }
}
