//! Finds the code on which a played run depends, so that a change of other code keeps what the tests remember (docs/tests.md).
//!
//! It begins at `play` of a trainer and follows each path to another file, such as `crate::zone::gates`. A file that gives methods to a type of such a file counts too, because nobody has to name it for
//! that. Comments and the layout of the code do not count.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;

/// The crates that take part in a run, with their names in the code and their folders.
pub const CRATES: [(&str, &str); 9] = [
    ("geometry", "geometry/src"),
    ("contracts", "contracts/src"),
    ("physics", "physics/src"),
    ("simulation", "simulation/src"),
    ("logic", "logic/src"),
    ("constants", "constants/src"),
    ("support", "support/src"),
    ("aimbeast", "trainers/aimbeast/src"),
    ("kovaaks", "trainers/kovaaks/src"),
];

/// The crate that converts, with its folder.
pub const CONVERTER: (&str, &str) = ("convert", "convert/src");

/// The trainers. What their first files do with each part of a file is followed one by one, because writing is there too.
const TRAINERS: [&str; 2] = ["aimbeast", "kovaaks"];

/// What a run takes from its scenario as a whole. Whoever remembers a run has to look at that itself.
const GIVEN: [&str; 2] = ["read", "look"];

/// The words of a file, and what they say about others.
struct Code {
    /// All words and signs, without comments.
    words: Vec<String>,
    /// The paths to things in other files.
    paths: Vec<Vec<String>>,
    /// The types and traits that it has.
    types: BTreeSet<String>,
}

/// All files by the names of their modules, such as `physics::obstacles`.
type Files = BTreeMap<String, Code>;

/// Returns two numbers that are only the same for the same thing.
pub fn mark(thing: &(impl Hash + ?Sized)) -> [u64; 2] {
    [0_u8, 1].map(|first| {
        let mut hasher = DefaultHasher::new();
        first.hash(&mut hasher);
        thing.hash(&mut hasher);
        hasher.finish()
    })
}

/// Splits code into words, texts and signs, without comments.
fn words(code: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut rest = code;
    while let Some(first) = rest.chars().next() {
        let length = match first {
            _ if first.is_whitespace() => {
                rest = rest.trim_start();
                continue;
            }
            _ if rest.starts_with("//") => {
                rest = rest.split_once('\n').map_or("", |(_, rest)| rest);
                continue;
            }
            '"' => text_length(rest),
            'r' if rest.starts_with("r\"") || rest.starts_with("r#\"") => raw_length(rest),
            '\'' => quote_length(rest),
            _ if rest.starts_with("::") => 2,
            _ if first.is_alphanumeric() || first == '_' => {
                let end = rest.find(|it: char| !it.is_alphanumeric() && it != '_');
                end.unwrap_or(rest.len())
            }
            _ => first.len_utf8(),
        };
        let (word, others) = rest.split_at(length);
        words.push(word.to_owned());
        rest = others;
    }
    words
}

/// Returns the length of a text in quotes at the start of some code.
fn text_length(code: &str) -> usize {
    let mut is_escaped = false;
    let end = code.char_indices().skip(1).find(|(_, it)| {
        let is_end = *it == '"' && !is_escaped;
        is_escaped = *it == '\\' && !is_escaped;
        is_end
    });
    end.map_or(code.len(), |(index, _)| index + 1)
}

/// Returns the length of a text at the start of some code in which nothing is escaped.
fn raw_length(code: &str) -> usize {
    let marks = code[1..].chars().take_while(|it| *it == '#').count();
    let end = format!("\"{}", "#".repeat(marks));
    let start = marks + 2;
    let found = code[start..].find(&end);
    found.map_or(code.len(), |index| start + index + end.len())
}

/// Returns the length of a character in quotes at the start of some code, or of the mark of a lifetime.
fn quote_length(code: &str) -> usize {
    let mut others = code.char_indices().skip(1);
    match others.next() {
        Some((_, '\\')) => code[3..].find('\'').map_or(code.len(), |index| index + 4),
        _ => match others.next() {
            Some((index, '\'')) => index + 1,
            _ => 1,
        },
    }
}

/// Tells whether a word can be a name.
fn is_name(word: &str) -> bool {
    word.starts_with(|it: char| it.is_alphabetic() || it == '_') && !word.starts_with("r\"")
}

/// Returns the paths that some words after `use` name, which can branch in braces.
fn branches(words: &[String], head: &[String]) -> Vec<Vec<String>> {
    let mut all = Vec::new();
    let mut path = head.to_vec();
    let mut index = 0;
    while index < words.len() {
        match words[index].as_str() {
            "{" => {
                let end = closing(words, index);
                all.extend(branches(&words[index + 1..end], &path));
                path.clear();
                index = end;
            }
            "," => {
                all.extend((path.len() > head.len()).then(|| path.clone()));
                path = head.to_vec();
            }
            "as" => index += 1,
            word if is_name(word) => path.push(word.to_owned()),
            _ => {}
        }
        index += 1;
    }
    all.extend((path.len() > head.len()).then_some(path));
    all
}

