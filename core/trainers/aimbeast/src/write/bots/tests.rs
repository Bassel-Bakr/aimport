//! Tests for how the settings of new bots are chosen.

use super::*;
use crate::common::trials::Trial;
use crate::recorded::{NAME, read_weapon, scenario};
use crate::wall::search::{Settings, Way};
use crate::write::files;
use contracts::scenario::map::{Area, Map, Spawn, SpawnGroup};
use contracts::scenario::profiles::{Pattern, Swing, WallTurn};
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::{Point, Rotation};
use physics::heights::pushed::samples::sphere;
use simulation::SIMULATION;
use simulation::judge::Habit;

/// Half of the width of the room.
const HALF: f64 = 1000.0;

/// Returns a bot that goes to one side for a long time, and turns around once a wall has stopped it.
fn runner() -> Bot {
    let mut bot = sphere();
    let movement = &mut bot.character.movement;
    (movement.speed, movement.acceleration) = (700.0, 9000.0);
    (movement.friction, movement.gravity) = (4.0, 980.0);
    (movement.flight, movement.jetpack) = (None, None);
    bot.character.knockback = 0.0;
    let time = Range::new(60.0, 60.0);
    bot.patterns = vec![Sourced::unsourced(Pattern {
        name: "Runs".to_owned(),
        weight: 1.0,
        sideways: Some(Swing {
            there: time,
            back: time,
            ..Swing::default()
        }),
        walls: Some(WallTurn {
            delay: Range::new(0.1, 0.1),
            speed: Some(0.5),
            gap: 0.0,
            ahead: false,
        }),
        ..Pattern::default()
    })];
    bot
}

/// Returns a room with four walls, in which the player stands still at one of them and the bot runs in front of him.
fn room() -> Scenario {
    let block = |position, size| Solid {
        shape: Shape::Box,
        position,
        rotation: Rotation::default(),
        size,
        surface: Surface::Wall,
    };
    let walls = [[1.0_f64, 0.0_f64], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]].map(|[x, y]| {
        let size = Point::new(
            100.0 + 2.0 * HALF * y.abs(),
            100.0 + 2.0 * HALF * x.abs(),
            2000.0,
        );
        block(Point::new(x * HALF, y * HALF, 1000.0), size)
    });
    let floor = block(
        Point::new(0.0, 0.0, -50.0),
        Point::new(2.0 * HALF, 2.0 * HALF, 100.0),
    );
    let mut scenario = scenario(runner(), read_weapon(Vec::new()).value);
    scenario.time_scale.value = 1.0;
    scenario.time_limit.value = 60.0;
    let map = Map {
        solids: walls.into_iter().chain([floor]).collect(),
        player_spawns: vec![Spawn {
            position: Point::new(0.0, 100.0 - HALF, 100.0),
            ..Spawn::default()
        }],
        spawn_groups: vec![SpawnGroup {
            path: None,
            bots: vec![NAME.to_owned()],
            areas: vec![Area {
                position: Point::new(0.0, 500.0, 200.0),
                ..Area::default()
            }],
        }],
        ..Map::default()
    };
    scenario.geometry = Some(Sourced::unsourced(map));
    scenario
}

/// Gives a function the bots of a scenario, its only bot and how that is chosen.
fn with_bot<T>(
    scenario: &Scenario,
    look: impl FnOnce(&Cast, (&BotKind, &Sourced<Bot>), Choosing) -> T,
) -> T {
    let rebounds = Rebounds::default();
    let trials = Trials::new(scenario, Effort::Thorough);
    let kinds: Vec<_> = scenario.bots.value.kinds.iter().collect();
    let cast = Cast {
        source: scenario,
        scenario,
        pushes: Pushes::new([scenario, scenario], Effort::Thorough, time_in_air),
        only_headshots: only_headshots(&kinds),
        kinds,
        rebounds: &rebounds,
    };
    let kind = cast.kinds[0];
    let bot = kind.profile.as_ref().expect("it is known");
    let choosing = Choosing {
        effort: Effort::Thorough,
        movement: Effort::Thorough,
        rebounds: &rebounds,
        trials: trials.as_ref(),
        is_tied: false,
    };
    look(&cast, (kind, bot), choosing)
}

/// The files of a trial are those that the bot gets in the end with the same settings.
#[test]
fn trials_play_the_files_of_the_new_scenario() {
    let scenario = room();
    let mut report = Report::default();
    let written = files(&scenario, (Effort::Thorough, false), "", &mut report);
    let parts = written.expect("it can be written").new.parts;
    let tried = with_bot(&scenario, |cast, bot, choosing| {
        let (turns, distance) = cast.chosen(bot, choosing, None);
        assert!(turns.is_searched(), "walls turn it around");
        let candidate = cast.candidate(bot, (turns.usual(), distance.as_deref()), None);
        candidate.write(turns.settle(), None)
    });
    let tried = tried.expect("it can be written");
    assert_eq!(tried.len(), 2, "a bot and its movement profile");
    for file in &tried {
        assert!(parts.contains(file), "{}", file.file_name());
    }
}

/// A bot that looks far for walls turns around long before them, and one that does not look slides along them for good.
#[test]
fn trials_see_what_a_setting_does() {
    let scenario = room();
    let habits = with_bot(&scenario, |cast, bot, choosing| {
        let (turns, _) = cast.chosen(bot, choosing, None);
        let candidate = Arc::new(cast.candidate(bot, (turns.usual(), None), None));
        let trials = choosing.trials.expect("it may take time");
        let trial: Trial<Way, Vec<Vec<f64>>> = trials.turns(&candidate).expect("it can be written");
        let Settings { ranges, .. } = turns.usual().settings;
        [0.0, ranges[0], 500.0].map(|range| {
            let settings = Settings {
                ranges: [range, 0.0],
                ..turns.usual().settings
            };
            let runs = SIMULATION.judge.runs.clone();
            let way = Way {
                settings,
                sweep: None,
                number: 0,
                runs,
            };
            let angles = (trial.play)(way).expect("it can be played");
            Habit::new(&angles).expect("it moves")
        })
    });
    let [blind, near, far] = habits;
    assert!(blind.gap(&near) > 1.0, "{blind:?} {near:?}");
    assert!(far.gap(&near) > 0.5, "{far:?} {near:?}");
}
