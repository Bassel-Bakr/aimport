//! Counts the allocations of the conversion, and times it with a number of threads.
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
/// The allocator of the system, which also counts.
struct Counting;
/// Allocations of all threads that are done.
static COUNT: AtomicUsize = AtomicUsize::new(0);
/// Bytes of these allocations.
static BYTES: AtomicUsize = AtomicUsize::new(0);
thread_local! {
    /// Allocations of this thread, and their bytes.
    static MINE: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
}
// SAFETY: every call goes to the allocator of the system unchanged. Counting neither allocates nor panics.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        MINE.with(|mine| {
            let (n, b) = mine.get();
            mine.set((n + 1, b + layout.size()));
        });
        // SAFETY: the caller keeps the rules of this method, which are the same.
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        // SAFETY: `at` came from the allocator of the system with this layout, because all of them do.
        unsafe { System.dealloc(at, layout) }
    }
}
/// The allocator of this program.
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
}