/// Returns where the brace at a place is closed.
fn closing(words: &[String], start: usize) -> usize {
    let mut depth = 0;
    let end = words[start..].iter().position(|word| {
        match word.as_str() {
            "{" => depth += 1,
            "}" => depth -= 1,
            _ => {}
        }
        depth == 0
    });
    end.map_or(words.len(), |end| start + end)
}

/// Returns all paths in some words.
fn paths(words: &[String]) -> Vec<Vec<String>> {
    let mut all = Vec::new();
    let mut index = 0;
    while index < words.len() {
        if words[index] == "use" {
            let end = words[index..].iter().position(|word| word == ";");
            let end = end.map_or(words.len(), |end| index + end);
            all.extend(branches(&words[index + 1..end], &[]));
            index = end;
        } else if is_name(&words[index]) {
            let mut path = vec![words[index].clone()];
            while words.get(index + 1).is_some_and(|word| word == "::")
                && words.get(index + 2).is_some_and(|word| is_name(word))
            {
                index += 2;
                path.push(words[index].clone());
            }
            all.extend((path.len() > 1).then_some(path));
        }
        index += 1;
    }
    all
}

/// Reads a file.
fn code(text: &str) -> Code {
    let words = words(text);
    let kinds = ["struct", "enum", "trait", "type", "union"];
    let types = words.windows(2).filter(|it| kinds.contains(&&*it[0]));
    Code {
        types: types.map(|it| it[1].clone()).collect(),
        paths: paths(&words),
        words,
    }
}

/// Reads all files in a folder but tests, whose modules are below another one.
fn read(folder: &Path, module: &str, files: &mut Files) {
    let entries = fs::read_dir(folder).expect("the folder is readable");
    for path in entries.map(|entry| entry.expect("the folder is readable").path()) {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        if name == "tests" {
            continue;
        }
        let own = match &*name {
            "mod" | "lib" => module.to_owned(),
            _ => format!("{module}::{name}"),
        };
        if path.is_dir() {
            read(&path, &own, files);
        } else if path.extension().is_some_and(|it| it == "rs") {
            let text = fs::read_to_string(&path).expect("the file is readable");
            files.insert(own, code(&text));
        }
    }
}

/// Returns the module with which a path in another one begins, and how many of its names that takes.
fn base(files: &Files, module: &str, path: &[String]) -> Option<(String, usize)> {
    let root = module.split("::").next()?;
    let first = path.first()?.as_str();
    let child = format!("{module}::{first}");
    if first == "crate" {
        return Some((root.to_owned(), 1));
    }
    if files.contains_key(&child) {
        return Some((child, 1));
    }
    if CRATES.iter().any(|(name, _)| *name == first) {
        return Some((first.to_owned(), 1));
    }
    let ups = path.iter().take_while(|it| *it == "super").count();
    let is_self = first == "self";
    let above = (0..ups).try_fold(module, |module, _| Some(module.rsplit_once("::")?.0))?;
    (ups > 0 || is_self).then(|| (above.to_owned(), ups + usize::from(is_self)))
}

/// Returns the module in which a path ends, and whether it is a module itself.
fn end(files: &Files, module: &str, path: &[String]) -> Option<(String, bool)> {
    let (mut found, mut used) = base(files, module, path)?;
    while let Some(name) = path.get(used) {
        let next = format!("{found}::{name}");
        if !files.contains_key(&next) {
            break;
        }
        found = next;
        used += 1;
    }
    Some((found, used == path.len()))
}

/// Returns where the names come from that a file takes from others.
fn names(files: &Files, module: &str, paths: &[Vec<String>]) -> HashMap<String, (String, bool)> {
    let known = paths
        .iter()
        .filter_map(|path| Some((path.last()?.clone(), end(files, module, path)?)));
    known.collect()
}

/// Returns the modules to which some paths of a file lead, also over a module that it has named before.
fn targets(files: &Files, module: &str, paths: &[Vec<String>]) -> BTreeSet<String> {
    let names = names(files, module, &files[module].paths);
    let found = paths.iter().filter_map(|path| {
        let direct = end(files, module, path);
        let over = || {
            let (known, _) = names
                .get(path.first()?)
                .filter(|(_, is_module)| *is_module)?;
            let mut whole = vec!["self".to_owned()];
            whole.extend_from_slice(&path[1..]);
            end(files, known, &whole)
        };
        Some(direct.or_else(over)?.0)
    });
    found.collect()
}

