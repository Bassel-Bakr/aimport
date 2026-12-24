//! The props: one Markdown file for each setting of a game, in the folder of its feature (docs/app.md).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use convert::TRAINERS;

/// The fields that every prop has, in their order. `name` may follow.
const FIELDS: [&str; 7] = [
    "label",
    "scenario",
    "unit",
    "depends on",
    "status",
    "rules",
    "section",
];

/// The fields that may be empty.
const LISTS: [&str; 2] = ["depends on", "rules"];

/// The features, which are the same for each game.
const FEATURES: [&str; 17] = [
    "adaptive", "body", "crouch", "dash", "distance", "flight", "jump", "map", "movement", "path",
    "reaction", "score", "session", "spawn", "wall", "weapon", "zone",
];

/// The units of the settings.
const UNITS: [&str; 9] = [
    "–",
    "s",
    "cm",
    "cm/s",
    "cm/s²",
    "°",
    "°/s",
    "%",
    "shots/min",
];

/// How sure we are what a setting does.
const STATUSES: [&str; 3] = ["confirmed", "read", "inferred"];

/// Where a path in the scenario may begin besides the scenario itself, and the type there.
const STARTS: [(&str, &str); 2] = [("character", "Character"), ("bot", "Bot")];

/// The types of the model that only hold another one.
const WRAPPERS: [&str; 3] = ["Sourced", "Option", "Vec"];

/// The characters that no name of a file on Windows can have.
const FORBIDDEN: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

/// A prop.
struct Prop {
    /// Its file.
    path: PathBuf,
    /// Its fields, in their order.
    fields: Vec<(String, String)>,
    /// The text below them.
    text: String,
}

impl Prop {
    /// Reads a prop.
    fn read(path: PathBuf) -> Self {
        let code = fs::read_to_string(&path).expect("the prop is readable");
        let mut lines = code.lines();
        assert_eq!(lines.next(), Some("---"), "{}", path.display());
        let head = lines.by_ref().take_while(|line| *line != "---");
        let fields = head.map(|line| {
            let (key, value) = line.split_once(':').unwrap_or((line, ""));
            (key.to_owned(), value.trim().to_owned())
        });
        let fields = fields.collect();
        let text = lines.collect::<Vec<_>>().join("\n");
        Self { path, fields, text }
    }

    /// Returns the value of a field, which is empty if there is none.
    fn field(&self, key: &str) -> &str {
        let found = self.fields.iter().find(|(name, _)| name == key);
        found.map_or("", |(_, value)| value)
    }

    /// Returns the parts of a field that is a list.
    fn list(&self, key: &str) -> impl Iterator<Item = &str> {
        let parts = self.field(key).split(',').map(str::trim);
        parts.filter(|part| !part.is_empty())
    }

    /// Returns the name of its file.
    fn stem(&self) -> String {
        let stem = self.path.file_stem().expect("the file has a name");
        stem.to_string_lossy().into_owned()
    }

    /// Returns the name of its setting.
    fn name(&self) -> String {
        match self.field("name") {
            "" => self.stem(),
            name => name.to_owned(),
        }
    }

    /// Says what is wrong with the prop by itself.
    fn mistakes(&self) -> Vec<String> {
        let keys: Vec<_> = self.fields.iter().map(|(key, _)| key.as_str()).collect();
        let named = [&FIELDS[..], &["name"]].concat();
        let needs_name = self.name().contains(FORBIDDEN);
        let has_right_fields = keys == if needs_name { &named[..] } else { &FIELDS[..] };
        let is_empty = |key: &&str| !LISTS.contains(key) && self.field(key).is_empty();
        let checks = [
            (has_right_fields, "its fields are not the right ones"),
            (!FIELDS.iter().any(|key| is_empty(&key)), "a field is empty"),
            (UNITS.contains(&self.field("unit")), "its unit is unknown"),
            (
                STATUSES.contains(&self.field("status")),
                "its status is unknown",
            ),
            (!self.text.trim().is_empty(), "it has no text"),
        ];
        let wrong = checks.into_iter().filter(|(is_right, _)| !is_right);
        wrong.map(|(_, reason)| self.say(reason)).collect()
    }

    /// Says something about the prop.
    fn say(&self, what: &str) -> String {
        format!("{}: {what}", self.path.display())
    }
}

/// The public fields of each type of the model with the types that they hold, by the file and the name of the type.
type Types = BTreeMap<(PathBuf, String), BTreeMap<String, String>>;

/// Lists the files at or below a path.
fn files(path: &Path) -> Vec<PathBuf> {
    if path.is_file() {
        return vec![path.to_owned()];
    }
    let entries = fs::read_dir(path).expect("the folder is readable");
    let paths = entries.map(|entry| entry.expect("the folder is readable").path());
    paths.flat_map(|path| files(&path)).collect()
}

/// Returns a folder or file of the repository.
fn place(path: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    root.join(path)
}

/// Returns the name of the game that a trainer is for, as its folder has it.
fn games() -> impl Iterator<Item = String> {
    TRAINERS.iter().map(|game| game.name().to_lowercase())
}

/// Reads all props of a game. They are the Markdown files in folders called `props`.
fn props(game: &str) -> Vec<Prop> {
    let sources = place("core/trainers").join(game).join("src");
    let paths = files(&sources)
        .into_iter()
        .filter(|path| path.extension().is_some_and(|it| it == "md"));
    let props: Vec<_> = paths.map(Prop::read).collect();
    assert!(!props.is_empty(), "{game} has no props");
    props
}

/// Stops with all mistakes, if there are any.
fn stop_at(mistakes: impl IntoIterator<Item = String>) {
    let mistakes: Vec<_> = mistakes.into_iter().collect();
    assert!(mistakes.is_empty(), "\n{}", mistakes.join("\n"));
}

