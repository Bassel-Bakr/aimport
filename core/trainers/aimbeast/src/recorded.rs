//! Helps the tests of all features to compare AimPort with tables that were recorded from Aimbeast's
//! bytecode (docs/porting-followup.md, C-028). They are in `core/tests/recorded/aimbeast`. The header of
//! a table says whether it comes from the installed game or from an older export.
//!
//! Each row becomes a file with its settings. Tests compare what AimPort reads from that, or what it
//! writes, with what the game does.

use crate::file::files::Files;
use crate::file::files::Profile;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::encode;
use crate::file::parts::number;
use crate::file::parts::scenario_text;
use crate::file::parts::text;
use crate::file::presets::Preset;
use crate::file::schema::BOT;
use crate::file::schema::CHARACTER;
use crate::file::schema::Class;
use crate::file::schema::Kind;
use crate::file::schema::MOVEMENT;
use crate::file::schema::WEAPON;
use crate::read::bots::Entry;
use crate::read::bots::ReadBots;
use crate::read::bots::Rules;
use crate::read::bots::read_all;
use crate::read::player;
use crate::weapon::read::Stances;
use crate::write;
use contracts::Effort;
use contracts::Part;
use contracts::model::BotKind;
use contracts::model::Bots;
use contracts::model::Scenario;
use contracts::model::Sourced;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Pattern;
use contracts::model::profiles::Player;
use contracts::model::profiles::Range;
use contracts::model::profiles::Weapon;
use contracts::report::Report;
use contracts::trainer::FileName;
use support::recorded::Row;

/// Name of every file.
pub(crate) const NAME: &str = "file";

/// The presets of a new file.
type Presets = &'static [(&'static str, Preset)];

/// Builds a record from the text of a table, with the type that its class says.
pub(crate) fn record(class: &Class, name: &'static str, cell: &str) -> NamedValue {
    let value = match class.kind(name) {
        Some(Kind::Bool) => Value::Bool(["yes", "1"].contains(&cell)),
        Some(Kind::Int) => Value::Int(cell.parse().expect("the cell is a whole number")),
        Some(Kind::Float) => number(cell.parse().expect("the cell is a number")),
        _ => scenario_text(cell),
    };
    (name, value)
}

