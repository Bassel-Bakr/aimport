//! Tests for the check of all numbers, with a small project in which somebody makes each mistake on purpose.

use super::*;
use std::env;

/// The program of KovaaKs.
const PROGRAM: &str = r"C:\Program Files (x86)\Steam\steamapps\common\FPSAimTrainer\FPSAimTrainer\Binaries\Win64\FPSAimTrainer-Win64-Shipping.exe";

/// A small project in a folder of its own, which is gone after the test.
struct Project(PathBuf);

impl Project {
    /// Makes a project in which every number is known.
    fn new(name: &str) -> Self {
        let root = env::temp_dir().join(format!("aimport-sources-{}-{name}", std::process::id()));
        let project = Self(root);
        project.write(
            "constants/game.json",
            r#"{"walk": {"old": 7.0, "read": 0.05}}"#,
        );
        project.write(
            "core/walk/src/lib.rs",
            "fn half(way: f64) -> f64 {\n    way * 0.5 + 3.5\n}\n",
        );
        project.write(
            "decompiled/aimbeast/Bot.txt",
            "    10  Delay(self, 0.05000000074505806)\n    20  Stop()\n",
        );
        project.write(
            &format!("{LISTS}/unsourced.tsv"),
            "number\tvalue\nconstants/game.json walk.old\t7.0\ncore/walk/src/lib.rs 3.5\t1\n",
        );
        project.write(
            &format!("{LISTS}/read.tsv"),
            "number\tvalue\tgame\tplace\nconstants/game.json walk.read\t0.05\taimbeast\tBot 10\n",
        );
        project.write(
            &format!("{LISTS}/allowed.tsv"),
            "number\tvalue\tday\twords of the user\n",
        );
        project
    }

    /// Writes a file.
    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().expect("it is in a folder"))
            .expect("the folder is writable");
        fs::write(path, text).expect("the file is writable");
    }

    /// Checks that a mistake is the only thing that is wrong.
    fn is_blocked_for(&self, words: &str) {
        let found = problems(&self.0);
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(
            found[0].starts_with("BLOCKED") && found[0].contains(words),
            "{}",
            found[0]
        );
    }
}

impl Drop for Project {
    /// Deletes the folder.
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).expect("the folder is still there");
    }
}

/// A project whose numbers are all known can be built.
#[test]
fn known_numbers_are_fine() {
    assert_eq!(problems(&Project::new("fine").0), Vec::<String>::new());
}

/// Somebody makes up a number in a file of constants.
#[test]
fn new_constants_are_blocked() {
    let project = Project::new("constant");
    project.write(
        "constants/game.json",
        r#"{"walk": {"old": 7.0, "read": 0.05, "farther": 1.25}}"#,
    );
    project.is_blocked_for("constants/game.json walk.farther = 1.25");
}

/// Somebody changes a number that was read in the game until a check passes.
#[test]
fn changed_constants_are_blocked() {
    let project = Project::new("changed");
    project.write(
        "constants/game.json",
        r#"{"walk": {"old": 7.0, "read": 0.06}}"#,
    );
    project.is_blocked_for("constants/game.json walk.read = 0.06");
}

/// Somebody writes a number into the code instead, or uses an old one once more.
#[test]
fn numbers_in_the_code_are_blocked() {
    let project = Project::new("code");
    project.write(
        "core/walk/src/lib.rs",
        "fn far(way: f64) -> bool {\n    way + 3.5 > 3.5\n}\n",
    );
    project.is_blocked_for("core/walk/src/lib.rs 3.5, 2 times, 1 of them known");
    project.write(
        "core/walk/src/lib.rs",
        "fn most(count: usize) -> bool {\n    3.5 as usize + count * 4 > 7\n}\n",
    );
    project.is_blocked_for("core/walk/src/lib.rs 4, 1 times");
}

/// Somebody names a place in the game that has another number, or that is not there.
#[test]
fn false_places_are_blocked() {
    for place in ["Bot 20", "Bot 30", "Nobody 10"] {
        let project = Project::new(&place.replace(' ', "-"));
        project.write(
            &format!("{LISTS}/read.tsv"),
            &format!("number\tvalue\tgame\tplace\nconstants/game.json walk.read\t0.05\taimbeast\t{place}\n"),
        );
        project.is_blocked_for("are not at these places");
    }
}

