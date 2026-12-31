//! Tests of where a player rests whom nothing pulls down.

use super::*;
use crate::Kovaaks;
use contracts::scenario::map::Zone;
use contracts::trainer::{Trainer, find_nothing};
use geometry::space::Rotation;

/// Reads a scenario with a floor at 0 and a player on it with a radius of 50 cm and some settings.
fn read(settings: &str) -> Scenario {
    read_with("Cube", settings)
}

/// Does the same with a floor of another mesh.
fn read_with(mesh: &str, settings: &str) -> Scenario {
    let file = format!(
        "Timelimit=60\nPlayerProfile=Me\nMapName=m.json\nMapScale=1\nAddedBots=a.bot\nPlayerTeam=1\nBotTeams=2\n\
         [Bot Profile]\nName=a\nCharacterProfile=Me\n\
         [Character Profile]\nName=Me\nMaxSpeed=0\nGravity=0\nMainBBRadius=50\nMainBBHeight=230\nMainBBHeadRadius=45\nStepUpHeight=75\n{settings}\n[Map Data]\n\
         {{\"version\":\"1.0.0\",\"objects\":[\
         {{\"type\":\"brush\",\"name\":\"Default\",\"mesh\":\"{mesh}\",\"location\":\"-3000.0, -3000.0, -100.0\",\"rotation\":\"0.0, 0.0, 0.0\",\"scale\":\"60.0, 60.0, 1.0\"}},\
         {{\"type\":\"gameObject\",\"name\":\"SpawnPoint\",\"location\":\"0.0, 0.0, 0.0\",\"rotation\":\"0.0, 0.0, 0.0\",\"scale\":\"1.0, 1.0, 1.0\"}}]}}"
    );
    let read = Kovaaks.read(file.as_bytes(), "Test", &find_nothing);
    read.expect("the test scenario is valid").0
}

/// Returns how high the middle of the body of the player is without the head.
fn height(scenario: &Scenario) -> f64 {
    let map = scenario.geometry.as_ref().expect("it has a map");
    map.value.player_spawns[0].position.z
}

/// The middle of the capsule appears 230 cm above the floor. With a head of 90 cm, the feet are 70 cm above it, which is less than a step, and without one 115 cm. The body then rests 2.15 cm above the floor
/// with its lower end. Somebody who falls keeps the place where the fall begins, and so does a body that is lower than wide, of which the reader does not know the capsule.
#[test]
fn players_without_gravity_rest_on_a_near_floor() {
    for (settings, wanted) in [
        ("", 117.15),
        ("MainBBHasHead=false", 230.0),
        ("StepUpHeight=0", 185.0),
        ("Gravity=1", 185.0),
        ("IsFlyer=true\nFlightObeysPitch=true", 185.0),
        ("MainBBHasHead=false\nVerticalSpawnOffset=-150", 117.15),
        ("MainBBHasHead=false\nMainBBHeight=40", 40.0),
    ] {
        let found = height(&read(&format!("{settings}\n")));
        assert!((found - wanted).abs() < 1e-3, "{settings}: {found}");
    }
}

/// A zone that throws the player as the life begins comes before the first step, so the player stays there.
#[test]
fn zones_come_before_the_first_step() {
    let mut scenario = read("");
    let map = scenario.geometry.as_mut().expect("it has a map");
    let start = Point::new(0.0, 0.0, 185.0);
    map.value.player_spawns[0].position = start;
    map.value.zones.push(Zone {
        position: start,
        rotation: Rotation::default(),
        size: Point::new(100.0, 100.0, 100.0),
        effect: Effect::Throw(Point::new(500.0, 0.0, 500.0)),
    });
    let obstacles = Obstacles::of(&scenario.geometry.as_ref().expect("it has a map").value);
    settle(&mut scenario, || obstacles);
    assert_eq!(height(&scenario), 185.0);
}

/// A new player who hangs 70 cm above a floor in the source must not reach that with a step. One who stands on it, or is out of reach, or falls, keeps the steps.
#[test]
fn steps_only_go_if_they_lead_down() {
    for (settings, height, wanted) in [
        ("", 185.0, true),
        ("", 117.15, false),
        ("", 300.0, false),
        ("StepUpHeight=0", 185.0, false),
        ("Gravity=1", 185.0, false),
    ] {
        let mut scenario = read(&format!("{settings}\n"));
        let map = scenario.geometry.as_mut().expect("it has a map");
        map.value.player_spawns[0].position.z = height;
        let player = &scenario.player.as_ref().expect("there is one").value;
        assert_eq!(
            hangs(&scenario, &player.character),
            wanted,
            "{settings} {height}"
        );
    }
}

/// A block whose sides are triangles is hollow in the game, so a small body wholly inside of it touches nothing and stays there, and out of a full one it is pushed (0x142eb4de4).
#[test]
fn bodies_wholly_in_a_block_stay() {
    let settings = "MainBBType=Spheroid\nMainBBHeight=2\nMainBBRadius=1\nMainBBHasHead=false\nStepUpHeight=0\nVerticalSpawnOffset=-50\n";
    assert!(height(&read(settings)) > 0.0);
    let hollow = read_with("Cylinder", settings);
    assert_eq!(height(&hollow), -48.0);
}
