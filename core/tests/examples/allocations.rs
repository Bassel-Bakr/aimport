//! Counts the allocations of the conversion, and times it with a number of threads.
use aimport_core::contracts::Effort;
use aimport_core::contracts::trainer::FileName;
use aimport_core::convert::convert;
use aimport_core::convert::find;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
    time::Instant,
};
struct Counting;
static COUNT: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);
static BUMP: AtomicUsize = AtomicUsize::new(0);
thread_local! { static PLACE: Cell<(usize, usize)> = const { Cell::new((0, 0)) }; static MINE: Cell<(usize, usize)> = const { Cell::new((0, 0)) }; }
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
        if BUMP.load(Relaxed) == 1 {
            bump(layout)
        } else {
            unsafe { System.alloc(layout) }
        }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        if BUMP.load(Relaxed) == 0 {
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
        BUMP.store(1, Relaxed);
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
    std::process::exit(0);
}
