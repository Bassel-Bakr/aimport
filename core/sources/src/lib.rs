//! Finds the numbers of the program that are neither in the code of a game nor allowed by the user (docs/constants.md, "Where a number comes from"). `build.rs` runs this
//! before the program, its window or the browser version is built, so none of them has such a number.

#[cfg(test)]
mod tests;

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The folder with the three lists.
pub const LISTS: &str = "core/sources/lists";

/// Numbers that are maths and nothing else: none, one, two, a half, and the degrees of a half and a whole turn.
const MATHS: [f64; 6] = [0.0, 1.0, 2.0, 0.5, 180.0, 360.0];

/// What somebody can do who has a number without a source.
pub const FIX: &str = "WHY: a number that somebody made up, tuned or measured until a check passes is a guess. It breaks on other computers, frame rates and scenarios.\n\
    FIX, in this order:\n  \
    1. Read what the game does there in `decompiled/`. Mostly it needs no number at all, so delete it.\n  \
    2. If the number is in the game, add a line to core/sources/lists/read.tsv with its place. The build looks there whether it is true:\n     \
    constants/aimbeast.json distance_tight.blind<TAB>0.05<TAB>aimbeast<TAB>AB_M_BOT 6865\n     \
    constants/convert.json trips.look<TAB>0.1<TAB>kovaaks<TAB>0x14102f7a0 DAT_143baf330\n  \
    3. If there is no other way, STOP and ask the user. Only the user can allow a number, and only a line in allowed.tsv with the day and the words of the user counts.\n\
    NEVER add a line to unsourced.tsv, and never change a number to get past this.";

/// Numbers by their place in the project, each with its value.
type Numbers = BTreeMap<String, String>;

/// Folders with files that are no code of the program.
const OTHERS: [&str; 5] = ["dist", "node_modules", "target", "tests", "core/sources"];

/// Files of code that only tests have.
const TESTS: [&str; 3] = ["tests", "recorded", "samples"];

/// Folders with the code of the program.
const CODE: [&str; 3] = ["core", "apps", "platform"];

/// Lists all files in a folder with an extension.
fn files(folder: &Path, extension: &str) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let paths = entries.map(|entry| entry.path());
    let found = paths.flat_map(|path| match path.is_dir() {
        true if OTHERS.iter().any(|name| path.ends_with(name)) => Vec::new(),
        true => files(&path, extension),
        false => vec![path],
    });
    let mut found: Vec<_> = found
        .filter(|path| path.extension().is_some_and(|it| it == extension))
        .collect();
    found.sort();
    found
}

/// Returns the place of a file in the project, with the same signs on all computers.
fn name(root: &Path, path: &Path) -> String {
    let name = path.strip_prefix(root).unwrap_or(path);
    name.to_string_lossy().replace('\\', "/")
}

/// Lists the files with the code of the program, without its tests.
pub fn code(root: &Path) -> Vec<PathBuf> {
    let files = CODE
        .iter()
        .flat_map(|folder| files(&root.join(folder), "rs"));
    let is_test = |path: &PathBuf| {
        let name = path.file_stem().and_then(|name| name.to_str());
        name.is_some_and(|name| TESTS.contains(&name))
    };
    files.filter(|path| !is_test(path)).collect()
}

/// Returns the lines of a list, each by its columns, without the first line.
pub fn list(root: &Path, name: &str) -> Vec<Vec<String>> {
    let text = fs::read_to_string(root.join(LISTS).join(name)).unwrap_or_default();
    let lines = text.lines().skip(1).filter(|line| !line.is_empty());
    let columns = |line: &str| line.split('\t').map(str::to_owned).collect();
    lines.map(columns).collect()
}

/// Reads the numbers in a line of text that are no part of a word, as they are written.
fn literals(line: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut word = String::new();
    for sign in line.chars().chain([' ']) {
        if sign.is_alphanumeric() || sign == '_' || (sign == '.' && !word.is_empty()) {
            word.push(sign);
            continue;
        }
        if word.starts_with(|sign: char| sign.is_ascii_digit()) {
            found.push(word.trim_end_matches('.').replace('_', ""));
        }
        word.clear();
    }
    found
}

/// Adds all numbers of a value as text. Those in the texts of rules count as well.
fn gather(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::Number(number) => found.push(number.to_string()),
        Value::String(text) => found.extend(literals(text)),
        Value::Array(values) => values.iter().for_each(|value| gather(value, found)),
        Value::Object(values) => values.values().for_each(|value| gather(value, found)),
        _ => {}
    }
}

