//! What must hold for every game, and between every two games, in the list. A
//! new game is checked as soon as it is there. The keys of the player are those of its source (docs/porting-followup.md, C-122).

use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use contracts::draft::{Draft, Order};
use contracts::problem::Problem;
use contracts::report::{Entry, Outcome, Report};
use contracts::scenario::profiles::{Half, Possession, Range, Recording, Step};
use contracts::scenario::{Bots, Points, Scenario, Sourced};
use contracts::scene::Show;
use contracts::take::{Saved, Take};
use contracts::trainer::{FindFile, Playing, Trainer, extensions, find_nothing};
use contracts::{Effort, NewScenario, Options};
use convert::{TRAINERS, convert, find};

mod common;

/// Builds a scenario that every game can have.
fn basic() -> Scenario {
    let mut bots = Bots::default();
    bots.add("Bot", 2.0, 0);
    bots.add("Other bot", 1.0, 0);
    bots.count = 3;
    Scenario {
        name: Sourced::unsourced("Scenario".to_owned()),
        time_limit: Sourced::unsourced(45.0),
        time_scale: Sourced::unsourced(1.0),
        points: Points {
            per_kill: Sourced::unsourced(10.0),
            ..Points::default()
        },
        character: Sourced::unsourced("Character".to_owned()),
        map: Sourced::unsourced("Map".to_owned()),
        bots: Sourced::unsourced(bots),
        ..Scenario::default()
    }
}

/// Changes one rule of a scenario.
type Change = fn(&mut Scenario);

/// Rules that at least one game has, each with its name.
const CHANGES: &[(&str, Change)] = &[
    ("nothing", |_| {}),
    ("time limit", |s| s.time_limit.value = 90.5),
    ("long time limit", |s| s.time_limit.value = 4000.0),
    ("infinite time", |s| s.infinite_time.value = true),
    ("time scale", |s| s.time_scale.value = 1.25),
    ("time for a kill", |s| s.time_per_kill.value = 2.0),
    ("kill limit", |s| s.kill_limit.value = Some(20.0)),
    ("damage limit", |s| s.damage_limit.value = Some(500.0)),
    ("miss limit", |s| s.miss_limit.value = Some(3.0)),
    ("player lives", |s| s.player_lives.value = Some(1.0)),
    ("more player lives", |s| s.player_lives.value = Some(3.0)),
    ("bot lives", |s| s.bot_lives.value = vec![1.0; 3]),
    ("no points", |s| s.points.per_kill.value = 0.0),
    ("small points", |s| s.points.per_kill.value = 0.25),
    ("by lifetime", |s| s.points.by_lifetime.value = true),
    ("hits", |s| {
        s.points.per_body_hit.value = 3.0;
        s.points.per_headshot.value = 3.0;
    }),
    ("headshots", |s| {
        s.points.per_body_hit.value = 3.0;
        s.points.per_headshot.value = 6.0;
    }),
    ("only headshots", |s| {
        s.points.per_headshot.value = 6.0;
        s.points.only_headshots.value = true;
    }),
    ("damage", |s| s.points.per_damage.value = 0.5),
    ("capped damage", |s| {
        s.points.per_damage.value = 0.5;
        s.points.capped_damage.value = true;
    }),
    ("direct hits", |s| {
        s.points.per_midair_direct.value = 2.0;
        s.points.per_any_direct.value = 1.0;
    }),
    ("race", |s| {
        s.points.per_kill.value = 0.0;
        s.points.per_second_left.value = 5.0;
        s.losses.per_miss.value = 1.0;
        s.kill_limit.value = Some(20.0);
    }),
    ("slow race without a kill limit", |s| {
        s.time_scale.value = 0.8;
        s.points.per_kill.value = 0.0;
        s.points.per_second_left.value = 5.0;
        s.bot_lives.value = vec![1.0; 3];
    }),
    ("multiplied race", |s| {
        s.multipliers.time_left.value = 1.0;
        s.losses.per_miss.value = 1.0;
        s.kill_limit.value = Some(20.0);
    }),
    ("points for the time left", |s| {
        s.points.per_second_left.value = 5.0;
    }),
    ("misses", |s| s.losses.per_miss.value = 0.5),
    ("other losses", |s| {
        s.losses.per_damage_taken.value = 1.0;
        s.losses.per_death.value = 2.0;
        s.losses.per_any_direct_taken.value = 4.0;
        s.losses.per_reload.value = 5.0;
    }),
    ("accuracy", |s| s.multipliers.accuracy.value = 1.0),
    ("root of accuracy", |s| s.multipliers.accuracy.value = 0.5),
    ("accuracy twice", |s| s.multipliers.accuracy.value = 2.0),
    ("efficiencies", |s| {
        s.multipliers.damage_efficiency.value = 0.5;
        s.multipliers.kill_efficiency.value = 1.0;
    }),
    ("two multipliers", |s| {
        s.multipliers.critical_rate.value = 1.0;
        s.multipliers.damage_done.value = 1.0;
    }),
    ("field of view", |s| {
        s.field_of_view.value = Some(Range::new(98.0, 103.0));
    }),
    ("more multipliers", |s| {
        s.multipliers.accuracy.value = 1.0;
        s.multipliers.kills_per_death.value = 1.0;
        s.multipliers.time_left.value = 1.0;
    }),
];

