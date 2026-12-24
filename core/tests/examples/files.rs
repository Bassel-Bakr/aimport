//! Times how long it takes to write many files, with a number of threads and folders.
use std::{
    fs::{self, File},
    io::Write,
    path::Path,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
    time::Instant,
};
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let mut files = Vec::new();
    for source in &args[2..] {
        for entry in fs::read_dir(source).unwrap().flatten() {
            files.push((entry.file_name(), fs::read(entry.path()).unwrap()));
        }
    }
    println!(
        "{} files, {} KB",
        files.len(),
        files.iter().map(|f| f.1.len()).sum::<usize>() >> 10
    );
    for (threads, folders, checks) in [
        (1, 1, false),
        (4, 1, false),
        (8, 1, false),
        (14, 1, false),
        (14, 1, true),
        (14, 14, false),
    ] {
        let root = Path::new(&args[1]).join(format!("{threads}-{folders}-{checks}"));
        for folder in 0..folders {
            fs::create_dir_all(root.join(folder.to_string())).unwrap();
        }
        let next = AtomicUsize::new(0);
        let [create, write, close] = [const { AtomicUsize::new(0) }; 3];
        let start = Instant::now();
        std::thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(|| {
                    loop {
                        let index = next.fetch_add(1, Relaxed);
                        let Some((name, content)) = files.get(index) else {
                            break;
                        };
                        let path = root
                            .join((index / 7 % folders).to_string())
                            .join(format!("{index} {}", name.to_string_lossy()));
                        if checks && path.exists() {
                            panic!()
                        }
                        let t0 = Instant::now();
                        let mut file = File::create_new(&path).unwrap();
                        let t1 = Instant::now();
                        file.write_all(content).unwrap();
                        let t2 = Instant::now();
                        drop(file);
                        for (sum, time) in [
                            (&create, t1 - t0),
                            (&write, t2 - t1),
                            (&close, t2.elapsed()),
                        ] {
                            sum.fetch_add(time.as_micros() as usize, Relaxed);
                        }
                    }
                });
            }
        });
        let per = |sum: &AtomicUsize| sum.load(Relaxed) / files.len();
        println!(
            "{threads:2} threads, {folders:2} folders, check {checks}: {:.2?}; per file: create {} us, write {} us, close {} us",
            start.elapsed(),
            per(&create),
            per(&write),
            per(&close)
        );
    }
}
