//! Plays converted scenarios whose run ends because a bot gets into a zone (docs/porting-followup.md, C-041).

use aimbeast::Aimbeast;
use contracts::Effort;
use contracts::run::{Later, Moment, Talk, Turn};
use contracts::scene::Show;
use contracts::trainer::{FileName, FindFile, Trainer, find_nothing};
use kovaaks::Kovaaks;
use simulation::session::finish;
use std::cell::Cell;
use std::rc::Rc;

/// Returns a scenario with a floating bot that runs at the player, into a teleporter that leads into the middle of a zone. That takes away this much health at once. More than 50,000 end the run.
fn scenario(damage: f64) -> String {
    let object = |name: &str, place: &str, scale: &str, properties: &str| {
        format!(
            r#"{{"location":"{place}","name":"{name}","properties":[{properties}],"rotation":"0.0, 0.0, 0.0","scale":"{scale}","type":"gameObject"}}"#
        )
    };
    let point = |place: &str, team: i32, whose: &str| {
        let properties = format!(
            r#"{{"name":"Name","value":""}},{{"name":"TeamMask","value":{team}}},{{"name":"PermittedCharacterProfiles","value":"{whose}"}}"#
        );
        object("SpawnPoint", place, "0.3, 0.3, 0.3", &properties)
    };
    let floor = r#"{"location":"-3000.0, -3000.0, -100.0","mesh":"Cube","name":"Default","rotation":"0.0, 0.0, 0.0","scale":"60.0, 60.0, 1.0","type":"brush"}"#;
    let objects = [
        floor.to_owned(),
        point("0.0, 0.0, 100.0", 1, "Me"),
        point("1500.0, 0.0, 300.0", 2, "Bot"),
        object(
            "Teleporter",
            "900.0, -200.0, 100.0",
            "1.0, 4.0, 4.0",
            r#"{"name":"Target","value":"Out"},{"name":"TeleportDelay","value":0.0}"#,
        ),
        object(
            "Waypoint",
            "2400.0, 0.0, 400.0",
            "1.0, 1.0, 1.0",
            r#"{"name":"Name","value":"Out"}"#,
        ),
        object(
            "Hurt",
            "2000.0, -400.0, 100.0",
            "8.0, 8.0, 8.0",
            &format!(
                r#"{{"name":"Kill","value":false}},{{"name":"Damage","value":{damage:.1}}},{{"name":"Cooldown","value":1.0}}"#
            ),
        ),
    ];
    format!(
        "IsChallenge=true\nTimelimit=60\nPlayerProfile=Me\nPlayerTeam=1\nMapScale=1.0\nAddedBots=Bot.bot\nBotTeams=2\nBotMaxLives=0\nEndChallengeAfterDamage=50000.0\nMapName=Box.json\n\
         [Character Profile]\nName=Me\nMaxSpeed=0\nMainBBRadius=30\nMainBBHeight=170\nGravity=1\nWeaponProfileNames=Gun;;\n[Weapon Profile]\nName=Gun\nDamagePerShot=10.0\n\
         [Bot Profile]\nName=Bot\nCharacterProfile=Bot\nDodgeProfileNames=Ahead\n[Dodge Profile]\nName=Ahead\nMinTargetDistance=0\nMaxTargetDistance=0\nToggleLeftRight=false\nToggleForwardBack=false\n[Character Profile]\nName=Bot\nMaxHealth=100\nMaxSpeed=600\nAcceleration=6000\nAirControl=1\nGravity=0\nMainBBRadius=20\nMainBBHeight=60\n\
         [Map Data]\n{{\"materialSets\":[],\"objects\":[{}],\"version\":\"1\"}}",
        objects.join(",")
    )
}

/// Where the bot is once it has walked on for some time after its arrival in the zone, along the x axis.
const INSIDE: std::ops::Range<f32> = 2050.0..2350.0;

/// Tells whether a run of 10 s ends as soon as the bot arrives in the zone, while nobody does anything.
fn is_over(game: &dyn Trainer, file: &[u8], parts: FindFile) -> bool {
    let over = Rc::new(Cell::new(false));
    let note = Rc::clone(&over);
    let (mut now, mut has_walked) = (0.0, false);
    let mut talk = move |moments: Vec<Moment>| -> Later<'static, Option<Turn>> {
        let ended = |it: &Moment| it.ends.is_some_and(|end| end <= it.time);
        note.set(note.get() || moments.iter().any(ended));
        let mut bots = moments.iter().flat_map(|it| it.bots.iter().flatten());
        has_walked |= !note.get() && bots.any(|bot| INSIDE.contains(&bot.place[0]));
        now += 1.0 / 60.0;
        let turn = Turn {
            until: now,
            ..Turn::default()
        };
        let is_on = now < 10.0 && !note.get() && !has_walked;
        Box::pin(async move { is_on.then_some(turn) })
    };
    let talk: &mut Talk = &mut talk;
    let scene = finish(game.play(file, "File", parts, Show::Play { seed: 1, talk }));
    scene.expect("nothing waits").expect("it can be played");
    over.get()
}

/// A bot that a teleporter leads into the middle of a zone ends the run at once in both games, before it has walked on. A weaker zone does not end it.
#[test]
fn teleporters_lead_into_zones_that_end_the_run() {
    for (damage, ends) in [(100_000.0, true), (10.0, false)] {
        let source = scenario(damage);
        let converted = convert::convert(
            &Kovaaks,
            &Aimbeast,
            source.as_bytes(),
            "File",
            "File",
            &find_nothing,
            Effort::Quick,
        );
        let (new, _) = converted.expect("it can be converted");
        let parts = |name: &FileName| {
            let mut parts = new.parts.iter();
            let part = parts.find(|part| part.file_name().eq_ignore_ascii_case(&name.to_string()));
            part.map(|part| part.content.clone())
        };
        let found = [
            is_over(&Kovaaks, source.as_bytes(), &find_nothing),
            is_over(&Aimbeast, &new.content, &parts),
        ];
        assert_eq!(found, [ends; 2], "{damage}");
    }
}
