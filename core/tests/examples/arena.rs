//! Times the second conversion of everything, with the allocator of Windows and with an arena that starts over for each scenario.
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
thread_local! { static ARENA: Cell<bool> = const { Cell::new(false) }; static RANGE: Cell<(usize, usize)> = const { Cell::new((0, 0)) }; static PLACE: Cell<(usize, usize)> = const { Cell::new((0, 0)) }; static MINE: Cell<(usize, usize)> = const { Cell::new((0, 0)) }; }
const CHUNK: usize = 64 << 20;
fn bump(layout: Layout) -> *mut u8 {
    PLACE.with(|place| {
        let (at, end) = place.get();
        let start = at.next_multiple_of(layout.align().max(16));
        if at != 0 && start + layout.size() <= end {
            place.set((start + layout.size(), end));
            return start as *mut u8;
        }
        assert!(at == 0, "the arena is full");
        let size = CHUNK * 16;
        let chunk = unsafe { System.alloc(Layout::from_size_align(size, 64).unwrap()) } as usize;
        RANGE.set((chunk, chunk + size));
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
        if ARENA.get() {
            bump(layout)
        } else {
            unsafe { System.alloc(layout) }
        }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        let (low, high) = RANGE.get();
        if !(low..high).contains(&(at as usize)) {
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
    let one = |c: &Vec<u8>| {
        convert(from, to, c, "File", "File", &nothing, Effort::Quick).unwrap();
    };
    for pass in ["first", "second", "with an arena"] {
        let next = AtomicUsize::new(0);
        let start = Instant::now();
        std::thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(|| {
                    while let Some(c) = contents.get(next.fetch_add(1, Relaxed)) {
                        if pass == "with an arena" {
                            PLACE.with(|place| {
                                let (low, high) = RANGE.get();
                                place.set((low, high));
                            });
                            ARENA.set(true);
                            one(c);
                            ARENA.set(false);
                        } else {
                            one(c)
                        }
                    }
                });
            }
        });
        println!("{threads} threads, {pass}: {:.2?}", start.elapsed());
    }
    std::process::exit(0);
}