/// Returns the type that a field holds, without those around it.
fn held(kind: &str) -> String {
    let names = kind.split(|it: char| !it.is_alphanumeric() && it != '_');
    let mut names = names.filter(|name| !name.is_empty() && !WRAPPERS.contains(name));
    names.next().unwrap_or_default().to_owned()
}

/// Reads the types of the model from its source files. A field with a type is on a line of its own there.
fn types() -> Types {
    let folder = place("core/contracts/src");
    let mut paths = files(&folder.join("model"));
    paths.push(folder.join("model.rs"));
    let mut types = Types::new();
    for path in paths {
        let code = fs::read_to_string(&path).expect("the model is readable");
        let mut name = String::new();
        for line in code.lines() {
            if let Some(rest) = line.strip_prefix("pub struct ") {
                name = held(rest);
                types.insert((path.clone(), name.clone()), BTreeMap::new());
            }
            let field = line.strip_prefix("    pub ");
            let field = field.and_then(|line| line.strip_suffix(',')?.split_once(": "));
            let known = types.get_mut(&(path.clone(), name.clone()));
            if let (Some((field, kind)), Some(fields)) = (field, known) {
                fields.insert(field.to_owned(), held(kind));
            }
        }
    }
    types
}

/// Finds a type by its name, first in the file that names it and then in all others.
fn find<'a>(types: &'a Types, near: Option<&Path>, name: &str) -> Option<&'a (PathBuf, String)> {
    let mut found = types.keys().filter(|(_, it)| it == name);
    let first = found.clone().next();
    found
        .find(|(path, _)| Some(path.as_path()) == near)
        .or(first)
}

/// Follows the names of fields from a type on, and tells whether all of them exist.
fn leads_somewhere(types: &Types, start: &str, path: &[&str]) -> bool {
    let mut current = find(types, None, start);
    for field in path {
        let Some(key) = current else { return false };
        let Some(kind) = types[key].get(*field) else {
            return false;
        };
        current = find(types, Some(&key.0), kind);
    }
    true
}

/// Tells whether a place in the scenario exists.
fn exists(types: &Types, place: &str) -> bool {
    let path: Vec<_> = place.split('.').collect();
    let start = STARTS.into_iter().find(|(name, _)| *name == path[0]);
    leads_somewhere(types, "Scenario", &path)
        || start.is_some_and(|(_, kind)| leads_somewhere(types, kind, &path[1..]))
}

/// Every prop has all fields with values that exist, a text, and a name of its own.
#[test]
fn props_are_complete() {
    for game in games() {
        let props = props(&game);
        stop_at(props.iter().flat_map(Prop::mistakes));
        let mut names = BTreeSet::new();
        let again = props.iter().filter(|prop| !names.insert(prop.name()));
        stop_at(again.map(|prop| prop.say("another prop has its name")));
    }
}

/// Every prop is in the folder of a feature.
#[test]
fn props_belong_to_features() {
    for game in games() {
        let sources = place("core/trainers").join(&game).join("src");
        let is_placed = |prop: &Prop| {
            let folder = prop.path.parent().expect("the prop is in a folder");
            let folders = FEATURES.map(|feature| sources.join(feature).join("props"));
            folders.iter().any(|it| it == folder)
        };
        let props = props(&game);
        let wrong = props.iter().filter(|prop| !is_placed(prop));
        stop_at(wrong.map(|prop| prop.say("it is not in the props of a feature")));
    }
}

/// Every setting that another one depends on has a prop of the same game, and is not that one itself.
#[test]
fn props_depend_on_others() {
    for game in games() {
        let props = props(&game);
        let names: BTreeSet<_> = props.iter().map(Prop::name).collect();
        let wrong = props.iter().flat_map(|prop| {
            let others = prop.list("depends on");
            let wrong = others.filter(|other| !names.contains(*other) || prop.name() == **other);
            wrong.map(|other| prop.say(&format!("it cannot depend on {other}")))
        });
        stop_at(wrong);
    }
}

/// Every place in the scenario exists.
#[test]
fn places_in_the_scenario_exist() {
    let types = types();
    for game in games() {
        let props = props(&game);
        let places = props.iter().map(|prop| (prop, prop.field("scenario")));
        let wrong = places.filter(|(_, place)| *place != "none" && !exists(&types, place));
        stop_at(wrong.map(|(prop, place)| prop.say(&format!("{place} is not in the scenario"))));
    }
}

/// The search for places knows a wrong one. Types with the same name are told apart by their files.
#[test]
fn wrong_places_are_found() {
    let types = types();
    for place in [
        "time_limit",
        "character",
        "bot.patterns.first.sideways.half",
        "player.weapons.aiming.pattern.kicks",
        "points.strafes.tiers.end",
    ] {
        assert!(exists(&types, place), "{place}");
    }
    for place in [
        "",
        "speed",
        "bot.speed",
        "time_limit.min",
        "bot.patterns.kicks",
        "player.weapons.aiming.pattern.sideways",
    ] {
        assert!(!exists(&types, place), "{place}");
    }
}

/// Every rule of a prop is in the list of rules.
#[test]
fn rules_exist() {
    let rules = fs::read_to_string(place("docs/porting-followup.md")).expect("the rules exist");
    let heads = rules.lines().filter_map(|line| line.strip_prefix("## "));
    let known: BTreeSet<_> = heads.filter_map(|head| head.split(':').next()).collect();
    for game in games() {
        let props = props(&game);
        let wrong = props.iter().flat_map(|prop| {
            let wrong = prop.list("rules").filter(|rule| !known.contains(rule));
            wrong.map(|rule| prop.say(&format!("there is no rule {rule}")))
        });
        stop_at(wrong);
    }
}
