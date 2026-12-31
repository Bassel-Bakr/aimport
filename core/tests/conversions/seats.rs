//! Plays converted scenarios in which nobody comes back (docs/porting-followup.md, C-125).

use aimbeast::Aimbeast;
use contracts::Effort;
use contracts::run::{Hit, Later, Moment, Talk, Turn};
use contracts::scene::Show;
use contracts::trainer::{FileName, FindFile, Trainer, find_nothing};
use kovaaks::Kovaaks;
use simulation::session::finish;
use std::future::ready;

/// Returns a scenario with 3 invincible bots `Foe` that bite and stand still at 2 points, and 3 bots `Food` with a single life at 3 others, in front of a player who cannot walk.
fn scenario() -> String {
    let point = |place: &str, team: i32, whose: &str| {
        format!(
            r#"{{"location":"{place}","name":"SpawnPoint","properties":[{{"name":"Name","value":""}},{{"name":"TeamMask","value":{team}}},{{"name":"PermittedCharacterProfiles","value":"{whose}"}}],"rotation":"0.0, 0.0, 0.0","scale":"0.3, 0.3, 0.3","type":"gameObject"}}"#
        )
    };
    let floor = r#"{"location":"-3000.0, -3000.0, -100.0","mesh":"Cube","name":"Default","rotation":"0.0, 0.0, 0.0","scale":"60.0, 60.0, 1.0","type":"brush"}"#;
    let points = [
        point("0.0, 0.0, 100.0", 1, "Me"),
        point("1500.0, -900.0, 200.0", 2, "Foe"),
        point("1500.0, 900.0, 200.0", 2, "Foe"),
        point("1500.0, -400.0, 200.0", 2, "Food"),
        point("1500.0, 0.0, 200.0", 2, "Food"),
        point("1500.0, 400.0, 200.0", 2, "Food"),
    ];
    let bot = |name: &str, own: &str, body: &str| {
        format!(
            "[Bot Profile]\nName={name}\nCharacterProfile={name}\nAbilityUseTimer=0.01\nUseMinimumRespawnTime=true\n{own}[Character Profile]\nName={name}\nMaxHealth=10\nMaxSpeed=0\nGravity=0\nMinRespawnDelay=0.1\nMaxRespawnDelay=0.1\nMainBBRadius=20\nMainBBHeight=40\nDisableCharacterCollision=true\nBlockedSpawnRadius=100\n{body}"
        )
    };
    let foe = bot(
        "Foe",
        "DisableScoring=true\n",
        "InvincibleBots=true\nDamageKnockbackFactor=0\nAbilityProfileNames=Mouth.abilmelee;;;\n",
    );
    format!(
        "IsChallenge=true\nTimelimit=60\nPlayerProfile=Me\nPlayerTeam=1\nPlayerMaxLives=1\nMapScale=1.0\nAddedBots=Foe.bot;Food.bot;Foe.bot;Food.bot;Food.bot;Foe.bot\nBotTeams=2;2;2;2;2;2\nBotMaxLives=0;1;0;1;1;0\nMapName=Box.json\n[Character Profile]\nName=Me\nMaxHealth=1\nMaxSpeed=0\nMainBBRadius=30\nMainBBHeight=170\nGravity=1\nWeaponProfileNames=Gun;;\n[Weapon Profile]\nName=Gun\nDamagePerShot=10.0\n[Melee Ability Profile]\nName=Mouth\nHurtboxRadius=20\nHurtboxDamage=1\nFlatKnockbackHorizontalMin=0\nFlatKnockbackHorizontal=0\nFlatKnockbackVerticalMin=0\nFlatKnockbackVertical=0\nHurtboxGroundKnockbackFactor=0\nHurtboxAirKnockbackFactor=0\n{foe}{}[Map Data]\n{{\"materialSets\":[],\"objects\":[{floor},{}],\"version\":\"1\"}}",
        bot("Food", "", ""),
        points.join(",")
    )
}

/// The places of all bots of one kind at a moment, in centimetres from the first of all bots and in their order.
type Spots = Vec<[i32; 3]>;

