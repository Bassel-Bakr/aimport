//! No conversion depends on what is installed on a computer (docs/porting-followup.md, C-113). This has a program of its own, because whoever offers the files of a game does so for all
//! runs of a program.

use aimbeast::Aimbeast;
use contracts::Effort;
use contracts::scene::{Show, Wish};
use contracts::trainer::{FileName, Trainer};
use kovaaks::{Kovaaks, dresses, models, prepared};
use simulation::session::finish;
use std::sync::Mutex;

/// What somebody has asked the installed game for.
static ASKED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Notices that somebody asks for something, and has nothing.
fn trap<T>(what: String) -> Result<T, String> {
    ASKED.lock().expect("nobody panics here").push(what);
    Err("it is a trap".to_owned())
}

/// Returns a scenario with everything for which the installed game has more than AimPort: brushes, a bot whose model is hit, and the shapes of another one. The first bot goes round some
/// waypoints beside a dome, so that the converter has to play it, and the other one keeps a distance and turns at walls.
fn scenario() -> String {
    let brush = |mesh: &str, place: &str, size: &str| {
        format!(
            r#"{{"location":"{place}","name":"Default","mesh":"{mesh}","materialSets":[],"rotation":"0.0, 0.0, 0.0","scale":"{size}","type":"brush"}}"#
        )
    };
    let point = |name: &str, place: &str, properties: &str| {
        format!(
            r#"{{"location":"{place}","name":"{name}","properties":[{properties}],"rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0","type":"gameObject"}}"#
        )
    };
    let path = r#"{"name":"TeamMask","value":2},{"name":"Path","value":"a,b,c"},{"name":"LoopingPath","value":true}"#;
    let objects = [
        brush("Cube", "-5000.0, -5000.0, -100.0", "100.0, 100.0, 1.0"),
        brush("Dome", "1500.0, 0.0, 0.0", "2.0, 2.0, 2.0"),
        point(
            "SpawnPoint",
            "0.0, 0.0, 100.0",
            r#"{"name":"TeamMask","value":1}"#,
        ),
        point("SpawnPoint", "1500.0, 0.0, 600.0", path),
        point(
            "Waypoint",
            "1500.0, 700.0, 300.0",
            r#"{"name":"Name","value":"a"}"#,
        ),
        point(
            "Waypoint",
            "1500.0, 500.0, 1100.0",
            r#"{"name":"Name","value":"b"}"#,
        ),
        point(
            "Waypoint",
            "1500.0, -800.0, 900.0",
            r#"{"name":"Name","value":"c"}"#,
        ),
    ];
    format!(
        "IsChallenge=true\nTimelimit=5\nPlayerProfile=Me\nPlayerTeam=1\nMapScale=1.0\nAddedBots=Ball.bot\nBotTeams=2\nBotMaxLives=0\nInvincibleBots=true\nMapName=Room.map\n\
         [Character Profile]\nName=Me\nMaxHealth=100\nMaxSpeed=0\nGravity=1\nMainBBType=Cylindrical\nMainBBRadius=40\nMainBBHeight=200\nWeaponProfileNames=Gun;;\n\
         [Weapon Profile]\nName=Gun\nDamagePerShot=1\nTimeBetweenShots=0.1\nMagazineMax=0\n\
         [Bot Profile]\nName=Ball\nCharacterProfile=Ball\nDodgeProfileNames=Along\n[Dodge Profile]\nName=Along\nMaxTargetDistance=2000\nMinTargetDistance=1000\nToggleLeftRight=true\nMinLRTimeChange=0.3\nMaxLRTimeChange=0.9\nWaypointLogic=FollowAimAtWaypoint\nWaypointTurnRate=1000\n\
         [Character Profile]\nName=Ball\nMaxHealth=50\nMaxSpeed=900\nAcceleration=9000\nFriction=8\nTerminalVelocity=900\nIsFlyer=true\nFlightObeysPitch=true\nGravity=0\nMainBBType=Spheroid\nMainBBRadius=40\nMainBBHeight=80\nMeshHitDetection=true\nCharacterModel=None\n\
         [Map Data]\n{{\"materialSets\":[],\"objects\":[{}],\"version\":\"1\"}}",
        objects.join(",")
    )
}

/// A conversion asks for nothing of the installed game, and becomes the same with it as without it. Somebody who only watches a scenario does ask, so the trap works. This comes last,
/// because the game is only asked once for each thing.
#[test]
fn conversions_do_not_need_the_game() {
    let source = scenario();
    let nothing = |_: &FileName| None;
    let convert = || {
        [Effort::Quick, Effort::Usual].map(|effort| {
            let new = convert::convert(
                &Kovaaks,
                &Aimbeast,
                source.as_bytes(),
                "File",
                "File",
                &nothing,
                effort,
            );
            let (new, report) = new.expect("the scenario is valid");
            (new.content, report.to_string())
        })
    };
    let without = convert();
    prepared::offer(|name| trap(format!("{name:?}")));
    dresses::offer(|| trap("the meshes of shapes".to_owned()));
    models::offer(|| trap("the models of characters".to_owned()));
    let with = convert();
    let asked = std::mem::take(&mut *ASKED.lock().expect("nobody panics here"));
    assert!(
        asked.is_empty() && without == with,
        "BLOCKED: a conversion uses the game that is installed on this computer, so it becomes another one elsewhere. It has asked for: {}\n\
         FIX: the converter plays something without `is_plain: true` in its `Wish` (core/contracts/src/scene.rs), or something new asks a game without `installed::is_closed()` (core/trainers/kovaaks/src/common/installed.rs).",
        asked.join(", ")
    );
    let wish = Wish {
        time: 1.0,
        life: None,
        seed: 1,
        frames: None,
        is_plain: false,
        is_uneven: false,
    };
    let scene = finish(Kovaaks.play(source.as_bytes(), "File", &nothing, Show::Watch(wish)));
    scene.expect("nobody plays").expect("the scenario is valid");
    let asked = ASKED.lock().expect("nobody panics here");
    let has = |what: &str| asked.iter().any(|it| it.contains(what));
    assert!(
        has("Dome") && has("models of characters"),
        "the trap does not notice anything: {asked:?}"
    );
}
