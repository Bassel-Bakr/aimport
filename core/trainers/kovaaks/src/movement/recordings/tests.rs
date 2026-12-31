//! Checks which movement profiles stand still because of their recordings.

use super::*;
use crate::file::recordings::write;
use crate::read;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{JumpKey, Player, Possession, Range};

/// Returns a scenario with a bot whose movement profile plays the recording `Taped`, with some more settings
/// of the profile, and an ability of the bot.
fn scenario(more: &str, ability: &str) -> String {
    format!(
        "Name=Test\n\n[Bot Profile]\nName=Bot\nCharacterProfile=Body\nDodgeProfileNames=Dodge\n\n\
         [Bot Profile]\nName=Other\nCharacterProfile=Able\nDodgeProfileNames=Else\n\n\
         [Character Profile]\nName=Able\nAbilityProfileNames=Blink.abilmov;;;\n\n[Character Profile]\nName=Body\n\
         AbilityProfileNames={ability};;;\n\n[Dodge Profile]\nName=Dodge\nToggleLeftRight=true\n\
         PlaybackProfile=Taped\nPlaybackOptions.PlaybackMode=Input\n{more}\n\n[Map Data]\n{{}}"
    )
}

/// The options with which a recording takes over the movement again and again.
const LOOPS: &str =
    "PlaybackOptions.OverrideMovement=true\nPlaybackOptions.LoopUponCompletion=true";

/// Tells whether a bot stands still, and what is lost, if its recording has a step.
fn stops(text: &str, step: Step) -> (bool, Option<Lost>) {
    let recording = Recording {
        name: "taped".to_owned(),
        steps: vec![step, Step { time: 0.5, ..step }],
    };
    let file = write(&[recording]);
    settled(text, &|name| {
        (name.to_string() == "File.bin").then(|| file.clone())
    })
}

/// Returns a file with a single step, in which the name has 5 letters, where that holds the key of the first ability. It only has its plain part, because
/// a compressed one would count instead of that (0x141157790).
fn press_ability(file: &[u8]) -> Vec<u8> {
    let before = 4 + 4 + 10 + 8 + 10 + 4;
    let mut plain = file[..before + 273].to_vec();
    plain[before + 20 + 32 + 4 + 8 * 12 + 4] = 1;
    [&plain, &0_i64.to_le_bytes()[..], &file[file.len() - 4..]].concat()
}

/// Tells whether a bot stands still with a file, and what is lost.
fn settled(text: &str, find_file: FindFile) -> (bool, Option<Lost>) {
    let mut document = Document::parse(text).expect("the scenario is valid");
    let lost = settle(&mut document, "File", find_file);
    let sections = document.sections.iter();
    let mut dodges = sections.filter(|section| section.name == DODGE.name);
    let profile = DODGE.read(dodges.next());
    let is_still = !profile.flag("ToggleLeftRight") && !profile.flag("ToggleForwardBack");
    assert_eq!(is_still, profile.text("PlaybackProfile").is_empty());
    (is_still, lost)
}

/// A bot stands still if its recording presses nothing.
#[test]
fn empty_recordings_stop_a_bot() {
    let idle = Step::default();
    assert_eq!(stops(&scenario(LOOPS, ""), idle), (true, None));
}

/// A recording with a direction or a jump does not stop a bot.
#[test]
fn other_recordings_stay() {
    let idle = Step::default();
    let steps = [
        Step {
            forward: 1.0,
            ..idle
        },
        Step {
            right: -1.0,
            ..idle
        },
        Step {
            jumps: true,
            ..idle
        },
        Step {
            crouches: true,
            ..idle
        },
    ];
    for step in steps {
        assert_eq!(stops(&scenario(LOOPS, ""), step), (false, None), "{step:?}");
    }
}

/// A key for an ability only counts if the bot has one, whatever other bots have.
#[test]
fn abilities_need_a_bot_that_has_one() {
    let step = Step {
        acts: true,
        ..Step::default()
    };
    for (ability, is_still) in [("", true), ("Dash.abilmov", false)] {
        let recording = press_ability(&write(&[Recording {
            name: "Taped".to_owned(),
            steps: vec![step],
        }]));
        let found = settled(&scenario(LOOPS, ability), &|_| Some(recording.clone()));
        assert_eq!(found, (is_still, None), "{ability}");
    }
}

/// A recording that leaves the movement to the bot changes nothing. It only does that if its profile says so (0x140d23ea0).
#[test]
fn only_recordings_of_movement_count() {
    let text = scenario("PlaybackOptions.OverrideMovement=false", "");
    assert_eq!(stops(&text, Step::default()), (false, None));
}

