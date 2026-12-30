//! Plays a small cave whose diver only moves the mouse in the source (docs/porting-followup.md, C-121).

use aimbeast::Aimbeast;
use contracts::choices::{Choice, Choices};
use contracts::run::{Later, Moment, Talk, Turn};
use contracts::scene::Show;
use contracts::trainer::{FileName, FindFile, Trainer};
use contracts::{Effort, Options};
use geometry::maths::Maths;
use kovaaks::Kovaaks;
use simulation::session::finish;
use std::cell::Cell;
use std::rc::Rc;

/// Returns a scenario with a closed room, in which a wall leaves a gap below the ceiling. The diver begins on one side, with a fish, and another fish is behind the wall. A recording may hold a key for the diver.
fn scenario(more: &str) -> String {
    let brush = |[x, y, z, wide, deep, high]: [f64; 6]| {
        format!(
            r#"{{"location":"{x:.1}, {y:.1}, {z:.1}","mesh":"Cube","name":"Default","rotation":"0.0, 0.0, 0.0","scale":"{:.1}, {:.1}, {:.1}","type":"brush"}}"#,
            wide / 100.0,
            deep / 100.0,
            high / 100.0
        )
    };
    let point = |place: [f64; 3], team: i32, whose: &str| {
        let [x, y, z] = place;
        format!(
            r#"{{"location":"{x:.1}, {y:.1}, {z:.1}","name":"SpawnPoint","properties":[{{"name":"Name","value":""}},{{"name":"TeamMask","value":{team}}},{{"name":"PermittedCharacterProfiles","value":"{whose}"}}],"rotation":"0.0, 0.0, 0.0","scale":"0.3, 0.3, 0.3","type":"gameObject"}}"#
        )
    };
    let objects = [
        brush([-2000.0, -300.0, -100.0, 4000.0, 600.0, 100.0]),
        brush([-2000.0, -300.0, 1000.0, 4000.0, 600.0, 100.0]),
        brush([-2000.0, -400.0, -100.0, 4000.0, 100.0, 1200.0]),
        brush([-2000.0, 300.0, -100.0, 4000.0, 100.0, 1200.0]),
        brush([-2100.0, -400.0, -100.0, 100.0, 800.0, 1200.0]),
        brush([2000.0, -400.0, -100.0, 100.0, 800.0, 1200.0]),
        brush([0.0, -300.0, 0.0, 100.0, 600.0, 500.0]),
        point([-1700.0, 0.0, 300.0], 1, "Me"),
        point([-1000.0, 100.0, 300.0], 2, "Fish"),
        point([1200.0, -100.0, 300.0], 2, "Fish"),
    ];
    format!(
        "IsChallenge=true\nTimelimit=60\nPlayerProfile=Me\nPlayerTeam=1\nMapScale=1.0\nAddedBots=Fish.bot;Fish.bot\nBotTeams=2;2\nBotMaxLives=1;1\nScorePerTime=1000\nMapName=Box.json\n\
         [Character Profile]\nName=Me\nMaxHealth=100\nMaxSpeed=1000\nMaxCrouchSpeed=1000\nAcceleration=8000\nIsFlyer=true\nFlightObeysPitch=true\nGravity=0\nMainBBType=Spheroid\nMainBBRadius=40\nMainBBHeight=80\nAbilityProfileNames=mouth.abilmelee;;;\nDisableCharacterCollision=true\n{more}\n\
         [Melee Ability Profile]\nName=mouth\nMaxCharges=100\nChargesOnSpawn=1\nChargeTimer=0.00001\nDelayAfterUse=0.00001\nAbilityDuration=0.00001\nHurtboxRadius=20\nHurtboxDamage=1\nFullyAuto=true\n\
         [Bot Profile]\nName=Fish\nCharacterProfile=Fish\nDodgeProfileNames=Aside\n[Dodge Profile]\nName=Aside\nToggleLeftRight=true\nMinLRTimeChange=1\nMaxLRTimeChange=5\n\
         [Character Profile]\nName=Fish\nMaxHealth=1\nMaxSpeed=150\nAcceleration=150\nIsFlyer=true\nGravity=0\nMainBBType=Spheroid\nMainBBRadius=50\nMainBBHeight=100\n\
         [Map Data]\n{{\"materialSets\":[],\"objects\":[{}],\"version\":\"1\"}}",
        objects.join(",")
    )
}

/// The settings with which a recording holds a key of the player from the begin on.
const TAPE: &str = "PlaybackOnSpawn=Tape\nPlaybackOptions.PlaybackMode=Input\nPlaybackOptions.OverrideAbilities=true\nPlaybackOptions.OverrideMovement=true\nPlaybackOptions.OverrideRotation=false\nPlaybackOptions.LoopUponCompletion=true";

/// Returns a file with a recording that holds the key for ahead, and presses the one of the first ability and then holds it, as KovaaKs records that. It begins after 0.02 s, because a press at the very begin has no effect.
fn tape() -> Vec<u8> {
    let name = [&5_i32.to_le_bytes()[..], b"Tape\0"].concat();
    let step = |number: i32| {
        let time = (number + 1) as f32 / 50.0;
        let numbers = [time, 0.0, 0.0, 1.0, 0.0].map(f32::to_le_bytes);
        let first = if number == 0 { [0, 1] } else { [1, 0] };
        let abilities = [4, first[0], first[1], 0, 0, 0, 1, 0, 0, 2, 0, 0, 3];
        let abilities = abilities.map(i32::to_le_bytes);
        let numbers = numbers.as_flattened();
        [
            numbers,
            &[0; 32 + 4],
            abilities.as_flattened(),
            &[0; 32 + 36 + 1],
        ]
        .concat()
    };
    let steps: Vec<_> = (0..100).flat_map(step).collect();
    let count = 100_i32.to_le_bytes();
    let one = 1_i32.to_le_bytes();
    let recording = [
        &0x54be_a945_u32.to_le_bytes(),
        &one[..],
        &name,
        &count,
        &steps,
    ]
    .concat();
    let start = 0x4eee_fa5e_u32.to_le_bytes();
    let end = 0x2bc7_3598_u32.to_le_bytes();
    [&start, &one[..], &name, &recording, &[0; 8], &end].concat()
}

