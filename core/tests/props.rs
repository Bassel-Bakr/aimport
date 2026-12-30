//! The props: one Markdown file for each setting of a game, in the folder of its feature (docs/app.md).
//!
//! Which settings need one comes from the code. All names that a game knows are in the tables of its trainer: in the
//! JSON files, and in the classes of `schema.rs`. Each of them that is a string of its own in the code needs a prop. The
//! tests do not see names that the code puts together, such as those of the numbered movement profiles, names that only
//! a table has, and whether a place or a unit is the right one.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use convert::TRAINERS;
use serde_json::Value;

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

/// The types of the neutral scenario that only hold another one.
const WRAPPERS: [&str; 3] = ["Sourced", "Option", "Vec"];

/// The characters that no name of a file on Windows can have.
const FORBIDDEN: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

/// Settings that the code only looks at to say what a conversion leaves out, so the report has all about them.
const LEFT_OUT: [(&str, &[&str]); 2] = [
    (
        "kovaaks",
        &[
            "AAAlpha",
            "AAFOV",
            "AAMaxSpeed",
            "AAMode",
            "AIMaxTargFOV",
            "AIMaxTargHealth",
            "AIMinTargHealth",
            "AccelSpeedModifier",
            "AirJumpExtraControl",
            "CircularSpread",
            "HealthRegainedonkill",
            "HurtboxDamage",
            "LOSReactDurationMax",
            "LifeStealPercent",
            "LockDirectionForDuration",
            "MaxSpeedModifier",
            "TrackHorizontal",
            "TrackVertical",
        ],
    ),
    (
        "aimbeast",
        &[
            "AimPunchBody",
            "AimPunchHead",
            "BlinkAngleMax",
            "BlinkAngleMin",
            "Containers",
            "EnableBlinkWallDetection?",
            "EnableJoinDirectionsBelowCooldown",
            "EnableMovement/FlyDodgeCooldown",
            "EnableMultipleJump?",
            "IdleChance",
            "Image Planes",
            "JetpackForceActivateWhenGrounded",
            "Override Movement Dir To Blink Dir?",
        ],
    ),
];

/// Settings that always get the same value, because no conversion uses what they do.
const FIXED: [(&str, &[&str]); 2] = [
    (
        "kovaaks",
        &[
            "DistScoreCondAcceptTime",
            "ForceParticleEffectsOn",
            "PerformanceThreshold",
        ],
    ),
    (
        "aimbeast",
        &[
            "A_Backwards_Actions",
            "A_Backwards_Times",
            "A_Forward_Actions",
            "A_Forward_Times",
            "A_Left_Actions",
            "A_Left_Times",
            "A_Left_Backwards_Actions",
            "A_Left_Backwards_Times",
            "A_Left_Forward_Actions",
            "A_Left_Forward_Times",
            "A_Right_Actions",
            "A_Right_Times",
            "A_Right_Backwards_Actions",
            "A_Right_Backwards_Times",
            "A_Right_Forward_Actions",
            "A_Right_Forward_Times",
            "CS_BonusPoints",
            "CS_BotBackLeftMov",
            "CS_BotBackMov",
            "CS_BotBackRightMov",
            "CS_BotForwardLeftMov",
            "CS_BotForwardMov",
            "CS_BotForwardRightMov",
            "CS_BotLeftMov",
            "CS_BotRightMov",
            "CS_CheckInterval",
            "CrouchMaxTime",
            "CrouchMinTime",
            "Cycle Bot Profiles Only with Events?",
            "EnableTimeCap?",
            "IdleMaxTime",
            "IdleMinTime",
            "LastEdited",
            "MapScale",
            "TimeCap",
        ],
    ),
];

/// Names of settings that the code only uses as the value of another one.
const VALUES: [(&str, &[&str]); 1] = [("kovaaks", &["FullyAuto"])];

/// Settings that the prop with another name is about, and that name.
const SHARED: [(&str, &str); 7] = [
    ("DivideByLifetime(ScorePerKill)", "DivideByLifetime"),
    ("Back Wall Detection Range", "Wall Detection Range"),
    ("Down Wall Detection Range", "Wall Detection Range"),
    ("Forward Wall Detection Range", "Wall Detection Range"),
    ("Left Wall Detection Range", "Wall Detection Range"),
    ("Right Wall Detection Range", "Wall Detection Range"),
    ("Up Wall Detection Range", "Wall Detection Range"),
];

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
            (!FIELDS.iter().any(is_empty), "a field is empty"),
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

