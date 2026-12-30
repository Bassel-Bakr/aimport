//! Plays a bot that rides along its path on an invisible block, next to the one of the source (docs/porting-followup.md, C-051).

use crate::lines::strays;
use aimbeast::Aimbeast;
use contracts::report::Report;
use contracts::scene::{Scene, Show, Wish};
use contracts::trainer::{FileName, FindFile, Trainer};
use contracts::{Effort, NewScenario};
use geometry::maths::Maths;
use kovaaks::Kovaaks;
use physics::PHYSICS;
use simulation::session::finish;

/// How many seconds a run lasts.
const RUN: f64 = 10.0;

/// How many centimetres a ball flies in a second.
const SPEED: f64 = 900.0;

/// Returns a scenario whose flying ball goes round four waypoints of different heights in front of the player for 10 s. Nobody can kill it.
fn scenario() -> String {
    let point = |kind: &str, [x, y, z]: [i32; 3], properties: &str| {
        format!(
            r#"{{"location":"{x}.0, {y}.0, {z}.0","name":"{kind}","properties":[{properties}],"rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0","type":"gameObject"}}"#
        )
    };
    let way = |name: &str, place: [i32; 3]| {
        point(
            "Waypoint",
            place,
            &format!(r#"{{"name":"Name","value":"{name}"}}"#),
        )
    };
    let path = r#"{"name":"TeamMask","value":2},{"name":"Path","value":"a,b,c,d"},{"name":"LoopingPath","value":true}"#;
    let objects = [
        point(
            "SpawnPoint",
            [0, 0, 100],
            r#"{"name":"TeamMask","value":1}"#,
        ),
        point("SpawnPoint", [1500, 0, 600], path),
        way("a", [1500, 700, 300]),
        way("b", [1500, 500, 1100]),
        way("c", [1500, -800, 900]),
        way("d", [1500, -300, 250]),
    ];
    format!(
        "IsChallenge=true\nTimelimit=10\nPlayerProfile=Me\nPlayerTeam=1\nMapScale=1.0\nAddedBots=Ball.bot\nBotTeams=2\nBotMaxLives=0\nInvincibleBots=true\nMapName=Room.map\n\
         [Character Profile]\nName=Me\nMaxHealth=100\nMaxSpeed=0\nGravity=1\nMainBBType=Cylindrical\nMainBBRadius=40\nMainBBHeight=200\nWeaponProfileNames=Gun;;\n\
         [Weapon Profile]\nName=Gun\nDamagePerShot=1\nTimeBetweenShots=0.1\nMagazineMax=0\n\
         [Bot Profile]\nName=Ball\nCharacterProfile=Ball\nNoAiming=true\nUseMinimumRespawnTime=true\nDodgeProfileNames=Along\nDodgeProfileWeights=1.0\n[Dodge Profile]\nName=Along\nMaxTargetDistance=100000\nMinTargetDistance=1\nToggleLeftRight=false\nToggleForwardBack=false\nJumpFrequency=0\nCrouchInAirFrequency=0\nWaypointLogic=FollowAimAtWaypoint\nWaypointTurnRate=100000\n\
         [Character Profile]\nName=Ball\nMaxHealth=50\nMaxSpeed=900\nAcceleration=100000\nFriction=100000\nAerialVerticalTurningFriction=100000\nTerminalVelocity=900\nDragCoefficient=1\nClampVelocityToInputSpeed=true\nIsFlyer=true\nFlightObeysPitch=true\nGravity=0\nMainBBType=Spheroid\nMainBBRadius=40\nMainBBHeight=80\n\
         [Map Data]\n{{\"materialSets\":[],\"objects\":[{}],\"version\":\"1\"}}",
        objects.join(",")
    )
}

/// Converts a scenario.
fn converted(source: &str) -> (NewScenario, Report) {
    let converted = convert::convert(
        &Kovaaks,
        &Aimbeast,
        source.as_bytes(),
        "File",
        "File",
        &|_: &FileName| None,
        Effort::Quick,
    );
    converted.expect("the scenario is valid")
}

/// Plays a whole run of a scenario with so many frames in each picture of 1/60 s, or with as many as the converter does.
fn play(game: &dyn Trainer, file: &[u8], find_file: FindFile, frames: Option<u32>) -> Scene {
    let wish = Wish {
        time: RUN,
        life: None,
        seed: 100,
        frames,
        is_plain: true,
        is_uneven: false,
    };
    let scene = finish(game.play(file, "File", find_file, Show::Watch(wish)));
    scene.expect("it is played").expect("the scenario is valid")
}

/// Returns how far two bots are apart at each moment at which both are there. A new map can be higher or lower as a whole, so the first moment counts as the same height.
fn gaps(old: &Scene, new: &Scene) -> Vec<f64> {
    let [one, other] = [old, new].map(|scene| scene.tracks[0].as_chunks::<6>().0);
    let pairs = one.iter().zip(other);
    let pairs: Vec<_> = pairs
        .filter(|(old, new)| old[0] >= 0.0 && new[0] >= 0.0)
        .collect();
    let lift = pairs
        .first()
        .map_or(0.0, |(old, new)| f64::from(old[3] - new[3]));
    let gap = |(old, new): (&[f32; 6], &[f32; 6])| {
        let [x, y, z] = [1, 2, 3].map(|axis| f64::from(old[axis] - new[axis]));
        (x * x + y * y + (z - lift) * (z - lift)).sqrt()
    };
    pairs.into_iter().map(gap).collect()
}

/// The new bot is where the old one is in the run from which the places come, at every frame rate: it gets there once in each step of 0.1 s and never falls behind.
#[test]
fn riders_are_where_the_source_is() {
    let source = scenario();
    let nothing = |_: &FileName| None;
    let (new, report) = converted(&source);
    let parts = |name: &FileName| {
        let mut parts = new.parts.iter();
        let part = parts.find(|part| part.file_name().eq_ignore_ascii_case(&name.to_string()));
        part.map(|part| part.content.clone())
    };
    let old = play(&Kovaaks, source.as_bytes(), &nothing, None);
    for frames in [1, 4, 16] {
        let new = play(&Aimbeast, &new.content, &parts, Some(frames));
        let gaps = gaps(&old, &new);
        let least = |part: &[f64; 3]| part.iter().copied().fold(f64::INFINITY, f64::min);
        let steps = gaps.as_chunks().0.iter();
        let late = steps.map(least).fold(0.0, f64::max);
        assert!(
            late < 0.1,
            "{late} cm late at {} frames per second\n{report}",
            60 * frames
        );
    }
}

/// The block does not wait for a bot that comes back. So a bot only rides if all shots of a run together do not kill it: 100 of them with a damage of 1 each.
#[test]
fn only_bots_that_outlast_a_run_ride() {
    let rides = |health: u32| {
        let source = scenario()
            .replace("InvincibleBots=true", "InvincibleBots=false")
            .replace("MaxHealth=50\n", &format!("MaxHealth={health}\n"));
        let report = converted(&source).1.to_string();
        report.contains("invisible block that moves along")
    };
    assert_eq!([50, 1000].map(rides), [false, true]);
}

/// Returns how far a bot between those two waypoints may be from where it should. Each way ends with a frame, so it can be one too long, and so can its start and the turn of the source. Besides, a scene only
/// shows the places of its pictures, so the farthest one can be missing.
fn may_miss(scene: &Scene, frames: u32) -> f64 {
    let ways = RUN * SPEED / f64::hypot(800.0, 850.0);
    SPEED * ((ways + 2.0) / (60.0 * f64::from(frames)) + 1.0 / scene.rate)
}

/// Returns how far apart the farthest places of a bot are in a scene, for the one that gets around the most.
fn widest(scene: &Scene) -> f64 {
    let widest = scene.tracks.iter().map(|track| {
        let there = track.as_chunks::<6>().0.iter().filter(|it| it[0] >= 0.0);
        let places: Vec<_> = there.collect();
        let long = |axis: usize| {
            let all = places.iter().map(|place| f64::from(place[axis]));
            all.clone().fold(f64::NEG_INFINITY, f64::max) - all.fold(f64::INFINITY, f64::min)
        };
        long(1).hypotenuse(long(2)).hypotenuse(long(3))
    });
    widest.fold(0.0, f64::max)
}

/// A bot that begins in the middle of a straight path between two waypoints stays on that for a whole run. Each of its ways may only be a frame too long, because the game looks at its times once in a frame, and the source may turn a frame after it has reached a waypoint. Until 30 December 2026, its shorter first way came back again and again, and it got farther away
/// with each round.
#[test]
fn bots_stay_on_their_paths() {
    let source = scenario().replace("a,b,c,d", "b,d");
    let more = r#"{"location":"1500.0, 100.0, 675.0","name":"SpawnPoint","properties":[{"name":"TeamMask","value":2},{"name":"Path","value":"d,b"},{"name":"LoopingPath","value":true}],"rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0","type":"gameObject"},"#;
    let source = source.replacen("\"objects\":[", &format!("\"objects\":[{more}"), 1);
    let nothing = |_: &FileName| None;
    let (new, report) = converted(&source);
    let parts = |name: &FileName| {
        let mut parts = new.parts.iter();
        let part = parts.find(|part| part.file_name().eq_ignore_ascii_case(&name.to_string()));
        part.map(|part| part.content.clone())
    };
    for frames in [1, 4, 16] {
        let old = widest(&play(&Kovaaks, source.as_bytes(), &nothing, Some(frames)));
        let new = play(&Aimbeast, &new.content, &parts, Some(frames));
        let may = may_miss(&new, frames);
        let new = widest(&new);
        assert!(
            (new - old).abs() <= may,
            "BLOCKED: a bot does not stay on its path: it gets {new:.0} cm around instead of {old:.0} at {} frames per second.\nFIX: its first way must not come back (core/trainers/aimbeast/src/write/middles.rs), and nothing else may change the times of its ways.\n{report}",
            60 * frames
        );
    }
}

/// Such a bot flies along the straight line between its waypoints and back, so its movements to the side and up turn around at the same moment. The first ways begin and end with a frame, so each of the two can be one off, and each later way
/// another one. Until 30 December 2026, only the movement to the side had its shorter first way, and such bots flew ovals.
#[test]
fn bots_fly_straight_lines() {
    let source = scenario().replace("a,b,c,d", "b,d");
    let more = r#"{"location":"1500.0, 100.0, 675.0","name":"SpawnPoint","properties":[{"name":"TeamMask","value":2},{"name":"Path","value":"d,b"},{"name":"LoopingPath","value":true}],"rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0","type":"gameObject"},"#;
    let source = source.replacen("\"objects\":[", &format!("\"objects\":[{more}"), 1);
    let nothing = |_: &FileName| None;
    let (new, report) = converted(&source);
    let parts = |name: &FileName| {
        let mut parts = new.parts.iter();
        let part = parts.find(|part| part.file_name().eq_ignore_ascii_case(&name.to_string()));
        part.map(|part| part.content.clone())
    };
    for frames in [1, 4, 16] {
        let old = play(&Kovaaks, source.as_bytes(), &nothing, Some(frames));
        let (old, _) = strays(&old, false);
        let new = play(&Aimbeast, &new.content, &parts, Some(frames));
        let may = may_miss(&new, frames);
        let (new, _) = strays(&new, false);
        assert!(
            new <= old + may,
            "BLOCKED: a bot is {new:.0} cm beside its line instead of {old:.0} at {} frames per second.\nFIX: its flight and its movement to the side must turn around together (`shorter` in core/trainers/aimbeast/src/flight/write.rs).\n{report}",
            60 * frames
        );
    }
}

/// Returns the longest time for which a target is away before it comes back.
fn longest_wait(scene: &Scene) -> f64 {
    let waits = scene.tracks.iter().flat_map(|track| {
        let there = track.as_chunks::<6>().0;
        let lives = there.chunk_by(|one, other| (one[0] < 0.0) == (other[0] < 0.0));
        let ended = lives.clone().count().saturating_sub(1);
        let away = lives.take(ended).filter(|life| life[0][0] < 0.0);
        away.map(<[[f32; 6]]>::len)
    });
    waits.max().unwrap_or_default() as f64 / scene.rate
}

/// A target that was shot comes back at once, although the spawn points are close together and some targets fly straight up or down. Aimbeast leaves the body of
/// such a one at its spawn point. Until 30 December 2026, that kept others away until it was shot too.
#[test]
fn targets_come_back_beside_bodies_that_stay() {
    let ways = [[0, 0, 1], [0, 0, -1], [0, 1, 0], [0, -1, 0]];
    let objects = ways.iter().enumerate().map(|(number, [_, y, z])| {
        let place = [1500, 30 * y, 5000 + 30 * z];
        let goal = [1500, 4000 * y, 5000 + 4000 * z];
        let [place, goal] = [place, goal].map(|[x, y, z]| format!("{x}.0, {y}.0, {z}.0"));
        format!(
            r#"{{"location":"{place}","name":"SpawnPoint","properties":[{{"name":"TeamMask","value":2}},{{"name":"Path","value":"w{number}"}}],"rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0","type":"gameObject"}},{{"location":"{goal}","name":"Waypoint","properties":[{{"name":"Name","value":"w{number}"}}],"rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0","type":"gameObject"}}"#
        )
    });
    let objects: Vec<_> = objects.collect();
    let source = scenario();
    let start = source.find("{\"location\":\"1500.0").expect("it has a bot");
    let end = source.find("],\"version\"").expect("the map ends");
    let source = format!(
        "{}{}{}",
        &source[..start],
        objects.join(","),
        &source[end..]
    )
    .replace("AddedBots=Ball.bot", "AddedBots=Ball.bot;Ball.bot;Ball.bot")
    .replace("BotTeams=2", "BotTeams=2;2;2")
    .replace("BotMaxLives=0", "BotMaxLives=0;0;0")
    .replace("InvincibleBots=true", "InvincibleBots=false")
    .replace(
        "MaxHealth=50",
        "MaxHealth=50\nMinRespawnDelay=0\nMaxRespawnDelay=0",
    );
    let nothing = |_: &FileName| None;
    let (new, report) = converted(&source);
    let parts = |name: &FileName| {
        let mut parts = new.parts.iter();
        let part = parts.find(|part| part.file_name().eq_ignore_ascii_case(&name.to_string()));
        part.map(|part| part.content.clone())
    };
    let life = 1.0;
    let watch = |game: &dyn Trainer, file: &[u8], find: FindFile| {
        let wish = Wish {
            time: RUN,
            life: Some(life),
            seed: 100,
            frames: None,
            is_plain: true,
            is_uneven: false,
        };
        let scene = finish(game.play(file, "File", find, Show::Watch(wish)));
        longest_wait(&scene.expect("it is played").expect("the scenario is valid"))
    };
    let old = watch(&Kovaaks, source.as_bytes(), &nothing);
    let new = watch(&Aimbeast, &new.content, &parts);
    assert!(old < life, "{old}");
    assert!(
        new < life,
        "BLOCKED: a target is away for {new:.2} s, so it waits until another one is shot. In the source, it is {old:.2} s.\nFIX: bodies that stay behind must not block spawn points (core/trainers/aimbeast/src/spawn/points.rs).\n{report}"
    );
}

/// Returns the heights at which a bot turns around, and the first one of its path, with the moment of each. It may rest there for a while, and the middle of that counts.
fn turns(scene: &Scene) -> Vec<[f64; 2]> {
    let there = scene.tracks[0].as_chunks::<6>().0.iter();
    let heights: Vec<_> = there
        .filter(|it| it[0] >= 0.0)
        .map(|it| f64::from(it[3]))
        .collect();
    let ways = heights.windows(2).enumerate();
    let ways = ways.map(|(index, it)| (index + 1, it[1] - it[0]));
    let ways: Vec<_> = ways.filter(|(_, way)| *way != 0.0).collect();
    let ends = ways.windows(2).filter(|it| it[0].1 * it[1].1 < 0.0);
    let start = [0.0, heights[0]];
    let ends = ends.map(|it| {
        let [gets_there, leaves] = [it[0].0, it[1].0 - 1];
        [
            f64::midpoint(gets_there as f64, leaves as f64) / scene.rate,
            heights[gets_there],
        ]
    });
    [start].into_iter().chain(ends).collect()
}

/// Returns how far a bot has got to its left and up where it first turns around up or down.
fn first_way(scene: &Scene) -> [f64; 2] {
    let there = scene.tracks[0].as_chunks::<6>().0.iter();
    let places: Vec<_> = there.filter(|it| it[0] >= 0.0).collect();
    let time = turns(scene)[1][0];
    let end = places[(time * scene.rate).round() as usize];
    [2, 3].map(|axis| f64::from(end[axis] - places[0][axis]))
}

/// Returns a scenario like "VAI 1": a fast ball between two waypoints, almost straight above each other, that begins between them. It flies farther between two looks at its waypoint (0x14102a330, each 0.1 s) than it is wide.
fn steep() -> String {
    let source = scenario().replace("a,b,c,d", "b,d");
    let places = [
        ("1500.0, 0.0, 600.0", "1500.0, 0.0, 1800.0"),
        ("1500.0, 500.0, 1100.0", "1500.0, 300.0, 3200.0"),
        ("1500.0, -300.0, 250.0", "1500.0, -300.0, 300.0"),
        ("MaxSpeed=900", "MaxSpeed=1800"),
        ("TerminalVelocity=900", "TerminalVelocity=0"),
        (
            "MainBBRadius=40\nMainBBHeight=80",
            "MainBBRadius=30\nMainBBHeight=60",
        ),
    ];
    places.iter().fold(source, |source, (old, new)| {
        assert!(source.contains(old), "{old}");
        source.replace(old, new)
    })
}

/// A bot whose path goes to and fro between two waypoints begins at its spawn point and first flies to the first waypoint, and turns around where and when it does in the source. Until 30 December 2026, a bot with the only
/// path of a scenario always began at its lower waypoint. One that speeds up slowly needs less than half the time of a whole way to get from the middle to an end, because it begins from rest.
#[test]
fn single_paths_begin_at_their_spawn_point() {
    let source = steep();
    let down = source.replace("\"value\":\"b,d\"", "\"value\":\"d,b\"");
    assert_ne!(source, down);
    for (source, way) in [(source, 1.0), (down, -1.0)] {
        begins_at_its_spawn_point(&source, way);
        let slow = source.replace("Acceleration=100000", "Acceleration=3000");
        assert_ne!(source, slow);
        begins_at_its_spawn_point(&slow, way);
    }
}

/// Checks where a bot between two waypoints begins and turns around, if its first way leads up or down.
fn begins_at_its_spawn_point(source: &str, way: f64) {
    let nothing = |_: &FileName| None;
    let (new, report) = converted(source);
    let parts = |name: &FileName| {
        let mut parts = new.parts.iter();
        let part = parts.find(|part| part.file_name().eq_ignore_ascii_case(&name.to_string()));
        part.map(|part| part.content.clone())
    };
    let run = |game: &dyn Trainer, file: &[u8], find: FindFile| {
        let wish = Wish {
            time: RUN,
            life: None,
            seed: 100,
            frames: None,
            is_plain: true,
            is_uneven: false,
        };
        let scene = finish(game.play(file, "File", find, Show::Watch(wish)));
        scene.expect("it is played").expect("the scenario is valid")
    };
    let [old, new] = [
        run(&Kovaaks, source.as_bytes(), &nothing),
        run(&Aimbeast, &new.content, &parts),
    ];
    let (straight, _) = strays(&new, false);
    let picture = 1.0 / new.rate;
    let first = [&old, &new].map(first_way);
    let [old, new] = [old, new].map(|scene| turns(&scene));
    assert!(old.len() > 4, "{old:?}");
    let looks = 0.1;
    for (old, new) in old.windows(2).zip(new.windows(2)).skip(1) {
        let [ways, times] = [1, 0].map(|part| {
            let [old, new] = [old, new].map(|ends| (ends[1][part] - ends[0][part]).abs());
            (old - new).abs()
        });
        assert!(
            times <= looks && ways <= 1800.0 * looks,
            "BLOCKED: a way lasts {times:.2} s longer or is {ways:.0} cm longer than in the source.\nFIX: straight paths belong to core/trainers/kovaaks/src/path/several.rs, also those of a single spawn point.\n{report}"
        );
    }
    let late = PHYSICS.clock.frame / 4.0;
    let may = 1800.0 * ((new.len() as f64 + 2.0) * late + picture);
    assert!(
        straight <= may,
        "BLOCKED: a bot is {straight:.0} cm beside its line, and it may be {may:.0}.\nFIX: its flight and its movement to the side must turn around together.\n{report}"
    );
    let [old, new] = first;
    let is_near = |axis: usize| (old[axis] - new[axis]).abs() <= 1800.0 * looks;
    assert!(
        old[1] * way > 0.0 && is_near(0) && is_near(1),
        "BLOCKED: the first way leads {new:.0?} cm to the side and up instead of {old:.0?}.\nFIX: a bot begins at its spawn point, and turns to the side of its first waypoint (`mirrored` in core/trainers/aimbeast/src/write/movement.rs).\n{report}"
    );
}

/// KovaaKs only looks at the waypoint of a bot each 0.1 s, and the frames of a real computer are uneven. So a fast bot does not always turn around at the same place, and now and then it flies past its waypoint. That is what a player sees, and so does
/// somebody who watches here, the same with each seed. The runs of the converter have even frames, so that a conversion does not depend on chance.
#[test]
fn fast_bots_turn_around_elsewhere_now_and_then() {
    let source = steep();
    let nothing = |_: &FileName| None;
    let run = |seed: u64, is_uneven: bool| {
        let wish = Wish {
            time: 60.0,
            life: None,
            seed,
            frames: None,
            is_plain: true,
            is_uneven,
        };
        let scene = finish(Kovaaks.play(source.as_bytes(), "File", &nothing, Show::Watch(wish)));
        turns(&scene.expect("it is played").expect("the scenario is valid"))
    };
    let spread = |turns: &[[f64; 2]]| {
        let tops = turns
            .iter()
            .skip(1)
            .map(|turn| turn[1])
            .filter(|z| *z > 1800.0);
        let top = tops.clone().fold(f64::NEG_INFINITY, f64::max);
        top - tops.fold(f64::INFINITY, f64::min)
    };
    let own = (1..=5).map(|seed| spread(&run(seed, true)));
    let widest = own.fold(0.0, f64::max);
    let even = spread(&run(1, false)[2..]);
    assert!(
        widest > even,
        "BLOCKED: the bot always turns around at the same place ({widest:.0} cm apart).\nFIX: runs that somebody watches need uneven frames (`run_unevenly` in core/simulation/src/arena.rs)."
    );
    assert_eq!(run(3, true), run(3, true));
    assert_eq!(run(1, false), run(2, false));
}

/// Returns a scenario whose ball flies between two waypoints as in "VAI 1", up or down first.
fn steep_ways() -> [String; 2] {
    let up = steep();
    let down = up.replace("\"value\":\"b,d\"", "\"value\":\"d,b\"");
    assert_ne!(up, down);
    [up, down]
}

/// A bot that goes to and fro and that nobody can kill has a single movement: after its first way, on which the source gets to its line, it never leaves that by more than a walker moves up and down on its block. So its turns are no curves and its line does not wander, at any frame rate. The
/// sides and the flight of a bot would turn around up to 19 ms after each other (docs/porting-followup.md, C-051). Until 30 December 2026, that was a curve of 15 to 45 cm.
#[test]
fn bots_glide_along_lines() {
    for source in steep_ways() {
        let (new, report) = converted(&source);
        let parts = |name: &FileName| {
            let mut parts = new.parts.iter();
            let part = parts.find(|part| part.file_name().eq_ignore_ascii_case(&name.to_string()));
            part.map(|part| part.content.clone())
        };
        let [least, _, most] = PHYSICS.ground.heights;
        for frames in [1, 2, 4, 16] {
            let scene = play(&Aimbeast, &new.content, &parts, Some(frames));
            let (beside, count) = strays(&scene, true);
            assert!(
                beside <= most - least && count > 4,
                "BLOCKED: a bot is {beside:.1} cm beside its line after {count} turns at {} frames per second.\nFIX: it has to stand on a block that glides (core/trainers/aimbeast/src/path/shuttles.rs), because two movements never turn around together.\n{report}",
                60 * frames
            );
        }
    }
}

/// The blocks do not wait for a bot that comes back, so a bot that somebody can kill keeps its own movement.
#[test]
fn bots_that_die_do_not_glide() {
    let glides = |source: &str| {
        converted(source)
            .1
            .to_string()
            .contains("blocks that glide")
    };
    let [up, _] = steep_ways();
    let mortal = up.replace("InvincibleBots=true", "InvincibleBots=false");
    assert_eq!([up, mortal].map(|source| glides(&source)), [true, false]);
}

/// How many frames of the game the sides of a bot need at most from their new direction to its movement: its controller takes that at the begin of the next frame, then it asks for a goal, and then it walks there (docs/app.md).
const LATE: f64 = 3.0;

/// A bot that somebody can kill has no block, but the event of its new side also turns its flight around. So its line is never farther beside than it gets in the frames that its sides need, and it does not wander. Until
/// 30 December 2026, both turned around by times of their own, up to 1.6 m beside at 60 frames per second.
#[test]
fn bots_that_die_turn_around_at_once() {
    for source in steep_ways() {
        let mortal = source.replace("InvincibleBots=true", "InvincibleBots=false");
        let (new, report) = converted(&mortal);
        let parts = |name: &FileName| {
            let mut parts = new.parts.iter();
            let part = parts.find(|part| part.file_name().eq_ignore_ascii_case(&name.to_string()));
            part.map(|part| part.content.clone())
        };
        for frames in [1, 2, 4, 16] {
            let scene = play(&Aimbeast, &new.content, &parts, Some(frames));
            let (beside, count) = strays(&scene, true);
            let most = LATE * SPEED * PHYSICS.clock.frame / f64::from(frames);
            assert!(
                beside <= most && count > 4,
                "BLOCKED: a bot is {beside:.1} cm beside its line after {count} turns at {} frames per second, not {most:.1}.\nFIX: one part of its movement has to lead the other one (core/trainers/aimbeast/src/wall/slopes.rs).\n{report}",
                60 * frames
            );
        }
    }
}
