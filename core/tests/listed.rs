//! Every function of both games that affects play has a line in `docs/game-functions.md`, or one that says why it does not. The decompiled code is not part of
//! the repository, so this passes with a note without the folder `decompiled/`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// The Blueprints of Aimbeast that play a scenario.
const BLUEPRINTS: [&str; 13] = [
    "AB_Bot_Controller",
    "AB_C_Trainer",
    "AB_M_BOT",
    "AB_Projectile",
    "AI_Spawn",
    "AI_Spawner_Manager",
    "Aimbeast_Functions_Lib",
    "Container",
    "LaunchPad",
    "Main_GI",
    "P_Spawn",
    "T_HUD",
    "Teleporter",
];

/// The addresses between which the functions of KovaaKs itself lie in the build 272222f0, and not those of its engine. That is only roughly so: some of its own are outside, and this test does not
/// look for these.
const OWN: [&str; 2] = ["140f00000", "141500000"];

/// Returns the folder of the repository.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The part of the list for functions that do not affect play, so nobody has to look at what they call.
const IDLE: &str = "### Functions of KovaaKs that do not affect play";

/// Returns the list.
fn list() -> String {
    fs::read_to_string(root().join("docs/game-functions.md")).expect("the list is there")
}

/// Returns what stands between backticks in the tables of a text.
fn listed(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter(|line| line.starts_with('|'))
        .flat_map(|line| line.split('`').skip(1).step_by(2))
        .map(str::to_owned)
        .collect()
}

/// Returns the functions of the list whose calls matter.
fn followed(text: &str) -> BTreeSet<String> {
    let (before, rest) = text.split_once(IDLE).unwrap_or((text, ""));
    let after = rest.split_once("\n## ").map_or("", |(_, after)| after);
    let first = |line: &str| line.split('`').nth(1).map(str::to_owned);
    let rows = before
        .lines()
        .chain(after.lines())
        .filter(|line| line.starts_with("| `14"));
    rows.filter_map(first).collect()
}

/// Returns the name under which the list has a function of a Blueprint: without what the engine adds for keys, time lines and answers of a server, and with `N`
/// for its number.
fn plain(name: &str) -> String {
    let name = name.split("_K2Node_").next().unwrap_or(name);
    let name = name.split("__").next().unwrap_or(name);
    let is_mark = |end: &str| end.len() == 32 && end.chars().all(|it| it.is_ascii_hexdigit());
    let is_number = |end: &str| !end.is_empty() && end.chars().all(|it| it.is_ascii_digit());
    let name = match name.rsplit_once('_') {
        Some((begin, end)) if is_mark(end) => begin.to_owned(),
        Some((begin, end)) if is_number(end) => format!("{begin}_N"),
        _ => name.to_owned(),
    };
    let numbered = name.strip_prefix("Event").and_then(|rest| {
        let rest = rest.strip_prefix(|it: char| it.is_ascii_digit())?;
        Some(format!("EventN{rest}"))
    });
    numbered.unwrap_or(name)
}

/// Returns the names of all functions and events in the text of a Blueprint.
fn names(text: &str) -> BTreeSet<String> {
    let functions = text.lines().filter_map(|line| line.strip_prefix("=== "));
    let functions = functions.filter_map(|line| Some(line.split_once("  (")?.0));
    let events = text
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("---- entry for: "));
    let all = functions.chain(events).map(str::trim);
    all.filter(|name| !name.contains("DelegateSignature") || name.contains("K2Node"))
        .filter(|name| !name.starts_with("ExecuteUbergraph"))
        .map(plain)
        .collect()
}

/// Every function of the Blueprints that play a scenario of Aimbeast is in the list.
#[test]
fn blueprints_are_listed() {
    let listed = listed(&list());
    let folder = root().join("decompiled/aimbeast");
    let missing = BLUEPRINTS.into_iter().filter_map(|blueprint| {
        let Ok(text) = fs::read_to_string(folder.join(format!("{blueprint}.txt"))) else {
            println!("{blueprint} is not there, so nobody looks at it");
            return None;
        };
        let missing: Vec<_> = names(&text)
            .into_iter()
            .filter(|name| !listed.contains(name))
            .collect();
        (!missing.is_empty()).then_some((blueprint, missing))
    });
    let missing: Vec<_> = missing.collect();
    assert!(
        missing.is_empty(),
        "these functions have no line in docs/game-functions.md. Read them in the game, and write down where they are here or what proves that they do not affect play: {missing:#?}"
    );
}

/// Every function of KovaaKs itself that one of the list calls is in the list too.
#[test]
fn functions_of_kovaaks_are_listed() {
    let text = list();
    let (listed, followed) = (listed(&text), followed(&text));
    let folder = root().join("decompiled/kovaaks-272222f0");
    let Ok(index) = fs::read_to_string(folder.join("index.tsv")) else {
        println!("KovaaKs is not there, so nobody looks at it");
        return;
    };
    let known: BTreeSet<&str> = index
        .lines()
        .filter_map(|line| line.split('\t').next())
        .collect();
    let is_own = |address: &str| (OWN[0]..OWN[1]).contains(&address);
    let mut missing = BTreeMap::new();
    for file in fs::read_dir(&folder).expect("the folder is readable") {
        let path = file.expect("the folder is readable").path();
        if path.extension().is_none_or(|it| it != "c") {
            continue;
        }
        let code = String::from_utf8_lossy(&fs::read(&path).expect("it is readable")).into_owned();
        let mut caller = "";
        for line in code.lines() {
            if let Some(start) = line.strip_prefix("// 14") {
                caller = line.get(3..12).filter(|_| start.len() > 7).unwrap_or("");
            } else if followed.contains(caller) {
                let called = line.split("FUN_").skip(1).filter_map(|it| it.get(..9));
                let called = called.filter(|it| is_own(it) && !listed.contains(*it));
                let called = called.filter(|it| known.contains(it));
                missing.extend(called.map(|it| (it.to_owned(), caller.to_owned())));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "these functions of KovaaKs have no line in docs/game-functions.md, but the one behind each calls it: {missing:#?}"
    );
}