/// The public fields of each type of the neutral scenario with the types that they hold, by the file and the name of
/// the type.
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
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = folder
        .ancestors()
        .nth(2)
        .expect("the crate is in core/tests");
    root.join(path)
}

/// Returns the name of the game that a trainer is for, as its folder has it.
fn games() -> impl Iterator<Item = String> {
    TRAINERS.iter().map(|game| game.name().to_lowercase())
}

/// Reads all props of a game. They are the Markdown files in folders called `props`.
fn props(game: &str) -> Vec<Prop> {
    let paths = sources(game, "md").into_iter();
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

/// Reads the types of the neutral scenario from its source files. A field with a type is on a line of its own there.
fn types() -> Types {
    let folder = place("core/contracts/src");
    let mut paths = files(&folder.join("scenario"));
    paths.push(folder.join("scenario.rs"));
    let mut types = Types::new();
    for path in paths {
        let code = fs::read_to_string(&path).expect("the neutral scenario is readable");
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

/// Lists the files of a trainer with an extension.
fn sources(game: &str, extension: &str) -> Vec<PathBuf> {
    let folder = place("core/trainers").join(game).join("src");
    let paths = files(&folder).into_iter();
    let has_it = |path: &PathBuf| path.extension().is_some_and(|it| it == extension);
    paths.filter(has_it).collect()
}

/// Returns the strings in a piece of code, without those in comments. None of them may go over several lines.
fn strings(code: &str) -> Vec<String> {
    let lines = code.lines().map(str::trim_start);
    let lines = lines.filter(|line| !line.starts_with("//"));
    let lines = lines.map(|line| line.replace("\\\"", "").replace("'\"'", ""));
    let parts = lines.flat_map(|line| {
        let parts = line.split('"').skip(1).step_by(2);
        parts.map(str::to_owned).collect::<Vec<_>>()
    });
    parts.collect()
}

/// Adds the names in a table of settings. Each is the first of two values, and the second one is its default.
fn add_names(table: &Value, names: &mut BTreeSet<String>) {
    match table {
        Value::Array(parts) => match &parts[..] {
            [Value::String(name), _] => _ = names.insert(name.clone()),
            _ => parts.iter().for_each(|part| add_names(part, names)),
        },
        Value::Object(parts) => parts.values().for_each(|part| add_names(part, names)),
        _ => {}
    }
}

/// Tells whether a file has the classes of a game with all their settings.
fn is_schema(path: &Path) -> bool {
    path.ends_with("schema.rs")
}

/// Returns the names of all settings that the tables of a trainer have. Those in the classes begin with a capital
/// letter, and other strings beside them, such as the ends of files, do not.
fn known(game: &str) -> BTreeSet<String> {
    let read = |path: PathBuf| fs::read_to_string(path).expect("the table is readable");
    let schemas = sources(game, "rs")
        .into_iter()
        .filter(|path| is_schema(path));
    let mut names: BTreeSet<_> = schemas.flat_map(|path| strings(&read(path))).collect();
    names.retain(|name| name.starts_with(char::is_uppercase));
    for path in files(&place("constants").join(game)) {
        let table = serde_json::from_str(&read(path)).expect("the table is JSON");
        add_names(&table, &mut names);
    }
    names
}

/// Returns the names of all settings that the code of a trainer has as strings, without its tests.
fn used(game: &str) -> BTreeSet<String> {
    let known = known(game);
    let is_test = |path: &Path| {
        let mut parts = path.components().map(|part| part.as_os_str());
        parts.any(|part| part == "tests" || part == "recorded")
            || path.ends_with("tests.rs")
            || path.ends_with("recorded.rs")
    };
    let paths = sources(game, "rs").into_iter();
    let paths = paths.filter(|path| !is_schema(path) && !is_test(path));
    let code = paths.map(|path| fs::read_to_string(path).expect("the code is readable"));
    let names = code.flat_map(|code| strings(&code));
    names.filter(|name| known.contains(name)).collect()
}

/// Returns the name that the prop of a setting may have instead of the setting's own one: that of a prop for
/// several settings, or one with `#` for each number.
fn shared(name: &str) -> String {
    if let Some((_, shared)) = SHARED.iter().find(|(it, _)| *it == name) {
        return (*shared).to_owned();
    }
    let mut short = String::new();
    for part in name.chars() {
        match part.is_ascii_digit() {
            true if short.ends_with('#') => {}
            true => short.push('#'),
            false => short.push(part),
        }
    }
    short
}

/// Returns the settings of a game that need no prop.
fn exceptions(game: &str) -> BTreeSet<&'static str> {
    let lists = LEFT_OUT.iter().chain(&FIXED).chain(&VALUES);
    let lists = lists.filter(|(it, _)| *it == game);
    lists.flat_map(|(_, names)| names.iter().copied()).collect()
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

/// Every setting that the code of a trainer names has a prop, or a reason for having none, and not both.
#[test]
fn settings_of_the_code_have_props() {
    for game in games() {
        let names: BTreeSet<_> = props(&game).iter().map(Prop::name).collect();
        let exceptions = exceptions(&game);
        let has_prop = |name: &str| names.contains(name) || names.contains(&shared(name));
        let used = used(&game);
        assert!(used.len() > 100, "{game} has more settings in its code");
        let wrong = used
            .iter()
            .filter(|name| has_prop(name) == exceptions.contains(name.as_str()));
        stop_at(wrong.map(|name| match has_prop(name) {
            true => format!("{game}: {name} has a prop, so it is no exception"),
            false => format!("{game}: {name} has no prop"),
        }));
    }
}

/// Every prop is about a setting that its game has.
#[test]
fn props_are_about_settings() {
    for game in games() {
        let known = known(&game);
        let names: BTreeSet<_> = known
            .iter()
            .flat_map(|name| [name.clone(), shared(name)])
            .collect();
        let props = props(&game);
        let wrong = props.iter().filter(|prop| !names.contains(&prop.name()));
        stop_at(wrong.map(|prop| prop.say("the game has no such setting")));
    }
}

/// Strings in comments, quotation marks in strings and single characters do not confuse the search for names.
#[test]
fn strings_are_found() {
    let code = r#"
        /// Not "this".
        ("First", 'x', '"'), ["Second \"name\"", "Third"]
    "#;
    assert_eq!(strings(code), ["First", "Second name", "Third"]);
}

/// Everything of a bot whose unit has seconds changes with the speed of its time (docs/porting-followup.md, C-124). The frames in which it moves and the camera do not.
#[test]
fn paces_are_known() {
    let text = std::fs::read_to_string(place("constants/kovaaks/paces.json"));
    let known: serde_json::Value =
        serde_json::from_str(&text.expect("the file is there")).expect("it is JSON");
    let props = props("kovaaks");
    let sections = [
        "Ability",
        "Bot",
        "Character",
        "Dodge profile",
        "Weapon",
        "Aim profile",
    ];
    for (list, unit) in [
        ("times", "s"),
        ("speeds", "cm/s"),
        ("accelerations", "cm/s²"),
    ] {
        let all = known[list].as_array().expect("it is a list").iter();
        let all: BTreeSet<_> = all.filter_map(serde_json::Value::as_str).collect();
        let is_own = |prop: &&Prop| {
            let is_other =
                ["MovementPhysicsTickInterval", "ViewBobTime"].contains(&prop.name().as_str());
            prop.field("unit") == unit && sections.contains(&prop.field("section")) && !is_other
        };
        let missing: Vec<_> = props
            .iter()
            .filter(is_own)
            .map(Prop::name)
            .filter(|name| !all.contains(name.as_str()))
            .collect();
        assert!(
            missing.is_empty(),
            "BLOCKED: {missing:?} have the unit {unit}, but bots with another speed would not change them. Put them into `{list}` in constants/kovaaks/paces.json."
        );
    }
}

/// Everything whose unit has centimetres grows with a scenario (docs/porting-followup.md, C-117).
#[test]
fn lengths_are_known() {
    let text = std::fs::read_to_string(place("constants/kovaaks/lengths.json"));
    let known: serde_json::Value =
        serde_json::from_str(&text.expect("the file is there")).expect("it is JSON");
    let known = known["lengths"].as_array().expect("it is a list").iter();
    let known: BTreeSet<_> = known
        .filter_map(|name| name.as_str().map(str::to_owned))
        .collect();
    let props = props("kovaaks");
    let has_length = |prop: &&Prop| matches!(prop.field("unit"), "cm" | "cm/s" | "cm/s²");
    let lengths: BTreeSet<_> = props.iter().filter(has_length).map(Prop::name).collect();
    assert_eq!(known, lengths);
}