/// Tells whether a file gives methods to a type or a trait of some others.
fn extends(files: &Files, module: &str, others: &BTreeSet<String>) -> bool {
    let own = &files[module];
    let names = names(files, module, &own.paths);
    let starts = own.words.iter().enumerate();
    let mut starts = starts.filter(|(index, word)| {
        let before = index.checked_sub(1).map(|index| own.words[index].as_str());
        *word == "impl" && before.is_none_or(|it| ["}", ";", "]", "unsafe"].contains(&it))
    });
    starts.any(|(start, _)| {
        let head = own.words[start + 1..].iter();
        let head = head.take_while(|word| !["{", ";", "where"].contains(&&***word));
        let mut depth = 0;
        let mut outer = head.filter(|word| {
            match word.as_str() {
                "<" => depth += 1,
                ">" => depth -= 1,
                _ => {}
            }
            depth == 0
        });
        outer.any(|word| {
            let home = names.get(word).filter(|_| !own.types.contains(word));
            home.is_some_and(|(home, is_module)| !is_module && others.contains(home))
        })
    })
}

/// Returns the words of a function in the first file of a trainer, and of all others there that it calls.
fn function(words: &[String], name: &str, known: &mut BTreeSet<String>) -> Vec<String> {
    let start = words
        .windows(2)
        .position(|it| it[0] == "fn" && it[1] == name);
    let Some(start) = start.filter(|_| known.insert(name.to_owned())) else {
        return Vec::new();
    };
    let Some(open) = words[start..].iter().position(|word| word == "{") else {
        return Vec::new();
    };
    let end = closing(words, start + open);
    let body = &words[start..end];
    let calls = body.windows(4).filter(|it| {
        let is_elsewhere = it[1] == "::" && it[0] != "Self";
        it[3] == "(" && is_name(&it[2]) && !is_elsewhere
    });
    let others = calls.flat_map(|it| function(words, &it[2], known));
    let others: Vec<_> = others.collect();
    [body, &others].concat()
}

/// Returns the modules at which a run of a trainer begins, without those of some paths.
fn starts(files: &Files, trainer: &str, others: &[[&str; 2]]) -> BTreeSet<String> {
    let first = &files[trainer];
    let body = function(&first.words, "play", &mut BTreeSet::new());
    let mut paths = paths(&body);
    paths.retain(|path| !others.iter().any(|other| path == other));
    let names = names(files, trainer, &first.paths);
    let alone = body.windows(3).filter(|it| it[0] != "::" && it[2] != "::");
    let named = alone.filter_map(|it| Some(names.get(&it[1])?.0.clone()));
    let mut all = targets(files, trainer, &paths);
    all.extend(named);
    all.insert(trainer.to_owned());
    all
}

/// Returns all modules on which a run of a trainer depends, without what some paths need.
fn needed(files: &Files, trainer: &str, others: &[[&str; 2]]) -> BTreeSet<String> {
    let mut all = BTreeSet::new();
    let mut open: Vec<_> = starts(files, trainer, others).into_iter().collect();
    while !open.is_empty() {
        while let Some(module) = open.pop() {
            if all.insert(module.clone()) && !TRAINERS.contains(&&*module) {
                open.extend(targets(files, &module, &files[&module].paths));
            }
        }
        let others = files.keys().filter(|module| !all.contains(*module));
        open.extend(others.filter(|it| extends(files, it, &all)).cloned());
    }
    all
}

/// The modules on which something depends, and a mark for their code.
pub type Needed = (BTreeSet<String>, [u64; 2]);

/// Returns for each trainer on which modules its runs depend, first with those that read a file, then without what is [`GIVEN`].
pub fn all(core: &Path) -> Vec<(&'static str, [Needed; 2])> {
    let mut files = Files::new();
    for (name, folder) in CRATES {
        read(&core.join(folder), name, &mut files);
    }
    let trainers = TRAINERS.into_iter().map(|trainer| {
        let needed = [&[][..], &[GIVEN]].map(|others| {
            let needed = needed(&files, trainer, others);
            let code: Vec<_> = needed.iter().map(|it| (it, &files[it].words)).collect();
            let mark = mark(&code);
            (needed, mark)
        });
        (trainer, needed)
    });
    trainers.collect()
}

/// Returns all modules that take part in a conversion.
pub fn converter(core: &Path) -> Needed {
    let mut files = Files::new();
    for (name, folder) in CRATES.into_iter().chain([CONVERTER]) {
        read(&core.join(folder), name, &mut files);
    }
    let code = files.iter().map(|(name, code)| (name, &code.words));
    let mark = mark(&code.collect::<Vec<_>>());
    (files.into_keys().collect(), mark)
}