/// How a run went: how many bots were left, when it was over, and how many points it gave.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Run {
    /// The bots that nobody touched.
    left: usize,
    /// When the run was over by itself.
    end: Option<f64>,
    /// The points.
    score: Option<f64>,
}

/// Plays a scenario with the key for ahead, or without any: the view turns to the nearest bot ahead, over the wall until the player is behind that.
fn swim(game: &dyn Trainer, file: &[u8], find_file: FindFile, ahead: f64) -> Run {
    let run: Rc<Cell<Run>> = Rc::default();
    let (seen, mut now) = (run.clone(), 0.0);
    let mut talk = move |moments: Vec<Moment>| {
        now += 1.0 / 60.0;
        let mut turn = Turn {
            until: now,
            keys: [ahead, 0.0],
            ..Turn::default()
        };
        if let Some(moment) = moments.last() {
            let end = moment.ends.filter(|end| *end <= moment.time);
            seen.set(Run {
                left: moment.bots.iter().flatten().count(),
                end,
                score: moment.score,
            });
            let eyes = moment.eyes.unwrap_or_default().map(f64::from);
            let next = moment
                .bots
                .iter()
                .flatten()
                .map(|bot| bot.place.map(f64::from));
            let next = next.min_by(|one, other| one[0].total_cmp(&other[0]));
            let mut way = next.unwrap_or(eyes);
            if eyes[0] < 150.0 && way[0] > 0.0 {
                way = [
                    eyes[0] + 100.0,
                    0.0,
                    if eyes[0] < -100.0 {
                        eyes[2] + 150.0
                    } else {
                        eyes[2]
                    },
                ];
            }
            let [x, y, z] = [0, 1, 2].map(|axis| way[axis] - eyes[axis]);
            (turn.yaw, turn.pitch) = (y.arctangent_over(x), z.arctangent_over(x.hypotenuse(y)));
        }
        let goes_on = now < 20.0 && seen.get().end.is_none();
        Box::pin(async move { goes_on.then_some(turn) }) as Later<'static, Option<Turn>>
    };
    let talk: &mut Talk = &mut talk;
    let show = Show::Play { seed: 1, talk };
    let scene = finish(game.play(file, "File", find_file, show));
    scene.expect("it is played").expect("the scenario is valid");
    run.get()
}

/// A diver whom a recording moves ahead presses no key in the source, and none in the conversion either: turning the view is enough to touch all bots, and that ends the run with points for the time that is left.
#[test]
fn divers_only_turn_the_view() {
    let source = scenario(TAPE);
    let file = tape();
    let find_file = |name: &FileName| (name.to_string() == "File.bin").then(|| file.clone());
    let old = swim(&Kovaaks, source.as_bytes(), &find_file, 0.0);
    assert!(old.left == 0 && old.end.is_some(), "{old:?}");
    let converted = convert::convert(
        &Kovaaks,
        &Aimbeast,
        source.as_bytes(),
        "File",
        "File",
        &find_file,
        Effort::Quick,
    );
    let (new, report) = converted.expect("the scenario is valid");
    let parts = |name: &FileName| {
        let mut parts = new.parts.iter();
        let part = parts.find(|part| part.file_name().eq_ignore_ascii_case(&name.to_string()));
        part.map(|part| part.content.clone())
    };
    let run = swim(&Aimbeast, &new.content, &parts, 0.0);
    assert!(run.left == 0 && run.end.is_some(), "{run:?}\n{report}");
    assert!(run.score.is_some_and(|score| score > 0.0), "{run:?}");
    let [old, new] = [old, run].map(|run| run.end.unwrap_or_default());
    assert!((new - old).abs() < 0.25 * old, "{new} instead of {old} s");
}

/// Whoever chooses to hold the key for ahead gets nowhere without it, and to all bots with it. The report says why another key is needed (C-122, C-123).
#[test]
fn divers_can_choose_to_hold_the_key() {
    let source = scenario(TAPE);
    let file = tape();
    let find_file = |name: &FileName| (name.to_string() == "File.bin").then(|| file.clone());
    let options = Options {
        effort: Effort::Quick,
        choices: Choices::default().with(Choice::Carried, false),
    };
    let converted = convert::convert(
        &Kovaaks,
        &Aimbeast,
        source.as_bytes(),
        "File",
        "File",
        &find_file,
        options,
    );
    let (new, report) = converted.expect("the scenario is valid");
    assert_eq!(report.offers, [Choice::Carried]);
    let mut reasons = report.entries.iter().flat_map(|entry| &entry.reasons);
    assert!(
        reasons.any(|reason| reason.contains("as chosen")),
        "{report}"
    );
    let parts = |name: &FileName| {
        let mut parts = new.parts.iter();
        let part = parts.find(|part| part.file_name().eq_ignore_ascii_case(&name.to_string()));
        part.map(|part| part.content.clone())
    };
    let [with, without] = [1.0, 0.0].map(|key| swim(&Aimbeast, &new.content, &parts, key));
    assert!(with.left == 0 && with.end.is_some(), "{with:?}");
    assert!(without.left == 2 && without.end.is_none(), "{without:?}");
}