/// Writes a scenario as files of a game.
fn write(game: &dyn Trainer, scenario: &Scenario) -> NewScenario {
    let new = game.write(scenario, Effort::Quick.into(), &mut Report::default());
    new.expect("the scenario can be written")
}

/// Tells whether a name is the same, or also has the names of scenarios.
fn is_name(found: &str, name: &str) -> bool {
    found == name || found.ends_with(&format!(" - {name}"))
}

/// Calls a check with every two games, and with each game twice.
fn for_every_pair(check: impl Fn(&dyn Trainer, &dyn Trainer, &str)) {
    for source in TRAINERS {
        for target in TRAINERS {
            let pair = format!("{} to {}", source.name(), target.name());
            check(*source, *target, &pair);
        }
    }
}

/// A conversion keeps the basic scenario.
#[test]
fn basic_settings_are_kept() {
    for_every_pair(|source, target, pair| {
        let mut scenario = basic();
        scenario.time_scale.value = 0.75;
        scenario.kill_limit.value = Some(20.0);
        scenario.multipliers.accuracy.value = 1.0;
        let file = write(source, &scenario);
        let find_file = common::find_in(&file);
        let converted = common::check_conversion(source, target, &file.content, &find_file);
        let (new, _) = converted.expect(pair);
        let found = target.read(&new.content, "File", &common::find_in(&new));
        let (found, _) = found.expect(pair);
        assert_eq!(found.time_limit.value, 45.0, "{pair}");
        assert_eq!(found.time_scale.value, 0.75, "{pair}");
        assert_eq!(found.kill_limit.value, Some(20.0), "{pair}");
        assert_eq!(found.points.per_kill.value, 10.0, "{pair}");
        assert_eq!(found.multipliers.accuracy.value, 1.0, "{pair}");
        assert!(is_name(&found.character.value, "Character"), "{pair}");
        assert!(is_name(&found.map.value, "Map"), "{pair}");
        let bots = &scenario.bots.value;
        assert_eq!(found.bots.value.count, bots.count, "{pair}");
        assert_eq!(found.bots.value.kinds.len(), bots.kinds.len(), "{pair}");
        for (found, bot) in found.bots.value.kinds.iter().zip(&bots.kinds) {
            assert!(is_name(&found.name, &bot.name), "{pair}");
            assert_eq!(found.weight, bot.weight, "{pair}");
        }
    });
}

