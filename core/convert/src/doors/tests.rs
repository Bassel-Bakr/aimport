//! Tests for bots that are doors (docs/porting-followup.md, C-120).

use super::*;
use crate::find;

/// The ways into a level: a long floor, with walls that leave a gap of 100 for a door 400 ahead of the player. Each has its middle and its size.
const WALLS: [[f64; 6]; 3] = [
    [300.0, 0.0, -50.0, 2000.0, 1000.0, 100.0],
    [400.0, -275.0, 100.0, 20.0, 450.0, 200.0],
    [400.0, 275.0, 100.0, 20.0, 450.0, 200.0],
];

/// Builds the content of a scenario file: a player, a target in front of a door, a button beside them, a target behind the door, and what the button leaves.
fn level(health: f64) -> String {
    let brush = |[x, y, z, wide, deep, high]: [f64; 6]| {
        format!(
            r#"{{"type":"brush","name":"Default","mesh":"Cube","location":"{}, {}, {}","rotation":"0, 0, 0","scale":"{}, {}, {}","materialSets":[]}}"#,
            x - wide / 2.0,
            y - deep / 2.0,
            z - high / 2.0,
            wide / 100.0,
            deep / 100.0,
            high / 100.0
        )
    };
    let spawn = |bot: &str, team: i32, [x, y, z]: [f64; 3]| {
        format!(
            r#"{{"type":"gameObject","name":"SpawnPoint","location":"{x}, {y}, {z}","rotation":"0, 0, 0","scale":"1, 1, 1","properties":[{{"name":"TeamMask","value":{team}}},{{"name":"PermittedCharacterProfiles","value":"{bot}"}}]}}"#
        )
    };
    let objects = WALLS.map(brush).into_iter().chain([
        spawn("", 1, [0.0, 0.0, 1.0]),
        spawn("Target", 2, [200.0, 200.0, 1.0]),
        spawn("Target", 2, [900.0, 0.0, 1.0]),
        spawn("Button", 2, [-300.0, 0.0, 1.0]),
        spawn("Guard", 2, [400.0, 0.0, 1.0]),
        spawn("Bomb", 2, [440.0, 0.0, 1.0]),
    ]);
    let objects: Vec<_> = objects.collect();
    let body = |name: &str, health: f64, radius: f64, more: &str| {
        format!(
            "[Bot Profile]\nName={name}\nCharacterProfile={name}\nNoAiming=true\nWeaponsProfileNames={name}\n\
             [Character Profile]\nName={name}\nMaxHealth={health}\nMainBBType=Cylindrical\nMainBBRadius={radius}\nMainBBHeight=100\nMinRespawnDelay=0.1\nMaxRespawnDelay=0.1\n{more}\n"
        )
    };
    let bots = [
        body("Target", 1.0, 20.0, ""),
        body("Button", 1.0, 20.0, ""),
        body(
            "Guard",
            health,
            45.0,
            "HealthRegenPerSec=100000\nHealthRegenDelay=0.01",
        ),
        body("Bomb", 1000.0, 1.0, "HealthRegenPerSec=-10000"),
    ];
    format!(
        "Name=Level\nPlayerProfile=Me\nAddedBots=Target.bot;Target.bot;Guard.bot;Turns.rot\nBotMaxLives=1;1;1;2\nPlayerTeam=1\nBotTeams=2;2;2;2\nMapName=Level.json\nMapScale=1\nTimelimit=60\n\
         [Bot Rotation Profile]\nName=Turns\nProfileNames=Button;Bomb\nProfileWeights=1;1\nRandomized=false\n{}\
         [Character Profile]\nName=Me\nMaxHealth=100\nMaxSpeed=500\nAcceleration=5000\nGravity=1\nMainBBRadius=20\nMainBBHeight=100\nWeaponProfileNames=Gun\n\
         [Weapon Profile]\nName=Gun\nType=Hitscan\nDamagePerShot=5\n\
         [Map Data]\n{{\"version\":\"1.0.0\",\"objects\":[{}],\"materialSets\":[]}}",
        bots.concat(),
        objects.join(",")
    )
}

/// Reads a level.
fn read(text: &str) -> Scenario {
    let game = find("sce").expect("it is known");
    let read = game.read(text.as_bytes(), "Level", &|_| None);
    read.expect("the scenario is valid").0
}

/// Returns a life of a bot that nobody shot.
fn life(scenario: &Scenario, name: &str, [slot, number]: [usize; 2], end: Option<f64>) -> Life {
    let map = &scenario.geometry.as_ref().expect("it has a map").value;
    let areas = map.areas(name);
    Life {
        slot,
        number: number as u64,
        name: name.to_owned(),
        place: areas[slot.min(areas.len() - 1)].position,
        begin: 0.0,
        end,
        is_shot: false,
    }
}

/// Bots that heal faster than anybody can hurt them may be doors. One that a shot kills is none.
#[test]
fn only_bots_that_nobody_can_kill_are_doors() {
    CONVERT.load();
    assert!(has_doors(&read(&level(1000.0))));
    assert!(!has_doors(&read(&level(1.0))));
}

/// The door is gone at the same moment as the bot after the button. So it opens when both bots in front of it are dead, and the target behind it does not count. If the door stays, nothing changes. Somebody can choose that it is open from the begin.
#[test]
fn doors_open_when_all_in_front_are_dead() {
    CONVERT.load();
    let scenario = read(&level(1000.0));
    let mut lives = vec![
        life(&scenario, "Target", [0, 0], None),
        life(&scenario, "Target", [1, 0], None),
        life(&scenario, "Guard", [2, 0], Some(2.0)),
        life(&scenario, "Button", [3, 0], Some(1.5)),
        life(&scenario, "Bomb", [3, 1], Some(2.0)),
    ];
    lives[3].is_shot = true;
    let found = locks(&scenario, &lives).expect("it opens");
    assert_eq!((&found[0].doors, found[0].opener), (&vec![2], 4));
    assert_eq!(found[0].needs, [3]);
    let (found, reach) = counted(&scenario, &lives, found).expect("somebody gets there");
    assert_eq!(found[0].kills, Some(2));
    let new = changed(&scenario, &lives, &found, &reach).expect("it can be built");
    let map = &new.geometry.as_ref().expect("it has a map").value;
    assert_eq!((map.doors.len(), map.doors[0].kills), (1, 2));
    let names: Vec<_> = new
        .bots
        .value
        .kinds
        .iter()
        .map(|kind| kind.name.as_str())
        .collect();
    assert_eq!(
        (names, new.bots.value.count),
        (vec!["Target", "Target", "Button"], 3)
    );
    let mut free = new;
    open(&mut free);
    let map = &free.geometry.as_ref().expect("it has a map").value;
    assert!(map.doors.iter().all(|door| door.kills == 0));
    lives[2].end = None;
    assert!(locks(&scenario, &lives).is_none());
}
