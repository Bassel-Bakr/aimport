//! Tests for what is remembered of played runs.

use super::*;
use std::cell::Cell;

/// Returns a memory in a file that only one test uses.
fn memory(name: &str) -> Memory {
    let folder = std::env::temp_dir().join("aimport-memory");
    let constants = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../constants");
    let mut memory = Memory::at(folder.join(name), &constants, false);
    memory.left = AtomicU64::new(0);
    memory
}

/// A run is played once, and again as soon as its file, a file for which it asks, its wish or what else it depends on is another one. What is remembered comes back to the last digit, also that nothing was played.
#[test]
fn runs_are_played_again_if_something_has_changed() {
    let _ = fs::remove_file(std::env::temp_dir().join("aimport-memory/changes"));
    let game = convert::find("scen").expect("the game is known");
    let wish = |seed: u64| Wish {
        time: 1.0,
        life: None,
        seed,
        frames: None,
        is_plain: true,
        is_uneven: false,
    };
    let part = FileName::new("a", "bot").expect("the name is allowed");
    let played = Cell::new(0);
    let look = |file: &[u8], bot: &[u8], seed: u64, viewer: &'static str, value: Option<&str>| {
        let memory = memory("changes");
        let find = |name: &FileName| (*name == part).then(|| bot.to_vec());
        let run = Run {
            game,
            file,
            name: "File",
            find: &find,
            deed: Deed::Play(wish(seed)),
            viewer,
            given: &|| [0; 2],
        };
        memory.look(&run, |find| {
            assert_eq!(find(&part).as_deref(), Some(bot));
            played.set(played.get() + 1);
            value.map(str::to_owned)
        })
    };
    let value = Some("some text, and a number: 0.1");
    assert_eq!(look(b"x", b"1", 1, "me", value).as_deref(), value);
    assert_eq!(
        (look(b"x", b"1", 1, "me", None).as_deref(), played.get()),
        (value, 1)
    );
    for (file, bot, seed, viewer) in [
        (b"y", b"1", 1, "me"),
        (b"x", b"2", 1, "me"),
        (b"x", b"1", 2, "me"),
        (b"x", b"1", 1, "you"),
    ] {
        let before = played.get();
        assert_eq!(look(file, bot, seed, viewer, None), None);
        assert_eq!(look(file, bot, seed, viewer, value), None);
        assert_eq!(played.get(), before + 1);
    }
    let before = played.get();
    assert_eq!(look(b"x", b"1", 1, "me", None).as_deref(), value);
    assert_eq!(look(b"x", b"2", 1, "me", value), None);
    assert_eq!(played.get(), before, "both are remembered");
}

/// A remembered run that comes out differently stops the test, because then something is missing in what it depends on.
#[test]
#[should_panic(expected = "plays differently than remembered")]
fn wrong_memories_are_noticed() {
    let _ = fs::remove_file(std::env::temp_dir().join("aimport-memory/wrong"));
    let game = convert::find("sce").expect("the game is known");
    let find = |_: &FileName| None;
    for (number, luck) in (0..u64::MAX).step_by(1 << 40).enumerate().take(1 << 12) {
        let mut memory = memory("wrong");
        (memory.left, memory.luck) = (AtomicU64::new(1_000_000), luck.wrapping_mul(31));
        let run = Run {
            game,
            file: b"x",
            name: "File",
            find: &find,
            deed: Deed::Compare(0.5),
            viewer: "me",
            given: &|| [0; 2],
        };
        memory.look(&run, |_| Some(number.to_string()));
        drop(memory);
    }
}

/// Playing depends on the simulation and on what reads a file, but not on what writes one. KovaaKs gives what it has read as a whole, so the reader does not count there.
#[test]
fn writing_does_not_count_for_playing() {
    let core = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let all = code::all(&core);
    let (converter, _) = code::converter(&core);
    for module in [
        "convert::trips",
        "aimbeast::write::movement",
        "kovaaks::read",
    ] {
        assert!(converter.contains(module), "a conversion needs {module}");
    }
    for (trainer, others) in [
        (
            "aimbeast",
            ["write::movement", "path::rides", "flight::write"],
        ),
        ("kovaaks", ["write::bots", "read", "path::several"]),
    ] {
        let (_, [(whole, _), (needed, _)]) =
            all.iter().find(|it| it.0 == trainer).expect("it is known");
        assert!(whole.is_superset(needed));
        for module in [
            "simulation::zones::figure",
            "physics::walls",
            "geometry::maths",
        ] {
            assert!(needed.contains(module), "{trainer} needs {module}");
        }
        assert!(needed.contains(&format!("{trainer}::play")));
        for module in others {
            let module = format!("{trainer}::{module}");
            assert!(!needed.contains(&module), "{module} only writes");
        }
    }
}

/// What is remembered of a run for the converter is all that it reads of one. Otherwise, it would convert something else with a memory than without one.
#[test]
fn the_converter_reads_nothing_else_of_a_scene() {
    let known = ["bots", "eyes", "player", "rate", "tracks", "as_ref"];
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../convert/src");
    let mut open = vec![folder];
    while let Some(folder) = open.pop() {
        let entries = fs::read_dir(&folder).expect("the folder is readable");
        for path in entries.map(|entry| entry.expect("the folder is readable").path()) {
            if path.is_dir() {
                open.push(path);
                continue;
            }
            let code = fs::read_to_string(&path).expect("the file is readable");
            let is_test = path.ends_with("tests.rs");
            assert!(
                is_test || !code.contains("Scene {\n"),
                "BLOCKED: {} takes a scene apart. FIX: use its fields one by one, or this test cannot see them.",
                path.display()
            );
            for rest in code.split("scene.").skip(1).filter(|_| !is_test) {
                let is_name = |it: char| it.is_alphanumeric() || it == '_';
                let field = rest.split(|it| !is_name(it)).next().unwrap_or_default();
                assert!(
                    known.contains(&field),
                    "BLOCKED: {} reads `{field}` of a scene, which is not remembered. FIX: write it down in `core/tests/memory/listener.rs`, then add it here.",
                    path.display()
                );
            }
        }
    }
}