/// Returns a scenario with a player who walks and jumps at these speeds, or whom a recording leads ahead.
fn with_player([speed, jump]: [f64; 2], is_led: bool) -> Scenario {
    let text = "Name=File\nPlayerProfile=Me\nTimelimit=60\nAddedBots=Bot.bot\nBotTeams=2\nPlayerTeam=1\nMapName=Box\n[Character Profile]\nName=Me\nGravity=1\nAcceleration=5000\nMainBBRadius=26\nMainBBHeight=170\n[Bot Profile]\nName=Bot\nCharacterProfile=Bot\n[Character Profile]\nName=Bot\nMaxHealth=100\n[Map Data]\nreflex map version 8";
    let game = find("sce").expect("it is known");
    let read = game.read(text.as_bytes(), "File", &find_nothing);
    let (mut scenario, _) = read.expect("the scenario is valid");
    let player = &mut scenario.player.as_mut().expect("it has a player").value;
    let movement = &mut player.character.movement;
    movement.speed = speed;
    movement.jump_speed = Range::new(jump, jump);
    let ahead = Step {
        forward: Some(Half::There),
        sideways: None,
        time: 1.0,
    };
    let possession = Possession {
        name: "Tape".to_owned(),
        recording: Recording {
            steps: vec![ahead],
            run: 1,
        },
        turns: false,
        stands: None,
        whims: None,
    };
    player.possession = is_led.then(|| Sourced::unsourced(possession));
    scenario
}

/// Whoever plays a conversion needs the same keys as in its source: for walking and jumping, for one of these, or for none, because nothing moves the player or a recording does.
#[test]
fn players_need_the_same_keys() {
    let players = [
        ([500.0, 800.0], false),
        ([500.0, 0.0], false),
        ([0.0, 800.0], false),
        ([0.0, 0.0], false),
        ([500.0, 0.0], true),
    ];
    for (speeds, is_led) in players {
        let scenario = with_player(speeds, is_led);
        for_every_pair(|source, target, pair| {
            let file = write(source, &scenario);
            let find_file = common::find_in(&file);
            let converted = common::check_conversion(source, target, &file.content, &find_file);
            if let Err(problem) = converted {
                panic!("{pair}, speeds {speeds:?}, moved by a recording: {is_led}\n{problem}");
            }
        });
    }
}

/// Every rule is either kept or reported as changed or lost, there and back.
#[test]
fn every_rule_is_kept_or_reported() {
    for_every_pair(|source, target, pair| {
        for (name, change) in CHANGES {
            let mut scenario = basic();
            change(&mut scenario);
            let file = write(source, &scenario);
            let find_file = common::find_in(&file);
            let result = common::check_round_trip(source, target, &file.content, &find_file);
            let (kept, ..) = result.unwrap_or_else(|error| panic!("{name}, {pair}: {error}"));
            assert!(*name != "nothing" || kept >= 2, "{pair} keeps {kept}");
        }
    });
}

/// A trainer on its first day: it reads and writes nothing.
struct NewTrainer;

impl Trainer for NewTrainer {
    /// Returns a name that no game has.
    fn name(&self) -> &'static str {
        "New"
    }

    /// Returns the same name.
    fn short_name(&self) -> &'static str {
        self.name()
    }

    /// It is not installed.
    fn scenario_folders(&self) -> &'static [&'static str] {
        &[]
    }

    /// Returns an extension that no game has.
    fn extension(&self) -> &'static str {
        "new"
    }

    /// Nobody checks its files.
    fn check(&self, _: &[u8], _: &str) -> Result<Vec<Problem>, Problem> {
        unimplemented!()
    }

    /// Nobody looks at its files.
    fn describe(&self, _: &[u8], _: &str) -> Result<String, Problem> {
        unimplemented!()
    }

    /// Nobody reads its files.
    fn read(&self, _: &[u8], _: &str, _: FindFile) -> Result<(Scenario, Report), Box<dyn Error>> {
        unimplemented!()
    }

    /// Nobody plays its scenarios.
    fn play<'a>(&'a self, _: &'a [u8], _: &'a str, _: FindFile<'a>, _: Show<'a>) -> Playing<'a> {
        unimplemented!()
    }

    /// Nobody changes its scenarios.
    fn edit(&self, _: &[u8], _: &str, _: FindFile, _: Order) -> Result<Draft, Box<dyn Error>> {
        unimplemented!()
    }

    /// It has no files for movement.
    fn save(&self, _: &Take) -> Result<Saved, Box<dyn Error>> {
        Err("it saves nothing".into())
    }

    /// Writes an empty file, and says nothing about it.
    fn write(
        &self,
        _: &Scenario,
        _: Options,
        _: &mut Report,
    ) -> Result<NewScenario, Box<dyn Error>> {
        Ok(NewScenario {
            content: Vec::new(),
            parts: Vec::new(),
        })
    }
}

