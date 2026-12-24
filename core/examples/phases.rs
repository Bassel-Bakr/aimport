//! Times the conversion of all scenarios below some folders on one thread.
use aimport_core::contracts::Effort;
use aimport_core::contracts::trainer::{FileName, Trainer};
use aimport_core::convert::convert;
use aimport_core::convert::find;
use std::{
    fs,
    path::{Path, PathBuf},
    time::Instant,
};
fn files(folder: &Path, ending: &str, all: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, ending, all)
        } else if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(ending))
        {
            all.push(path)
        }
    }
}
fn main() {
    let mut paths = Vec::new();
    for folder in [
        "common/FPSAimTrainer/FPSAimTrainer/Saved/SaveGames/Scenarios",
        "workshop/content/824270",
    ] {
        files(
            &Path::new("C:/Program Files (x86)/Steam/steamapps").join(folder),
            "sce",
            &mut paths,
        );
    }
    paths.sort();
    if let Some(list) = std::env::args().nth(2) {
        paths = fs::read_to_string(list)
            .unwrap()
            .lines()
            .map(PathBuf::from)
            .collect();
    }
    let [from, to] = ["sce", "scen"].map(|e| find(e).unwrap());
    let effort = match std::env::args().nth(1).as_deref() {
        Some("usual") => Effort::Usual,
        Some("thorough") => Effort::Thorough,
        _ => Effort::Quick,
    };
    let start = Instant::now();
    let contents: Vec<_> = paths.iter().map(|p| fs::read(p).unwrap()).collect();
    println!(
        "{} files, {} MB read in {:.2?}",
        paths.len(),
        contents.iter().map(Vec::len).sum::<usize>() / 1_000_000,
        start.elapsed()
    );
    let nothing = |_: &FileName| -> Option<Vec<u8>> { None };
    let start = Instant::now();
    for c in &contents {
        from.check(c, "sce").unwrap();
    }
    println!("check {:.2?}", start.elapsed());
    let _ = (convert as *const () as usize, effort);
    let mut rows = Vec::new();
    for (c, p) in contents.iter().zip(&paths) {
        let t0 = Instant::now();
        let (scenario, mut report) = from.read(c, "File", &nothing).unwrap();
        let t1 = Instant::now();
        let entries = report.entries.len();
        let new = to.write(&scenario, Effort::Quick, &mut report).unwrap();
        let t2 = Instant::now();
        rows.push((
            [t1 - t0, t2 - t1].map(|t| t.as_secs_f64() * 1e3),
            entries,
            report.entries.len(),
            new.parts.len(),
            c.len(),
            p,
        ));
    }
    let sum = |i: usize| rows.iter().map(|r| r.0[i]).sum::<f64>();
    println!("read {:.0} ms, write {:.0} ms", sum(0), sum(1));
    rows.sort_by(|a, b| (b.0[0] + b.0[1]).total_cmp(&(a.0[0] + a.0[1])));
    for (i, r) in rows
        .iter()
        .enumerate()
        .filter(|(i, _)| *i < 8 || i % 300 == 0)
    {
        println!(
            "{i}: read {:.2} write {:.2} ms, entries {} then {}, parts {}, {} KB {}",
            r.0[0],
            r.0[1],
            r.1,
            r.2,
            r.3,
            r.4 / 1000,
            r.5.file_stem().unwrap().to_string_lossy()
        );
    }
}