/// A recording that plays once has to last as long as the profile. It plays again and again unless its profile says something else (0x140d23ea0).
#[test]
fn short_recordings_do_not_stop_a_bot() {
    for (time, is_still) in [("0.5", true), ("0.6", false), ("0.0", false)] {
        let more = format!("PlaybackOptions.LoopUponCompletion=false\nMaxProfileChangeTime={time}");
        assert_eq!(
            stops(&scenario(&more, ""), Step::default()),
            (is_still, None),
            "{time}"
        );
    }
}

/// A missing or damaged file is lost, but only if a profile needs it.
#[test]
fn missing_files_are_lost() {
    let text = scenario(LOOPS, "");
    let lost = |reason| (false, Some(("File.bin".to_owned(), reason)));
    assert_eq!(settled(&text, &|_| None), lost(MISSING));
    assert_eq!(settled(&text, &|_| Some(vec![1, 2, 3])), lost(DAMAGED));
    let plain = text.replace("=Taped", "=");
    let mut document = Document::parse(&plain).expect("the scenario is valid");
    assert_eq!(settle(&mut document, "File", &|_| None), None);
}

/// Reads the player of a scenario whose character plays a recording when it appears, with some more settings, and returns
/// the player with what is lost.
fn possessed(more: &str, steps: &[Step]) -> (Sourced<Player>, Option<Lost>) {
    let text = format!(
        "Name=Test\nPlayerProfile=Me\nMapName=Map\nAddedBots=A.bot\n\n[Character Profile]\nName=Me\nPlaybackOnSpawn=taped\n\
         PlaybackOptions.PlaybackMode=Input\nPlaybackOptions.OverrideRotation=false\n\
         PlaybackOptions.OverrideAbilities=false\nPlaybackOptions.OverrideWeapons=false\n{more}\n\n[Map Data]\n{{}}"
    );
    let file = write(&[Recording {
        name: "Taped".to_owned(),
        steps: steps.to_vec(),
    }]);
    let document = Document::parse(&text).expect("the scenario is valid");
    let (mut scenario, _) = read::read(&document, "File").expect("the scenario is valid");
    let lost = possess(&mut scenario, &document, "File", &|_| Some(file.clone()));
    (scenario.player.expect("there is a player"), lost)
}

/// A recording moves the player in its directions and its order, and says what it leaves out.
#[test]
fn recordings_move_the_player() {
    let step = |time, right| Step {
        time,
        right,
        ..Step::default()
    };
    let steps = [step(0.0, 1.0), step(0.5, -1.0), step(1.5, -1.0)];
    let (player, lost) = possessed(LOOPS, &steps);
    assert_eq!(lost, None);
    assert_eq!(player.caveats, Vec::<&str>::new());
    let possession = player
        .value
        .possession
        .expect("a recording moves the player");
    assert_eq!(possession.sources, ["File.bin"]);
    assert_eq!(possession.caveats, Vec::<&str>::new());
    let Possession {
        name,
        recording,
        turns,
        stands,
        whims,
    } = possession.value;
    assert_eq!(
        (name.as_str(), recording.run, turns, stands, whims),
        ("Taped", 2, false, None, None)
    );
    let found = recording
        .steps
        .iter()
        .map(|step| (step.sideways, step.time));
    let expected = [(Some(Half::Back), 0.5), (Some(Half::There), 1.0)];
    assert_eq!(found.collect::<Vec<_>>(), expected);
    let once = LOOPS.replace("Completion=true", "Completion=false");
    let jumping = Step {
        jumps: true,
        ..steps[0]
    };
    let (player, _) = possessed(&once, &[jumping, steps[1]]);
    let possession = player
        .value
        .possession
        .expect("a recording moves the player");
    assert_eq!(possession.caveats, [WAYS_AND_JUMPS, ONCE]);
}