/// Returns the sources of all entries of a report that a check wants.
fn sources(report: &Report, is_wanted: impl Fn(&Entry) -> bool) -> BTreeSet<String> {
    let entries = report.entries.iter().filter(|entry| is_wanted(entry));
    entries.flat_map(|entry| entry.sources.clone()).collect()
}

/// What a trainer does not convert is "not converted" in the report, without a line of its own code.
#[test]
fn a_new_trainer_reports_every_loss() {
    for_every_pair(|source, target, pair| {
        for (name, change) in CHANGES {
            let mut scenario = basic();
            change(&mut scenario);
            let file = write(source, &scenario);
            let find_file = common::find_in(&file);
            let report = |target| {
                let new = convert(
                    source,
                    target,
                    &file.content,
                    "File",
                    "File",
                    &find_file,
                    Effort::Quick,
                );
                new.unwrap_or_else(|error| panic!("{name}, {pair}: {error}"))
                    .1
            };
            let known = sources(&report(target), |entry| {
                entry.outcome() != Outcome::NotConverted
            });
            let lost = sources(&report(&NewTrainer), |entry| {
                entry.outcome() == Outcome::NotConverted
            });
            let silent: Vec<_> = known.difference(&lost).collect();
            assert!(
                silent.is_empty(),
                "{name}, {pair}: {silent:?} is lost in silence"
            );
        }
    });
}

/// Damaged files are errors for every game.
#[test]
fn damaged_files_are_errors() {
    for game in TRAINERS {
        let file = write(*game, &basic()).content;
        for length in [0, 1, file.len() / 2, file.len() - 1] {
            let name = game.name();
            let damaged = &file[..length];
            for extension in extensions(*game) {
                assert!(game.check(damaged, extension).is_err(), "{name} {length}");
                assert!(
                    game.describe(damaged, extension).is_err(),
                    "{name} {length}"
                );
            }
            assert!(
                game.read(damaged, "", &find_nothing).is_err(),
                "{name} {length}"
            );
        }
    }
}

/// A scenario is not valid as another kind of file of its game.
#[test]
fn scenarios_are_no_parts() {
    for game in TRAINERS {
        let file = write(*game, &basic()).content;
        assert!(game.check(&file, game.extension()).is_ok());
        for part in game.part_extensions() {
            assert!(game.check(&file, part).is_err(), "{} {part}", game.name());
        }
    }
}

/// Every game has its own extensions, which may be in any case.
#[test]
fn games_are_found_by_extension() {
    for game in TRAINERS {
        for extension in extensions(*game) {
            let found = find(&extension.to_uppercase()).expect("the game is found");
            assert_eq!(found.name(), game.name());
        }
    }
    assert!(find("txt").is_none());
    assert!(find("").is_none());
}

/// Lists the files at or below a path.
fn files(path: &Path) -> Vec<PathBuf> {
    if path.is_file() {
        return vec![path.to_owned()];
    }
    let entries = fs::read_dir(path).expect("the folder is readable");
    let paths = entries.map(|entry| entry.expect("the folder is readable").path());
    paths.flat_map(|path| files(&path)).collect()
}

/// The code of a game, with the reasons that it gives, never names another
/// game. Each game has a folder with its name.
#[test]
fn games_do_not_know_each_other() {
    let games = Path::new(env!("CARGO_MANIFEST_DIR")).join("../trainers");
    for game in TRAINERS {
        let folder = games.join(game.name().to_lowercase());
        for path in files(&folder) {
            let code = fs::read_to_string(&path).expect("the code is readable");
            let code = code.to_lowercase();
            for other in TRAINERS.iter().filter(|other| other.name() != game.name()) {
                let name = other.name().to_lowercase();
                assert!(!code.contains(&name), "{} names {name}", path.display());
            }
        }
    }
}