/// Somebody names a place for a whole file of which one number is not there: in the line of its part, or in the functions, where a whole number is a place in the memory.
#[test]
fn tables_with_a_wrong_number_are_blocked() {
    let shapes = "constants/kovaaks/shapes.json";
    let defaults = "constants/kovaaks/defaults.json";
    let long = |last: &str| format!(r#"{{"Ball": [0, 0.5029, {last}], "Cube": [0.25, 0.75]}}"#);
    let keys = |last: &str| format!(r#"[["Farthest", "2.5"], ["Nearest", "{last}"]]"#);
    let project = Project::new("table");
    project.write(
        "decompiled/kovaaks-files/shapes.txt",
        "ball  at -0.5029 0.251\ncube  at 0.25 0.75 0.6\n",
    );
    project.write(
        "decompiled/kovaaks-272222f0/14000.c",
        "\n// 140001000 FUN_140001000\n  param_1[4] = 0x40200000;\n  *(int *)(param_1 + 4) = 0;\n\n// 140002000 FUN_140002000\n  local_8 = 1.5;\n",
    );
    let check = |ball: &str, nearest: &str| {
        project.write(shapes, &long(ball));
        project.write(defaults, &keys(nearest));
        let found = constants(&project.0);
        let line = |file: &str, place: &str| {
            let name = format!("{file} *");
            format!("{name}\t{}\tkovaaks\t{place}\n", found[&name])
        };
        let lines = [
            line(shapes, "shapes *"),
            line(defaults, "0x140001000 + 0x140002000"),
        ];
        let known = "constants/game.json walk.read\t0.05\taimbeast\tBot 10\n";
        project.write(
            &format!("{LISTS}/read.tsv"),
            &format!("number\tvalue\tgame\tplace\n{known}{}", lines.concat()),
        );
    };
    check("0.251", "1.5");
    assert_eq!(problems(&project.0), Vec::<String>::new());
    for (ball, nearest) in [("0.6", "1.5"), ("0.251", "4")] {
        check(ball, nearest);
        project.is_blocked_for("are not at these places");
    }
}

/// Somebody allows a number without the words of the user.
#[test]
fn numbers_without_the_user_are_blocked() {
    let project = Project::new("allowed");
    project.write(
        "constants/game.json",
        r#"{"walk": {"old": 7.0, "read": 0.05, "farther": 1.25}}"#,
    );
    let list = format!("{LISTS}/allowed.tsv");
    let line = "number\tvalue\twhy\tchanges\tday\twords\nconstants/game.json walk.farther\t1.25\tnothing says it\thow far bots go\t2026-12-30\t";
    project.write(&list, line);
    project.is_blocked_for("lack a reason, what they change, the day or the words");
    project.write(&list, &format!("{line}yes, 1.25"));
    assert_eq!(problems(&project.0), Vec::<String>::new());
}

/// Somebody passes off a new number as an old one, after the list has come with a commit.
#[test]
fn the_old_list_does_not_grow() {
    let project = Project::new("old");
    for arguments in [
        &["init", "-q"][..],
        &["add", "."],
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@localhost",
            "commit",
            "-q",
            "-m",
            "test",
        ],
    ] {
        git(&project.0, arguments).expect("git is installed");
    }
    assert_eq!(problems(&project.0), Vec::<String>::new());
    project.write(
        "constants/game.json",
        r#"{"walk": {"old": 7.0, "read": 0.05, "farther": 1.25}}"#,
    );
    project.write(
        &format!("{LISTS}/unsourced.tsv"),
        "number\tvalue\nconstants/game.json walk.old\t7.0\ncore/walk/src/lib.rs 3.5\t1\nconstants/game.json walk.farther\t1.25\n",
    );
    project.is_blocked_for("which only gets shorter");
}

/// Old numbers that are gone leave the list.
#[test]
fn gone_numbers_leave_the_list() {
    let project = Project::new("gone");
    project.write("constants/game.json", r#"{"walk": {"read": 0.05}}"#);
    project.is_blocked_for("are gone or have changed");
}

/// Returns the 32-bit number at an address of a Windows program with 64 bits.
fn datum(program: &[u8], address: u64) -> Option<f32> {
    let bytes = |at: usize| program.get(at..at + 4)?.try_into().ok();
    let number = |at: usize| Some(u32::from_le_bytes(bytes(at)?) as usize);
    let head = number(0x3c)?;
    let (parts, size) = (number(head + 6)? & 0xffff, number(head + 20)? & 0xffff);
    let base = (number(head + 52)? as u64) << 32 | number(head + 48)? as u64;
    let away = usize::try_from(address.checked_sub(base)?).ok()?;
    let table = head + 24 + size;
    let place = (0..parts).find_map(|part| {
        let at = |field: usize| number(table + 40 * part + field);
        let begin = at(12)?;
        let inside = away
            .checked_sub(begin)
            .filter(|inside| *inside < at(16).unwrap_or(0))?;
        Some(at(20)? + inside)
    })?;
    Some(f32::from_le_bytes(bytes(place)?))
}

/// The constants of KovaaKs that the list names have these numbers in the installed game, which has to be the decompiled version.
#[test]
#[ignore = "needs the installed game"]
fn constants_of_kovaaks_have_these_numbers() {
    let program = fs::read(PROGRAM).expect("KovaaKs is installed");
    let is_wrong = |line: &Vec<String>| {
        let data = line[3].split_once(" DAT_").map(|(_, data)| data);
        data.is_some_and(|data| {
            let address = u64::from_str_radix(data, 16).unwrap_or(0);
            let found = datum(&program, address);
            wanted(&line[1])
                .iter()
                .any(|value| found != Some(*value as f32))
        })
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let wrong = list(&root, "read.tsv").into_iter().filter(is_wrong);
    let wrong: Vec<_> = wrong.map(|line| line.join(" | ")).collect();
    assert!(
        wrong.is_empty(),
        "BLOCKED: KovaaKs has other numbers there:\n{}\n{FIX}",
        shown(&wrong)
    );
}