/// Plays some runs one after the other. In each, the player shoots two of the food after a second. Returns where the foes and the food are right before that and two seconds later.
fn crowds(
    game: &dyn Trainer,
    file: &[u8],
    parts: FindFile,
    (seed, runs): (u64, usize),
) -> Vec<[Spots; 2]> {
    let mut told: Vec<Moment> = Vec::new();
    let (mut run, mut picture) = (0, 0);
    let mut talk = |moments: Vec<Moment>| -> Later<'static, Option<Turn>> {
        let mut hits = Vec::new();
        if let Some(moment) = moments.last() {
            if picture == 60 {
                let bots = moment.bots.iter().enumerate();
                let there = bots.filter_map(|(slot, bot)| Some((slot, bot.as_ref()?)));
                let food = there.filter(|(_, bot)| bot.place[1].abs() < 500.0);
                hits.extend(food.take(2).map(|(slot, bot)| Hit {
                    slot,
                    number: bot.number,
                    damage: 100.0,
                    time: moment.time,
                }));
            }
            if picture == 60 || picture == 180 {
                told.push(moment.clone());
            }
        }
        picture += 1;
        let next = if picture <= 180 {
            Some(Turn {
                until: f64::from(picture) / 60.0,
                hits,
                ..Turn::default()
            })
        } else {
            (run, picture) = (run + 1, 0);
            (run < runs).then(|| Turn {
                restarts: true,
                ..Turn::default()
            })
        };
        Box::pin(ready(next))
    };
    let talk: &mut Talk = &mut talk;
    let scene = finish(game.play(file, "File", parts, Show::Play { seed, talk }));
    let scene = scene.expect("nothing waits").expect("it can be played");
    let height = told[0].bots.iter().flatten().map(|bot| bot.place[2]);
    let lowest = height.fold(f32::INFINITY, f32::min);
    let spots = |moment: &Moment, name: &str| {
        let bots = moment.bots.iter().flatten();
        let bots = bots.filter(|bot| scene.bots[bot.kind].name.contains(name));
        let spots = bots.map(|bot| {
            let [x, y, z] = bot.place;
            [x, y, z - lowest].map(|it| it.round() as i32)
        });
        let mut spots: Spots = spots.collect();
        spots.sort_unstable();
        spots
    };
    told.iter()
        .map(|moment| ["Foe", "Food"].map(|name| spots(moment, name)))
        .collect()
}

/// Everybody appears once in both games, at the same places of the map, each target at a point of its own, and whoever dies stays away. The third foe has no point of its own in the source, so it is inside another one and left out. That is also so if the run begins again, for which the game keeps some bots.
#[test]
fn nobody_comes_back() {
    let source = scenario();
    let converted = convert::convert(
        &Kovaaks,
        &Aimbeast,
        source.as_bytes(),
        "File",
        "File",
        &find_nothing,
        Effort::Quick,
    );
    let (new, report) = converted.expect("it can be converted");
    let parts = |name: &FileName| {
        let mut parts = new.parts.iter();
        let part = parts.find(|part| part.file_name().eq_ignore_ascii_case(&name.to_string()));
        part.map(|part| part.content.clone())
    };
    for seed in 1..5 {
        let mut old = crowds(&Kovaaks, source.as_bytes(), &find_nothing, (seed, 1));
        for [foes, food] in &mut old {
            assert_eq!(foes.len(), 3, "{seed}");
            foes.dedup();
            assert_eq!(foes.len(), 2, "{seed}");
            let count = food.len();
            food.dedup();
            assert_eq!(food.len(), count, "{seed}");
        }
        assert_eq!([old[0][1].len(), old[1][1].len()], [3, 1], "{seed}");
        let runs = crowds(&Aimbeast, &new.content, &parts, (seed, 4));
        assert_eq!(runs.len(), 8);
        for run in runs.chunks(2) {
            assert_eq!(run[0], old[0], "{seed}");
            assert_eq!(run[1][0], old[1][0], "{seed}");
            assert_eq!(run[1][1].len(), 1, "{seed}");
        }
    }
    let report = report.to_string();
    for text in ["it would always be inside another one", "Nobody comes back"] {
        assert!(report.contains(text), "{text}: {report}");
    }
}

/// An invincible bot without points that takes the only life of the player with its bite is no helper. It is one if the player has more lives, survives the bite or cannot be hurt (docs/porting-followup.md, C-020).
#[test]
fn who_bites_to_death_is_no_helper() {
    for (old, new, is_helper) in [
        ("", "", false),
        ("PlayerMaxLives=1", "PlayerMaxLives=0", true),
        ("HurtboxDamage=1", "HurtboxDamage=0.5", true),
        ("MapScale=1.0", "MapScale=1.0\nInvinciblePlayer=true", true),
    ] {
        let file = scenario().replacen(old, new, 1);
        let read = Kovaaks.read(file.as_bytes(), "File", &find_nothing);
        let (scenario, _) = read.expect("it is valid");
        let foe = scenario
            .bots
            .value
            .kinds
            .iter()
            .find(|kind| kind.name == "Foe");
        let foe = foe
            .and_then(|kind| kind.profile.as_ref())
            .expect("it is there");
        assert_eq!(foe.value.is_helper, is_helper, "{new}");
    }
}
