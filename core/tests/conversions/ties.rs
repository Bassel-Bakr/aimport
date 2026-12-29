//! Plays converted scenarios in which each place has a bot of its own (docs/spawning.md).

use aimbeast::Aimbeast;
use contracts::run::{Hit, Later, Moment, Talk, Turn};
use contracts::scene::Show;
use contracts::trainer::{FileName, FindFile, Trainer, find_nothing};
use contracts::{Effort, NewScenario};
use kovaaks::Kovaaks;
use simulation::session::finish;
use std::cell::RefCell;
use std::rc::Rc;

/// Returns a scenario with a bot on the left and another one on the right, in front of a player who cannot walk.
fn scenario() -> String {
    let object = |name: &str, place: &str, team: i32, whose: &str| {
        format!(
            r#"{{"location":"{place}","name":"SpawnPoint","properties":[{{"name":"Name","value":""}},{{"name":"TeamMask","value":{team}}},{{"name":"PermittedCharacterProfiles","value":"{whose}"}}],"rotation":"0.0, 0.0, 0.0","scale":"0.3, 0.3, 0.3","type":"{name}"}}"#
        )
    };
    let floor = r#"{"location":"-3000.0, -3000.0, -100.0","mesh":"Cube","name":"Default","rotation":"0.0, 0.0, 0.0","scale":"60.0, 60.0, 1.0","type":"brush"}"#;
    let points = [
        object("gameObject", "0.0, 0.0, 100.0", 1, "Me"),
        object("gameObject", "1500.0, -600.0, 200.0", 2, "Left"),
        object("gameObject", "1500.0, 600.0, 200.0", 2, "Right"),
    ];
    let bots = ["Left", "Right"].map(|name| {
        format!(
            "[Bot Profile]\nName={name}\nCharacterProfile={name}\nUseMinimumRespawnTime=true\n[Character Profile]\nName={name}\nMaxHealth=10\nMaxSpeed=0\nGravity=0\nMinRespawnDelay=0.1\nMaxRespawnDelay=0.1\nMainBBRadius=20\nMainBBHeight=40\n"
        )
    });
    format!(
        "IsChallenge=true\nTimelimit=60\nPlayerProfile=Me\nPlayerTeam=1\nMapScale=1.0\nAddedBots=Left.bot;Right.bot\nBotTeams=2;2\nBotMaxLives=0;0\nMapName=Box.json\n[Character Profile]\nName=Me\nMaxSpeed=0\nMainBBRadius=30\nMainBBHeight=170\nGravity=1\nWeaponProfileNames=Gun;;\n[Weapon Profile]\nName=Gun\nDamagePerShot=10.0\n{}[Map Data]\n{{\"materialSets\":[],\"objects\":[{floor},{}],\"version\":\"1\"}}",
        bots.concat(),
        points.join(",")
    )
}

/// Shoots targets on the left and on the right by a plan, and returns on which side each one appeared that came after a death, with the side of that.
fn sides(game: &dyn Trainer, file: &[u8], parts: FindFile, plan: &'static str) -> Vec<[bool; 2]> {
    let found = Rc::new(RefCell::new(Vec::new()));
    let notes = Rc::clone(&found);
    let (mut now, mut last, mut plan) = (0.0, 0.0, plan.chars());
    let mut dead: Option<bool> = None;
    let mut next = plan.next();
    let mut talk = move |moments: Vec<Moment>| -> Later<'static, Option<Turn>> {
        let mut hits = Vec::new();
        if let Some(moment) = moments.last() {
            let bots = moment.bots.iter().enumerate();
            let there: Vec<_> = bots
                .filter_map(|(slot, bot)| {
                    bot.as_ref()
                        .map(|bot| (slot, bot.number, bot.place[1] > 0.0))
                })
                .collect();
            if let Some(side) = dead.filter(|_| there.len() == 2) {
                let others = there.iter().filter(|it| it.2 == side).count();
                notes
                    .borrow_mut()
                    .push([side, if others == 1 { side } else { !side }]);
                (dead, last) = (None, moment.time);
            }
            let wanted = next.map(|it| it == 'R');
            let target = there.iter().find(|it| Some(it.2) == wanted);
            let is_ready = there.len() == 2 && moment.time - last > 0.2;
            if let Some((slot, number, side)) = target.filter(|_| is_ready) {
                hits.push(Hit {
                    slot: *slot,
                    number: *number,
                    damage: 100.0,
                    time: moment.time,
                });
                (dead, last, next) = (Some(*side), moment.time, plan.next());
            }
        }
        now += 1.0 / 60.0;
        let turn = Turn {
            until: now,
            hits,
            ..Turn::default()
        };
        let is_on = now < 30.0;
        Box::pin(async move { is_on.then_some(turn) })
    };
    let talk: &mut Talk = &mut talk;
    let scene = finish(game.play(file, "File", parts, Show::Play { seed: 3, talk }));
    scene.expect("nothing waits").expect("it can be played");
    found.take()
}

/// Converts a file from one game to another.
fn convert(from: &dyn Trainer, to: &dyn Trainer, file: &[u8], parts: FindFile) -> NewScenario {
    let converted = convert::convert(from, to, file, "File", "File", parts, Effort::Quick);
    converted.expect("it can be converted").0
}

/// Whoever converts such a scenario back gets the same bots with the same pauses, and not the one that never appears. The pause is the 0.1 s of the source, and the time for which KovaaKs hides a new bot.
#[test]
fn ties_come_back() {
    let new = convert(&Kovaaks, &Aimbeast, scenario().as_bytes(), &find_nothing);
    let parts = |name: &FileName| {
        let mut parts = new.parts.iter();
        let part = parts.find(|part| part.file_name().eq_ignore_ascii_case(&name.to_string()));
        part.map(|part| part.content.clone())
    };
    let back = convert(&Aimbeast, &Kovaaks, &new.content, &parts);
    let back = String::from_utf8(back.content).expect("it is text");
    let bots = back.lines().find(|line| line.starts_with("AddedBots="));
    assert_eq!(bots, Some("AddedBots=File - Left.bot;File - Right.bot"));
    assert_eq!(back.matches("MinRespawnDelay=0.61").count(), 2, "{back}");
}

/// Whoever dies comes back on its own side in both games, also if the player hits one side several times in a row.
#[test]
fn bots_come_back_to_their_own_places() {
    let plan = "RRRLLLRLLRRL";
    let source = scenario();
    let new = convert(&Kovaaks, &Aimbeast, source.as_bytes(), &find_nothing);
    let parts = |name: &FileName| {
        let mut parts = new.parts.iter();
        let part = parts.find(|part| part.file_name().eq_ignore_ascii_case(&name.to_string()));
        part.map(|part| part.content.clone())
    };
    for found in [
        sides(&Kovaaks, source.as_bytes(), &find_nothing, plan),
        sides(&Aimbeast, &new.content, &parts, plan),
    ] {
        assert_eq!(found.len(), plan.len());
        assert!(found.iter().all(|[old, new]| old == new), "{found:?}");
    }
}