/// A recording that starts when a bot appears is all that moves it, even if it does not dodge. Without the file, the bot
/// stays as it is.
#[test]
fn recordings_move_bots() {
    let text = format!(
        "Name=Test\nPlayerProfile=Me\nMapName=Map\nAddedBots=Bot.bot\n\n[Bot Profile]\nName=Bot\nCharacterProfile=Body\n\
         DodgeProfileNames=Dodge\nNoDodging=true\n\n[Character Profile]\nName=Body\nPlaybackOnSpawn=taped\n\
         PlaybackOptions.PlaybackMode=Input\nPlaybackOptions.OverrideRotation=true\n{LOOPS}\n\n[Dodge Profile]\n\
         Name=Dodge\n\n[Map Data]\n{{}}"
    );
    let step = |time, right| Step {
        time,
        right,
        ..Step::default()
    };
    let file = write(&[Recording {
        name: "Taped".to_owned(),
        steps: vec![step(0.0, 1.0), step(0.5, -1.0), step(1.5, -1.0)],
    }]);
    let document = Document::parse(&text).expect("the scenario is valid");
    let bot = |find_file: FindFile| {
        let (mut scenario, _) = read::read(&document, "File").expect("the scenario is valid");
        let lost = possess(&mut scenario, &document, "File", find_file);
        let mut kinds = scenario.bots.value.kinds.into_iter();
        let bot = kinds.next().and_then(|kind| kind.profile);
        (bot.expect("there is a bot"), lost)
    };
    let (found, lost) = bot(&|_| Some(file.clone()));
    assert_eq!(lost, None);
    assert!(!found.caveats.contains(&RECORDED));
    let [pattern] = &found.value.patterns[..] else {
        panic!("only the recording moves the bot");
    };
    assert_eq!(pattern.sources, ["File.bin"]);
    assert_eq!(pattern.caveats, [ONLY_WAYS]);
    let recording = pattern.value.recording.as_ref();
    assert_eq!(recording.map(|it| (it.steps.len(), it.run)), Some((2, 2)));
    let sideways = pattern.value.sideways.map(|it| (it.there, it.back));
    assert_eq!(sideways, Some((Range::new(1.0, 1.0), Range::new(0.5, 0.5))));
    let (found, lost) = bot(&|_| None);
    assert_eq!(lost, Some(("File.bin".to_owned(), MISSING)));
    assert!(found.value.patterns.is_empty() && found.caveats.contains(&RECORDED));
}

/// A recording that leaves the movement to the player is still lost.
#[test]
fn other_recordings_leave_the_player() {
    let step = Step {
        forward: 1.0,
        ..Step::default()
    };
    let (player, _) = possessed(
        "PlaybackOptions.OverrideMovement=false",
        &[step, Step { time: 1.0, ..step }],
    );
    assert_eq!(player.value.possession, None);
    assert_eq!(player.caveats, [RECORDED]);
}

/// A key that is held makes the player jump at each landing with `CanPogoJump`, and only once without it. A key that is pressed in the air counts at the landing with `AllowBufferedJumps`, and else it has to be pressed again on the ground. Here, each flight takes 1 s.
#[test]
fn keys_of_a_recording_make_the_player_jump() {
    let recording = |presses: &[(f32, bool)]| Recording {
        name: String::new(),
        steps: presses
            .iter()
            .map(|(time, jumps)| Step {
                time: *time,
                jumps: *jumps,
                ..Step::default()
            })
            .collect(),
    };
    let movement = |keeps_jumping, remembers| Movement {
        gravity: 800.0,
        jump_speed: Range::new(300.0, 500.0),
        keeps_jumping,
        jump_key: Some(JumpKey {
            remembers,
            blocked: [0.0; 2],
            counts: 0.0,
        }),
        ..Movement::default()
    };
    let held: Vec<_> = (0..40).map(|step| (step as f32 * 0.1, true)).collect();
    let late = [
        (0.0, false),
        (0.5, true),
        (0.6, false),
        (1.7, true),
        (1.8, false),
    ];
    let early = [
        (0.0, true),
        (0.1, false),
        (0.8, true),
        (1.2, true),
        (1.3, false),
    ];
    for (presses, keeps_jumping, remembers, expected) in [
        (held.as_slice(), true, false, Some(0.0)),
        (&held[..], false, false, Some(0.0)),
        (&late[..], false, false, Some(0.35)),
        (&early[..], false, true, Some(0.1)),
        (&early[..], false, false, Some(0.0)),
        (&late[..1], true, true, None),
    ] {
        let found = stands(&recording(presses), &movement(keeps_jumping, remembers));
        let is_same = match (found, expected) {
            (Some(found), Some(expected)) => (found - expected).abs() < 0.06,
            (found, expected) => found == expected,
        };
        assert!(is_same, "{found:?} instead of {expected:?}");
    }
}

/// A camera at the end of an arm hangs above the player if the recording always looks straight down, which a file can have as 270° too. It does not if it looks elsewhere, or if the recording does not turn the view.
#[test]
fn cameras_hang_above_the_player() {
    let looking = |up: f32| {
        [0.0, 1.0].map(|time| Step {
            time,
            view: [up, 90.0, 0.0],
            ..Step::default()
        })
    };
    let arm = "ThirdPersonCamera=true\nTPSArmLength=1250.0\nTPSOffset=X=0.0 Y=0.0 Z=0.0";
    let above = |settings: &str, up: f32| {
        let more = format!("{LOOPS}\n{arm}\n{settings}");
        possessed(&more, &looking(up)).0.value.above
    };
    let turns = "PlaybackOptions.OverrideRotation=true";
    for up in [-89.9, 270.1] {
        let [height, view] = above(turns, up).expect("it hangs above the player");
        assert_eq!(height, 1250.0);
        assert!((view + 89.9).abs() < 1e-4, "{view}");
    }
    assert_eq!(above(turns, -30.0), None);
    assert_eq!(above("", -89.9), None);
}
