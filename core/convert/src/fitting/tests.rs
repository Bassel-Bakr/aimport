//! Tests for scenarios that grow for a larger player (docs/porting-followup.md, C-117).

use super::*;
use crate::TRAINERS;
use geometry::space::Point;

/// Builds a scenario of KovaaKs with a floor at 0, a ceiling at a height, and a player with a height who runs with 250 cm/s.
fn room(ceiling: f64, height: f64) -> String {
    let object = |kind: &str, name: &str, place: [f64; 3], size: [f64; 3], more: &str| {
        let list = |numbers: [f64; 3]| numbers.map(|it| format!("{it:.6}")).join(", ");
        format!(
            r#"{{"type": "{kind}", "name": "{name}", "location": "{}", "rotation": "0.0, 0.0, 0.0", "scale": "{}", {more}}}"#,
            list(place),
            list(size)
        )
    };
    let cube = r#""mesh": "Cube", "materials": []"#;
    let block = |bottom: f64| {
        let place = [-500.0, -500.0, bottom];
        object("brush", "Default", place, [10.0, 10.0, 1.0], cube)
    };
    let team = r#""properties": [{"name": "TeamMask", "value": 1}]"#;
    let place = [0.0, 0.0, height / 2.0];
    let spawn = object("gameObject", "SpawnPoint", place, [1.0; 3], team);
    let objects = [block(-100.0), block(ceiling), spawn].join(", ");
    format!(
        "PlayerProfile=Player\nMapName=Room.json\nAddedBots=Bot.bot\nBotTeams=2\nMapScale=1.0\nPlayerTeam=1\n[Character Profile]\nName=Player\nMaxSpeed=250.0\nGravity=1.5\nMainBBType=Cylindrical\nMainBBHeight={height}\nMainBBRadius=10.0\nMainBBHasHead=false\n[Bot Profile]\nName=Bot\nCharacterProfile=Player\n[Map Data]\n{{\"materialSets\": [], \"objects\": [{objects}], \"version\": \"1\"}}"
    )
}

/// Reads such a scenario for a player of 170 cm whose eyes are at 149 cm.
fn read_for(text: &str) -> Scenario {
    let find = |extension: &str| {
        let mut games = TRAINERS.iter().copied();
        games
            .find(|game| game.extension() == extension)
            .expect("the game is known")
    };
    let source = Played {
        game: find("sce"),
        file: text.as_bytes(),
        name: "Room",
        find_file: &|_| None,
    };
    let (scenario, ..) = read(&source, find("scen")).expect("it can be read");
    scenario
}

/// Returns the height, the speed and the start of the player.
fn player(scenario: &Scenario) -> (f64, f64, Point) {
    let player = &scenario.player.as_ref().expect("there is one").value;
    let map = &scenario.geometry.as_ref().expect("it has a map").value;
    (
        player.character.hitbox.height,
        player.character.movement.speed,
        map.player_spawns[0].position,
    )
}

/// In a room of 60 cm, a player of 30 cm grows until the eyes are at least as high as those of the new one, and so do the speed and the map.
#[test]
fn low_rooms_grow() {
    let (.., before) = player(&read_for(&room(500.0, 30.0)));
    let (height, speed, start) = player(&read_for(&room(60.0, 30.0)));
    let factor = height / 30.0;
    assert!(factor > 169.9 / 30.0, "{factor}");
    assert!((speed - 250.0 * factor).abs() < 1e-3);
    assert!(
        (start - before * factor).length() < 1e-3,
        "{before:?} -> {start:?}"
    );
}

/// The capsule of the source holds the head too (0x141073510 of KovaaKs), so a head makes a player higher and the factor smaller. That of the eyes decides then:
/// 160 cm for the new player, and 45 cm for one of 30 cm with the middle of a head 15 cm above that.
#[test]
fn heads_count_for_the_height() {
    let head = "MainBBHasHead=true\nMainBBHeadRadius=15.0";
    let text = room(100.0, 30.0).replace("MainBBHasHead=false", head);
    let (height, ..) = player(&read_for(&text));
    assert!((height / 30.0 - 160.0 / 45.0).abs() < 1e-3, "{height}");
}

/// A room that is high enough stays, and so does one whose player would have to become more than twelve times as large.
#[test]
fn other_rooms_stay() {
    for (ceiling, height) in [(500.0, 30.0), (60.0, 1.0)] {
        assert_eq!(player(&read_for(&room(ceiling, height))).0, height);
    }
}