/// Returns all numbers of a value in a short text, if there are any.
fn told(value: &Value) -> Option<String> {
    let mut found = Vec::new();
    gather(value, &mut found);
    let all = found.join(" ");
    let mark = all.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |mark, byte| {
        (mark ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    (!found.is_empty()).then(|| match all.len() {
        0..=80 => all,
        _ => format!("{} numbers #{mark:016x}", found.len()),
    })
}

/// Returns the numbers of all files in `constants`.
fn constants(root: &Path) -> Numbers {
    let folder = root.join("constants");
    let mut found = Numbers::new();
    for path in files(&folder, "json") {
        let name = name(root, &path);
        let text = fs::read_to_string(&path).unwrap_or_default();
        let Ok(all) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        let is_table = name.matches('/').count() > 1 && all.get("rules").is_none();
        let Value::Object(parts) = all.clone() else {
            found.extend(told(&all).map(|value| (format!("{name} *"), value)));
            continue;
        };
        if is_table {
            found.extend(told(&all).map(|value| (format!("{name} *"), value)));
            continue;
        }
        for (part, value) in &parts {
            let fields = value.as_object().into_iter().flatten();
            let fields = fields.filter_map(|(field, value)| {
                Some((format!("{name} {part}.{field}"), told(value)?))
            });
            found.extend(fields);
            if !value.is_object() {
                found.extend(told(value).map(|value| (format!("{name} {part}"), value)));
            }
        }
    }
    found
}

/// Returns the code of a line without its texts and without the places in lists, and nothing for a comment.
fn bare(line: &str) -> String {
    let line = line.trim();
    if line.starts_with("//") || line.starts_with('#') {
        return String::new();
    }
    let parts = line.split('"').step_by(2);
    let line = parts.collect::<Vec<_>>().join(" ");
    let mut parts = line.split('[');
    let first = parts.next().unwrap_or_default().to_owned();
    parts.fold(first, |line, part| {
        let is_place = line.ends_with(|sign: char| sign.is_alphanumeric() || ")]_".contains(sign));
        let rest = part.trim_start_matches(|sign: char| sign.is_ascii_digit());
        let is_place = is_place && rest.starts_with(']');
        format!("{line}[{}", if is_place { rest } else { part })
    })
}

/// Returns how often each number is written in each file of the code: those with a point, and whole ones that something is compared or multiplied with.
fn written(root: &Path) -> BTreeMap<String, usize> {
    let mut found = BTreeMap::new();
    for path in code(root) {
        let name = name(root, &path);
        let code = fs::read_to_string(&path).unwrap_or_default();
        for line in code.lines().map(bare) {
            let words: Vec<_> = line.split_whitespace().collect();
            let signs = ["<", ">", "<=", ">=", "==", "!=", "*", "/", "%"];
            let is_beside = |index: usize| {
                let around = [index.checked_sub(1), Some(index + 1)];
                let mut around = around
                    .into_iter()
                    .flatten()
                    .filter_map(|index| words.get(index));
                around.any(|word| signs.contains(word))
            };
            for (index, word) in words.iter().enumerate() {
                for number in literals(word) {
                    let Ok(value) = number.trim_end_matches(char::is_alphabetic).parse::<f64>()
                    else {
                        continue;
                    };
                    let counts = number.contains('.') || is_beside(index);
                    if counts && !MATHS.contains(&value) {
                        *found.entry(format!("{name} {number}")).or_default() += 1;
                    }
                }
            }
        }
    }
    found
}

/// Returns the first lines of some findings.
fn shown(found: &[String]) -> String {
    let rest = found.len().saturating_sub(200);
    let more = (rest > 0)
        .then(|| format!("\n  and {rest} more"))
        .unwrap_or_default();
    format!("  {}{more}", found[..found.len() - rest].join("\n  "))
}

/// Returns the numbers of a list that should be somewhere.
fn wanted(value: &str) -> Vec<f64> {
    let values = value.split(' ');
    values.filter_map(|value| value.parse().ok()).collect()
}

/// Reads a number of the decompiled code, which can also be the bits of one.
fn read(word: &str) -> Option<f32> {
    let bits = word.strip_prefix("0x").filter(|bits| bits.len() == 8);
    let bits = bits.and_then(|bits| u32::from_str_radix(bits, 16).ok());
    bits.map(f32::from_bits).or_else(|| word.parse().ok())
}

/// Tells whether a text of the decompiled code has a number.
fn has(text: &str, value: &str) -> bool {
    let wanted = wanted(value);
    let numbers = text.split(|sign: char| !(sign.is_ascii_alphanumeric() || ".-+".contains(sign)));
    let numbers: Vec<f32> = numbers.filter_map(read).collect();
    let is_there =
        |value: &f64| numbers.contains(&(*value as f32)) || numbers.contains(&(-*value as f32));
    !wanted.is_empty() && wanted.iter().all(is_there)
}

/// Returns the text at a place of the decompiled code: a line of a Blueprint by its number, a function of KovaaKs by its address, or a line of what AimPort wrote down from the files of a game by its first word.
/// Whole numbers in a function are left out, because most of them are places in the memory.
fn passage(folder: &Path, game: &str, place: &str) -> Option<String> {
    let Some(address) = place.strip_prefix("0x") else {
        let (class, first) = place.split_once(' ')?;
        let folder = folder.join(match game {
            "aimbeast" => game,
            _ => "kovaaks-files",
        });
        let text = fs::read_to_string(folder.join(format!("{class}.txt"))).ok()?;
        let mut lines = text.lines();
        let line = lines.find(|line| line.split_whitespace().next() == Some(first));
        return line.map(str::to_owned);
    };
    let file = folder.join(format!("kovaaks-272222f0/{}.c", address.get(..5)?));
    let text = fs::read_to_string(file)
        .ok()
        .filter(|_| game == "kovaaks")?;
    let (_, text) = text.split_once(&format!("\n// {address} "))?;
    let text = text.split("\n// 14").next()?;
    let words = text.split(|sign: char| !(sign.is_ascii_alphanumeric() || "_.-+".contains(sign)));
    let counts = |word: &&str| {
        let word = word.trim_start_matches(['-', '+']);
        let is_number = word.starts_with(|sign: char| sign.is_ascii_digit());
        word.starts_with("DAT_") || word.starts_with("0x") || (is_number && word.contains('.'))
    };
    Some(words.filter(counts).collect::<Vec<_>>().join(" "))
}

/// Tells whether a place of the decompiled code has a number. A constant that KovaaKs reads from its data (`DAT_`) only has to be in the function, and
/// `constants_of_kovaaks_have_these_numbers` compares it with the program.
fn is_there(folder: &Path, game: &str, place: &str, value: &str) -> bool {
    match place.split_once(" DAT_") {
        Some((function, data)) if game == "kovaaks" => passage(folder, game, function)
            .is_some_and(|text| text.contains(&format!("DAT_{data}"))),
        _ => passage(folder, game, place).is_some_and(|text| has(&text, value)),
    }
}

/// Tells whether some texts have every number of a value but 0, and whether there is any.
fn have_all(texts: &[String], value: &Value) -> bool {
    let mut found = Vec::new();
    gather(value, &mut found);
    found.retain(|number| number.parse() != Ok(0.0));
    let is_there = |number: &String| texts.iter().any(|text| has(text, number));
    !found.is_empty() && found.iter().all(is_there)
}

/// Tells whether every single number of a whole file of constants is at some places, which have ` + ` between them. If these end with `*`, each part of the file has a line that begins with its name.
fn is_table_there(root: &Path, game: &str, place: &str, name: &str) -> bool {
    let folder = root.join("decompiled");
    let text = fs::read_to_string(root.join(name)).unwrap_or_default();
    let Ok(table) = serde_json::from_str::<Value>(&text) else {
        return false;
    };
    if let (Some(class), Value::Object(parts)) = (place.strip_suffix(" *"), &table) {
        return parts.iter().all(|(part, value)| {
            let line = passage(&folder, game, &format!("{class} {}", part.to_lowercase()));
            line.is_some_and(|line| have_all(&[line], value))
        });
    }
    let texts = place
        .split(" + ")
        .map(|place| passage(&folder, game, place));
    let texts: Option<Vec<_>> = texts.collect();
    texts.is_some_and(|texts| have_all(&texts, &table))
}

/// Runs git in a project, and returns what it says.
fn git(root: &Path, arguments: &[&str]) -> Option<String> {
    let run = Command::new("git")
        .current_dir(root)
        .args(arguments)
        .output()
        .ok()?;
    let said = String::from_utf8_lossy(&run.stdout).into_owned();
    run.status.success().then_some(said)
}

/// Tells how many of a number are in the lists.
fn count(known: &BTreeSet<[String; 2]>, name: &str) -> usize {
    let lines = known.iter().filter(|line| line[0] == name);
    lines.filter_map(|line| line[1].parse::<usize>().ok()).sum()
}

/// Lists the numbers that are in none of the lists. Those of the code may only be there as often as a list says.
fn unknown(root: &Path) -> Vec<String> {
    let lists = ["read.tsv", "allowed.tsv", "unsourced.tsv"];
    let lines = lists.into_iter().flat_map(|name| list(root, name));
    let known: BTreeSet<_> = lines
        .filter_map(|line| Some([line.first()?.clone(), line.get(1)?.clone()]))
        .collect();
    let new = constants(root)
        .into_iter()
        .map(|(name, value)| [name, value]);
    let new = new.filter(|number| !known.contains(number));
    let new = new.map(|[name, value]| format!("{name} = {value}"));
    let more = written(root)
        .into_iter()
        .map(|(name, found)| (count(&known, &name), name, found));
    let more = more.filter(|(known, _, found)| found > known);
    let more =
        more.map(|(known, name, found)| format!("{name}, {found} times, {known} of them known"));
    new.chain(more).collect()
}

/// Lists the places that the decompiled code does not have, or without that number. If that code is not on this computer, only their form counts.
fn untrue(root: &Path) -> Vec<String> {
    let folder = root.join("decompiled");
    let is_wrong = |line: &Vec<String>| {
        let [name, value, game, place] = &line[..] else {
            return true;
        };
        let is_known = ["aimbeast", "kovaaks"].contains(&game.as_str());
        let is_found = || match name.strip_suffix(" *") {
            Some(name) => is_table_there(root, game, place, name),
            None => is_there(&folder, game, place, value),
        };
        !is_known || (folder.exists() && !is_found())
    };
    let wrong = list(root, "read.tsv").into_iter().filter(is_wrong);
    wrong.map(|line| line.join(" | ")).collect()
}

/// Lists the allowed numbers that lack why somebody picked them, what they change, the day or the words of the user.
fn unasked(root: &Path) -> Vec<String> {
    let is_day = |day: &str| {
        let parts: Vec<_> = day.split('-').collect();
        parts.len() == [(); 3].len() && parts.iter().all(|part| part.parse::<u32>().is_ok())
    };
    let is_wrong = |line: &Vec<String>| match &line[..] {
        [_, _, why, changes, day, words] => {
            let is_empty = |text: &&String| text.trim().is_empty();
            !is_day(day) || [why, changes, words].iter().any(is_empty)
        }
        _ => true,
    };
    let wrong = list(root, "allowed.tsv").into_iter().filter(is_wrong);
    wrong.map(|line| line.join(" | ")).collect()
}

/// Lists the old numbers that are gone or have changed.
fn gone(root: &Path) -> Vec<String> {
    let (found, written) = (constants(root), written(root));
    let is_gone = |line: &Vec<String>| match &line[..] {
        [name, value] => {
            let least = value.parse().unwrap_or(usize::MAX);
            found.get(name) != Some(value) && written.get(name).is_none_or(|found| *found < least)
        }
        _ => true,
    };
    let gone = list(root, "unsourced.tsv").into_iter().filter(is_gone);
    gone.map(|line| line.join(" | ")).collect()
}

/// Lists the old numbers that were not in the list in the commit with which it came.
fn added(root: &Path) -> Vec<String> {
    let path = format!("{LISTS}/unsourced.tsv");
    let births = git(
        root,
        &["log", "--diff-filter=A", "--format=%H", "--", &path],
    )
    .unwrap_or_default();
    let first = births.lines().last();
    let Some(first) = first.and_then(|commit| git(root, &["show", &format!("{commit}:{path}")]))
    else {
        return Vec::new();
    };
    let first: BTreeMap<_, _> = first
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .collect();
    let count = |text: &str| text.parse::<usize>().ok();
    let is_new = |line: &Vec<String>| match &line[..] {
        [name, value] => first.get(name.as_str()).is_none_or(|old| {
            let fewer = count(old)
                .zip(count(value))
                .is_some_and(|(old, new)| new <= old);
            old != value && !fewer
        }),
        _ => true,
    };
    let new = list(root, "unsourced.tsv").into_iter().filter(is_new);
    new.map(|line| line.join(" | ")).collect()
}

/// Returns everything that is wrong with the numbers of a project, with what to do about it. The program is only built if there is nothing.
pub fn problems(root: &Path) -> Vec<String> {
    let path = format!("{LISTS}/unsourced.tsv");
    let all = [
        (unknown(root), "have no source".to_owned(), FIX),
        (
            untrue(root),
            "are not at these places of the decompiled code".to_owned(),
            FIX,
        ),
        (
            unasked(root),
            "lack a reason, what they change, the day or the words of the user in allowed.tsv"
                .to_owned(),
            FIX,
        ),
        (
            added(root),
            format!("were added to {path}, which only gets shorter"),
            FIX,
        ),
        (
            gone(root),
            format!(
                "are gone or have changed. FIX: delete their lines from {path}, or lower their count"
            ),
            "",
        ),
    ];
    let wrong = all.into_iter().filter(|(found, ..)| !found.is_empty());
    let told = wrong.map(|(found, what, fix)| {
        format!(
            "BLOCKED: {} numbers {what}:\n{}\n{fix}",
            found.len(),
            shown(&found)
        )
    });
    told.collect()
}
