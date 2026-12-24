//! Converts all installed scenarios in parallel without writing files. Arguments: quick, usual or thorough.
use aimport_core::contracts::Effort;
use aimport_core::contracts::trainer::FileName;
use aimport_core::convert::convert;
use aimport_core::convert::find;
use aimport_core::parallel::in_parallel;
use std::{
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

/// Lists all scenarios in a folder.
fn files(folder: &Path, all: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, all)
        } else if path.extension().is_some_and(|it| it == "sce") {
            all.push(path)
        }
    }
}

/// Times each part.
fn main() {
    let effort = match std::env::args().nth(1).as_deref() {
        Some("usual") => Effort::Usual,
        Some("thorough") => Effort::Thorough,
        _ => Effort::Quick,
    };
    let steam = Path::new("C:/Program Files (x86)/Steam/steamapps");
    let start = Instant::now();
    let mut paths = Vec::new();
    for folder in [
        "common/FPSAimTrainer/FPSAimTrainer/Saved/SaveGames/Scenarios",
        "workshop/content/824270",
    ] {
        files(&steam.join(folder), &mut paths);
    }
    paths.sort();
    println!("{} paths listed in {:.2?}", paths.len(), start.elapsed());
    let start = Instant::now();
    let contents = in_parallel(&paths, |path| fs::read(path).unwrap());
    println!("read in {:.2?}", start.elapsed());
    let [from, to] = ["sce", "scen"].map(|it| find(it).unwrap());
    let start = Instant::now();
    in_parallel(&contents, |content| {
        from.check(content, "sce").unwrap().len()
    });
    println!("checked in {:.2?}", start.elapsed());
    let start = Instant::now();
    let nothing = |_: &FileName| -> Option<Vec<u8>> { None };
    let times = in_parallel(&contents, |content| {
        let one = Instant::now();
        convert(from, to, content, "File", "File", &nothing, effort).unwrap();
        (one - start, one.elapsed())
    });
    let sum: f64 = times.iter().map(|time| time.1.as_secs_f64()).sum();
    println!(
        "converted in {:.2?}, {sum:.1} s for all threads together",
        start.elapsed()
    );
    let mut rows: Vec<_> = times.iter().zip(&paths).collect();
    let name = |path: &PathBuf| path.file_stem().unwrap().to_string_lossy().into_owned();
    rows.sort_by_key(|row| std::cmp::Reverse(row.0.1));
    for ((from, time), path) in rows.iter().take(12) {
        println!("long: {time:.0?} from {from:.0?} {}", name(path));
    }
    rows.sort_by_key(|row| std::cmp::Reverse(row.0.0 + row.0.1));
    for ((from, time), path) in rows.iter().take(16) {
        println!(
            "last: ends {:.0?}, took {time:.0?} {}",
            *from + *time,
            name(path)
        );
    }
    let busy = |at: f64| {
        rows.iter()
            .filter(|row| row.0.0.as_secs_f64() <= at && (row.0.0 + row.0.1).as_secs_f64() > at)
            .count()
    };
    let steps: Vec<_> = (0..16).map(|step| busy(f64::from(step) * 0.2)).collect();
    println!("scenarios at work every 0.2 s: {steps:?}");
}