/// Builds records from the cells of a row.
pub(crate) trait Records {
    /// Returns the records of a row for some settings that its columns name, if it has them.
    fn records(&self, class: &Class, names: &[&'static str]) -> Vec<NamedValue>;
}

impl Records for Row<'_> {
    /// Returns the records of a row for some settings that its columns name, if it has them.
    fn records(&self, class: &Class, names: &[&'static str]) -> Vec<NamedValue> {
        let names = names.iter().filter(|name| self.text(name) != "-");
        let records = names.map(|name| record(class, name, self.text(name)));
        records.collect()
    }
}

/// Builds a record for both ends of a range.
pub(crate) fn both([min, max]: [&'static str; 2], value: f64) -> [NamedValue; 2] {
    [(min, number(value)), (max, number(value))]
}

/// Builds a file with some records.
pub(crate) fn file(class: &Class, records: Vec<NamedValue>) -> Part {
    Part {
        name: NAME.to_owned(),
        extension: class.extension,
        content: encode(class, records).expect("the records are small"),
    }
}

/// Gives a function the files of a scenario.
pub(crate) fn with_files<T>(files: &[Part], read: impl FnOnce(&mut Files) -> T) -> T {
    let find = |name: &FileName| {
        let mut files = files.iter();
        let found =
            files.find(|file| format!("{}.{}", file.name, file.extension) == name.to_string());
        found.map(|file| file.content.clone())
    };
    read(&mut Files::new(&find, &mut Report::default()))
}

/// Reads a bot with these records whose movement profiles all have some others.
pub(crate) fn read_bots(bot: Vec<NamedValue>, profile: Vec<NamedValue>) -> ReadBots {
    let entries = [Entry {
        name: NAME.to_owned(),
        weight: 1.0,
        group: 0,
    }];
    let rules = Rules {
        player: Movement::default(),
        gravity: 1.0,
        only_headshots: false,
        delay: Range::default(),
        free_radius: 0.0,
        free_box: None,
        knockback: [1.0, 0.0],
        slows: false,
        blocked: None,
    };
    with_files(&[file(&BOT, bot), file(&MOVEMENT, profile)], |files| {
        read_all(&entries, &rules, files)
    })
}

/// Reads such a bot alone.
pub(crate) fn read_bot(bot: Vec<NamedValue>, profile: Vec<NamedValue>) -> Sourced<Bot> {
    let kind = read_bots(bot, profile).kinds.remove(0);
    kind.profile.expect("the bot is there")
}

/// Returns the records of a bot that only moves with its movement profile.
pub(crate) fn moving() -> Vec<NamedValue> {
    vec![
        ("EnableBotMovement?", Value::Bool(true)),
        ("MovementProfile01", text(NAME)),
        ("MovementSpeed", number(1000.0)),
        ("JumpVelocity", number(600.0)),
        ("DisableWallDetection?", Value::Bool(true)),
    ]
}

/// Reads a player with a weapon that has these records.
pub(crate) fn read_player(weapon: Vec<NamedValue>) -> Sourced<Player> {
    let character = vec![("Weapon", text(NAME))];
    let stances = Stances {
        aims: true,
        crouches: true,
    };
    with_files(
        &[file(&CHARACTER, character), file(&WEAPON, weapon)],
        |files| player::read(NAME, stances, files),
    )
}

/// Reads such a weapon alone.
pub(crate) fn read_weapon(weapon: Vec<NamedValue>) -> Sourced<Weapon> {
    read_player(weapon).value.weapons.remove(0)
}

/// Returns a scenario with one bot, and a player who has a weapon.
pub(crate) fn scenario(bot: Bot, weapon: Weapon) -> Scenario {
    let mut player = read_player(Vec::new());
    player.value.weapons = vec![Sourced::unsourced(weapon)];
    let kind = BotKind {
        name: NAME.to_owned(),
        weight: 1.0,
        profile: Some(Sourced::unsourced(bot)),
    };
    Scenario {
        character: Sourced::unsourced(NAME.to_owned()),
        map: Sourced::unsourced(NAME.to_owned()),
        player: Some(player),
        bots: Sourced::unsourced(Bots {
            count: 1,
            kinds: vec![kind],
            ..Bots::default()
        }),
        ..Scenario::default()
    }
}

/// Writes a scenario and returns its first file of a class.
pub(crate) fn written(model: &Scenario, class: &'static Class, presets: Presets) -> Profile {
    let new = write::write(model, Effort::Quick, &mut Report::default());
    let files = new.expect("the scenario can be written").parts;
    let mut names = files
        .iter()
        .filter(|file| file.extension == class.extension);
    let name = names.next().expect("there is such a file").name.clone();
    with_files(&files, |files| files.load(class, presets, &name))
}

/// Speed of the bots in the tables.
pub(crate) const SPEED: f64 = 1000.0;

/// Step of the time in the tables.
pub(crate) const STEP: f64 = 0.01;

/// Reads the first pattern of a bot that moves, with these records and this movement profile.
pub(crate) fn read_pattern(bot: Vec<NamedValue>, profile: Vec<NamedValue>) -> Sourced<Pattern> {
    let bot = [moving(), bot].concat();
    read_bot(bot, profile).value.patterns.remove(0)
}

/// Reads changes such as `0.00:Left 1.00:Right`.
pub(crate) fn changes(cell: &str) -> Vec<(f64, &str)> {
    let words = cell.split(' ').filter_map(|word| word.split_once(':'));
    let changes = words.map(|(time, way)| (time.parse().expect("the cell has times"), way));
    changes.collect()
}
