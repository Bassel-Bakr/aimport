//! Checks which movement profiles stand still because of their recordings.

use super::*;
use crate::file::recordings::write;
use crate::read;
use contracts::scenario::profiles::{Dash, Player, Possession, Range, WallTurn};
use contracts::scenario::{BotKind, Sourced};
use physics::heights::pushed::samples::sphere;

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

/// Holds the key of the first ability in the only step of a file, in which the name has 5 letters.
fn press_ability(file: &mut [u8]) {
    let before = 4 + 4 + 10 + 8 + 10 + 4;
    file[before + 20 + 32 + 4 + 8 * 12 + 4] = 1;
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
        let mut recording = write(&[Recording {
            name: "Taped".to_owned(),
            steps: vec![step],
        }]);
        press_ability(&mut recording);
        let found = settled(&scenario(LOOPS, ability), &|_| Some(recording.clone()));
        assert_eq!(found, (is_still, None), "{ability}");
    }
}

/// A recording that leaves the movement to the bot changes nothing.
#[test]
fn only_recordings_of_movement_count() {
    let text = scenario("PlaybackOptions.LoopUponCompletion=true", "");
    assert_eq!(stops(&text, Step::default()), (false, None));
}

/// A recording that plays once has to last as long as the profile.
#[test]
fn short_recordings_do_not_stop_a_bot() {
    for (time, is_still) in [("0.5", true), ("0.6", false), ("0.0", false)] {
        let more = format!("PlaybackOptions.OverrideMovement=true\nMaxProfileChangeTime={time}");
        assert_eq!(
            stops(&scenario(&more, ""), Step::default()),
            (is_still, None),
            "{time}"
        );
    }
}

/// To play a scenario, its patterns get the directions of their recordings, and lose what a recording blocks.
#[test]
fn played_patterns_have_their_recordings() {
    let text = scenario(LOOPS, "");
    let document = Document::parse(&text).expect("the scenario is valid");
    let step = |time, right, forward| Step {
        time,
        right,
        forward,
        ..Step::default()
    };
    let steps = vec![
        step(0.0, -1.0, 0.0),
        step(0.5, 0.0, -1.0),
        step(2.0, 0.0, 0.0),
    ];
    let file = write(&[Recording {
        name: "Taped".to_owned(),
        steps,
    }]);
    let mut bot = sphere();
    bot.patterns = vec![Sourced::unsourced(Pattern {
        name: "Dodge".to_owned(),
        distance: Some(Range::new(100.0, 200.0)),
        walls: Some(WallTurn {
            delay: Range::default(),
            speed: None,
            gap: 0.0,
            ahead: false,
        }),
        ..Pattern::default()
    })];
    let mut scenario = Scenario::default();
    scenario.bots.value.kinds = vec![BotKind {
        name: "Bot".to_owned(),
        weight: 1.0,
        places: Vec::new(),
        profile: Some(Sourced::unsourced(bot)),
    }];
    attach(&mut scenario, &document, "File", &|_| Some(file.clone()));
    let bot = scenario.bots.value.kinds[0].profile.as_ref();
    let pattern = &bot.expect("there is a bot").value.patterns[0].value;
    let step = |sideways, forward, time| profiles::Step {
        sideways,
        forward,
        time,
    };
    let expected = profiles::Recording {
        steps: vec![
            step(Some(Half::There), None, 0.5),
            step(None, Some(Half::Back), 1.5),
        ],
        run: 2,
    };
    assert_eq!(pattern.recording, Some(expected));
    assert_eq!((pattern.distance, pattern.walls.is_some()), (None, false));
}

/// A dash along the keys of a bot follows those of its recording, and any other one still leads ahead.
#[test]
fn dashes_follow_recordings() {
    let step = Step {
        right: 1.0,
        ..Step::default()
    };
    let file = write(&[Recording {
        name: "Taped".to_owned(),
        steps: vec![step, Step { time: 0.5, ..step }],
    }]);
    for (is_along, heading) in [("true", Heading::Moving), ("false", Heading::Ahead)] {
        let text = scenario(LOOPS, "Rush.abilmov").replace(
            "[Map Data]",
            &format!("[Movement Ability Profile]\nName=Rush\nMainVelocitySetToMovementKeys={is_along}\n\n[Map Data]"),
        );
        let document = Document::parse(&text).expect("the scenario is valid");
        let mut bot = sphere();
        bot.patterns = vec![Sourced::unsourced(Pattern {
            name: "Dodge".to_owned(),
            ..Pattern::default()
        })];
        let mut dash = Sourced::unsourced(Dash {
            heading: Heading::Ahead,
            way: 100.0,
            time: 0.1,
            pause: Range::default(),
            waits: false,
            hits: None,
            up: None,
            kept: None,
        });
        dash.sources = vec!["[Movement Ability Profile] Rush".to_owned()];
        bot.dash = Some(dash);
        let mut scenario = Scenario::default();
        scenario.bots.value.kinds = vec![BotKind {
            name: "Bot".to_owned(),
            weight: 1.0,
            places: Vec::new(),
            profile: Some(Sourced::unsourced(bot)),
        }];
        attach(&mut scenario, &document, "File", &|_| Some(file.clone()));
        let bot = scenario.bots.value.kinds[0].profile.as_ref();
        let dash = bot.and_then(|bot| bot.value.dash.as_ref());
        assert_eq!(
            dash.map(|dash| dash.value.heading),
            Some(heading),
            "{is_along}"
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
    } = possession.value;
    assert_eq!((name.as_str(), recording.run, turns), ("Taped", 2, false));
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
    assert_eq!(possession.caveats, [ONLY_WAYS, ONCE]);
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
