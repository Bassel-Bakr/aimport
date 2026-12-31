//! Tests of the order in which everything lives in a frame, and of whom bots follow, against what the code of the game gives by hand
//! (docs/porting-followup.md, C-107 and C-108).
//!
//! Each character here has one weapon and the four abilities that all have at least. So the player has the places 0 to 8 as the level opens: what holds
//! his abilities, the sky, what holds his weapons, his controller, his weapon and his abilities. Each bot takes 17: its controller with two parts, its body
//! with six, its weapon, what holds that, its abilities, and what holds these. The controllers of the bots of free play have the places 9, 26, 43 and so on.

mod beats;
mod clicks;
mod heads;

use super::*;
use crate::Kovaaks;
use crate::common::times::hidden;
use crate::file::kinds::BOT;
use crate::file::recordings::Step as Moment;
use crate::spawn::respawns;
use contracts::scenario::map::{Area, Effect, Harm, Zone};
use contracts::trainer::Trainer;
use geometry::maths::Maths;
use geometry::space::{Point, Rotation};
use simulation::arena::places::Place;
use simulation::arena::recorders::Step;
use simulation::arena::{Arena, Stage};
use simulation::session::finish;
use simulation::zones::figure::hands::{Grips, Wish};
use simulation::zones::pilot::{Route, Stop};

/// The number of the player.
const PLAYER: usize = 0;

/// What a run is about.
#[derive(Default)]
struct Case {
    /// How many bots it has.
    bots: usize,
    /// How many zones hurt.
    zones: usize,
    /// Whether the player has a place.
    has_place: bool,
    /// More settings of the bot, its movement and its character, and more sections.
    more: [&'static str; 3],
    /// Its recordings.
    recordings: Vec<Recording>,
}

/// Returns a zone that hurts.
fn zone() -> Zone {
    Zone {
        position: Point::default(),
        rotation: Rotation::default(),
        size: Point::new(1.0, 1.0, 1.0),
        effect: Effect::Hurt(Harm {
            damage: 1.0,
            pause: 1.0,
            spares_player: false,
        }),
    }
}

/// Returns a point where everybody can appear.
fn place(position: Point) -> Place {
    Place {
        area: Area {
            position,
            rotation: Rotation::default(),
            turn: Rotation::default(),
            size: Point::default(),
            spread: Point::default(),
            step: Point::default(),
            weight: 1.0,
        },
        is_volume: false,
        view: [0.0; 3],
        teams: u8::MAX,
        names: None,
        weight: 1.0,
    }
}

impl Case {
    /// Returns its scenario.
    fn text(&self) -> String {
        let list = |entry: &str| vec![entry; self.bots].join(";");
        let [bots, teams, lives] = ["A.bot", "2", "0"].map(list);
        let [bot, dodge, more] = self.more;
        format!(
            "IsChallenge=true\nTimelimit=60\nPlayerProfile=Me\nPlayerTeam=1\nAddedBots={bots}\nBotTeams={teams}\nBotMaxLives={lives}\n\
             [Bot Profile]\nName=A\nCharacterProfile=Me\nDodgeProfileNames=D\nDodgeProfileWeights=1\n{bot}\n\
             [Dodge Profile]\nName=D\n{dodge}\n\
             [Character Profile]\nName=Me\nMaxHealth=100\nMaxSpeed=500\nMainBBRadius=30\nMainBBHeight=200\nWeaponProfileNames=Gun\n{more}"
        )
    }

    /// Begins its run and looks at that.
    fn run<T>(self, look: impl FnOnce(&mut Arena) -> T) -> T {
        let places = vec![place(Point::default()); usize::from(self.has_place)];
        run(
            &self.text(),
            (&self.recordings, &vec![zone(); self.zones], &places),
            1,
            look,
        )
    }
}

/// Begins the run of a scenario with some recordings, zones and places, in which all chance comes from a seed, and looks at that.
fn run<T>(
    text: &str,
    ground: (&[Recording], &[Zone], &[Place]),
    seed: u64,
    look: impl FnOnce(&mut Arena) -> T,
) -> T {
    run_along(text, ground, &Route::default(), seed, look)
}

/// Does the same with a path that all of its places have.
fn run_along<T>(
    text: &str,
    (recordings, zones, places): (&[Recording], &[Zone], &[Place]),
    route: &Route,
    seed: u64,
    look: impl FnOnce(&mut Arena) -> T,
) -> T {
    let document = &plain::plain(&Document::loaded(text).expect("the scenario is valid"));
    let top = header::plain(&document.top);
    let ground = Ground::new(&map::read_collapsed(&document.map, ""), 1.0);
    let profiles = Profiles::new(&document.sections);
    let crew = Crew::read(&top, &profiles, recordings);
    let slots = ground.slots(&crew, &profiles);
    let stage = Stage {
        zones,
        places,
        routes: vec![route.clone(); places.len()].into(),
        ..ground.stage(&crew, &slots)
    };
    look(&mut Arena::new(stage, seed))
}

/// Returns a scenario with the bots of a list, out of a bot `A` with the character `X` and a bot `B` with the character `Y`. Nobody moves by himself. All
/// bots have some settings in common, both characters too, and each of these has its own ones.
fn cast(list: &str, bots: &str, characters: &str, [x, y]: [&str; 2]) -> String {
    let count = list.split(';').count();
    let [teams, lives] = ["2", "0"].map(|entry| vec![entry; count].join(";"));
    let bot = |name, body| {
        format!(
            "[Bot Profile]\nName={name}\nCharacterProfile={body}\nDodgeProfileNames=D\nDodgeProfileWeights=1\n{bots}\n"
        )
    };
    let character = |name, more| {
        format!(
            "[Character Profile]\nName={name}\nMaxHealth=100\nMaxSpeed=0\nMainBBRadius=30\nMainBBHeight=200\n{characters}\n{more}\n"
        )
    };
    let bots = [
        bot("A", "X"),
        bot("B", "Y"),
        character("X", x),
        character("Y", y),
    ]
    .concat();
    format!(
        "IsChallenge=true\nTimelimit=60\nPlayerProfile=X\nPlayerTeam=1\nAddedBots={list}\nBotTeams={teams}\nBotMaxLives={lives}\n\
         [Dodge Profile]\nName=D\n{bots}"
    )
}

/// Returns when a character dies or comes back in a run without any keys, in seconds and in turn. It has no health before its first life.
fn turns(arena: &mut Arena, seconds: f64) -> Vec<Vec<f64>> {
    let mut was_alive = vec![false; arena.all.len()];
    let mut turns = vec![Vec::new(); arena.all.len()];
    while arena.now < seconds {
        arena.frame(&Wish::default());
        for (index, being) in arena.all.iter().enumerate() {
            if being.health.is_alive()
                != std::mem::replace(&mut was_alive[index], being.health.is_alive())
            {
                turns[index].push(arena.now);
            }
        }
    }
    turns
}

/// Returns what lives in the first part of the last frame, in its order.
fn steps(arena: &Arena) -> Vec<Step> {
    (0..)
        .map_while(|at| arena.recorders.first(at))
        .map(|(step, _)| step)
        .collect()
}

/// Returns the steps of a character in this order.
fn steps_of(arena: &Arena, index: usize) -> Vec<Step> {
    steps(arena)
        .into_iter()
        .filter(|step| step.index() == Some(index))
        .collect()
}

/// Returns the characters in the order in which they move.
fn movers(arena: &Arena) -> Vec<usize> {
    (0..).map_while(|at| arena.recorders.after(at)).collect()
}

/// The keys of the player for his abilities come first, then what holds his weapons, his controller, his weapon and his abilities. An ability with a weapon
/// of its own lives right before that (0x141053c10, 0x14107e2b0 and 0x141040b40).
#[test]
fn players_live_in_the_order_of_the_level() {
    let more = "AbilityProfileNames=Shoot.abilwep\n[Weapon Profile]\nName=Gun\n[Weapon Ability Profile]\nName=Shoot\nWeaponProfile=Gun\n";
    let case = Case {
        bots: 1,
        more: ["", "", more],
        ..Case::default()
    };
    case.run(|arena| {
        arena.frame(&Wish::default());
        let [first, .., last] = [0, 1, 2, 3].map(|skill| Step::Skill([PLAYER, skill]));
        let expected = [
            Step::Kit(PLAYER),
            Step::Rack(PLAYER),
            Step::Mind(PLAYER),
            Step::Weapon([PLAYER, 0]),
            first,
            Step::Gun([PLAYER, 0]),
            Step::Skill([PLAYER, 1]),
            Step::Skill([PLAYER, 2]),
            last,
        ];
        assert_eq!(steps_of(arena, PLAYER), expected);
    });
}

/// A jump pad in which the player appears throws him as the run begins, and nothing of an earlier life takes that speed away again. The time of the way up to its
/// target gives the speed on the level (`SpawnableJumpPad`, offsets 865 to 1254), and a fall keeps that (0x14106bb50 and 0x141064600).
#[test]
fn a_pad_throws_the_player_as_the_run_begins() {
    let case = Case {
        more: ["", "", "Gravity=0.1\n[Weapon Profile]\nName=Gun\n"],
        ..Case::default()
    };
    let target = Point::new(3000.0, 400.0, 600.0);
    let pad = Zone {
        size: Point::new(300.0, 300.0, 300.0),
        effect: Effect::Throw(target),
        ..zone()
    };
    let start = place(Point::default());
    run(&case.text(), (&[], &[pad], &[start]), 1, |arena| {
        let from = arena.all[PLAYER].figure.middle();
        arena.frame(&Wish::default());
        let thrown = arena.all[PLAYER].figure.speed();
        let gravity = arena.all[PLAYER].figure.gravity();
        let time = (2.0 * gravity * (target.z - from.z)).sqrt() / gravity;
        let wanted = [target.x - from.x, target.y - from.y].map(|way| way / time);
        assert!((thrown.x - wanted[0]).abs() < 0.01 && (thrown.y - wanted[1]).abs() < 0.01);
        for _ in 0..120 {
            arena.frame(&Wish::default());
        }
        let later = arena.all[PLAYER].figure.speed();
        assert_eq!([later.x, later.y], [thrown.x, thrown.y]);
    });
}

/// The controllers of two bots of free play leave the places 9 and 26. The zones of the new map take these, from the last to the first, and the third one goes
/// to the end, as the bots do after that (0x1410a7cd0, 0x1411df0b0 and 0x14180bdc0).
#[test]
fn zones_take_the_places_of_free_play() {
    let case = Case {
        bots: 2,
        zones: 3,
        more: ["", "", "[Weapon Profile]\nName=Gun\n"],
        ..Case::default()
    };
    case.run(|arena| {
        arena.frame(&Wish::default());
        let others = steps(arena)
            .into_iter()
            .filter(|step| step.index() != Some(PLAYER));
        let bot = |index: usize| {
            let skills = [0, 1, 2, 3].map(|skill| Step::Skill([index, skill]));
            [
                &[
                    Step::Mind(index),
                    Step::Weapon([index, 0]),
                    Step::Rack(index),
                ][..],
                &skills,
                &[Step::Kit(index)],
            ]
            .concat()
        };
        let zones = [1, 0, 2].map(Step::Object);
        assert_eq!(
            others.collect::<Vec<_>>(),
            [&zones[..], &bot(1), &bot(2)].concat()
        );
    });
}

/// With 18 bots, the first one takes 17 free places, from the last to the first, so its steps come in the opposite order. The controller of the second one
/// takes the last of them, which is before all of these. That of the first one lives as early as its model, with the place 13 of the free ones.
#[test]
fn first_bots_can_live_backwards() {
    let case = Case {
        bots: 18,
        more: ["", "", "[Weapon Profile]\nName=Gun\n"],
        ..Case::default()
    };
    case.run(|arena| {
        arena.frame(&Wish::default());
        let skills = [3, 2, 1, 0].map(|skill| Step::Skill([1, skill]));
        let expected = [
            &[Step::Kit(1)][..],
            &skills,
            &[Step::Rack(1), Step::Weapon([1, 0]), Step::Mind(1)],
        ]
        .concat();
        assert_eq!(steps_of(arena, 1), expected);
        assert_eq!(movers(arena)[..4], [PLAYER, 2, 1, 3]);
    });
}

/// The bots of free play leave with the timers of the first frame. The last places of the last one are free on top then: that of its part for ways, that of its
/// body, and those of its last parts, which are the fourth and the third one that hang on the body. Counted from its controller, these are 1, 3, 9 and 8. The
/// recorders of four bots take them, and each brings its movement and its controller along. The first bot lives before all of them anyway, because its body
/// has the place 9 (0x14304bf40 and 0x141047600).
#[test]
fn recorders_bring_their_bots_along() {
    let case = Case {
        bots: 4,
        more: ["", "", "[Weapon Profile]\nName=Gun\n"],
        ..Case::default()
    };
    case.run(|arena| {
        arena.frame(&Wish::default());
        assert_eq!(movers(arena), [PLAYER, 1, 2, 3, 4]);
        for index in 1..=4 {
            arena.recorders.list(index).soon(0);
        }
        arena.frame(&Wish::default());
        assert_eq!(movers(arena), [PLAYER, 1, 2, 4, 3]);
    });
}

/// The recording of a bot's first habit begins while the bot is made, so its recorder has its step before the first frame, and lives in that like all others
/// whose step is on (0x141032c70 and 0x141037730).
#[test]
fn first_habits_begin_their_recordings_at_once() {
    let moment = |time| Moment {
        time,
        ..Moment::default()
    };
    let case = Case {
        bots: 2,
        more: [
            "",
            "PlaybackProfile=Way\nPlaybackOptions.OverrideMovement=true",
            "[Weapon Profile]\nName=Gun\n",
        ],
        recordings: vec![Recording {
            name: "Way".to_owned(),
            steps: vec![moment(0.0), moment(10.0)],
        }],
        ..Case::default()
    };
    case.run(|arena| {
        assert_eq!(
            [PLAYER, 1, 2].map(|index| arena.recorders.is_on(index)),
            [false, true, true]
        );
        arena.frame(&Wish::default());
        assert_eq!(
            [0, 1, 2].map(|at| arena.recorders.turn(at)),
            [Some((1, true)), Some((2, true)), None]
        );
    });
}

/// A weapon that goes on shooting while the player holds the trigger lives after his controller, so each shot goes where he looks in that frame (0x141139a20 and
/// 0x14108dc20).
#[test]
fn shots_follow_the_view_of_their_frame() {
    let gun = "[Weapon Profile]\nName=Gun\nType=Projectile\nTimeBetweenShots=0.05\nMagazineMax=1000\nGravityScale=0\n\
               MuzzleVelocityMin=X=1000.000 Y=0.000 Z=0.000\nMuzzleVelocityMax=X=1000.000 Y=0.000 Z=0.000\n\
               SpreadSSH=0,0,0,0\nSpreadMSH=0,0,0,0\nSpreadSSA=0,0,0,0\nSpreadMSA=0,0,0,0\n";
    let case = Case {
        bots: 1,
        has_place: true,
        more: ["", "", gun],
        ..Case::default()
    };
    case.run(|arena| {
        let mut last: Option<(f64, Point)> = None;
        let mut count = 0;
        for frame in 0..200 {
            let yaw = f64::from(frame) * 0.5;
            let before = arena.darts.len();
            let flown = last.take().zip(arena.darts.last().map(|dart| dart.place));
            let wish = Wish {
                view: [yaw, 0.0],
                grips: Grips {
                    shoots: true,
                    ..Grips::default()
                },
                ..Wish::default()
            };
            arena.frame(&wish);
            if let Some(((yaw, _), from)) = flown {
                let way = arena.darts[before - 1].place - from;
                let own = way.y.arctangent_over(way.x).to_degrees();
                assert!((own - yaw).abs() < 1e-3, "{own} {yaw}");
                count += 1;
            }
            last = (arena.darts.len() > before).then(|| (yaw, arena.darts[before].place));
        }
        assert!(count > 2, "{count}");
    });
}

/// Nobody appears within `BlockedSpawnRadius` of anybody else, also not near the player, as long as another place is free. The game takes all characters alike
/// (0x141068ac0). The places are in four pairs, each far away from the others, and the four characters get a pair each. Without that radius, only 1.5 radii of
/// the body count, so some share a pair.
#[test]
fn characters_appear_apart() {
    let pairs = [0.0, 1.0, 2.0, 3.0].map(|pair| [pair * 2000.0, pair * 2000.0 + 100.0]);
    let places: Vec<_> = pairs
        .concat()
        .into_iter()
        .map(|x| place(Point::new(x, 0.0, 0.0)))
        .collect();
    for (radius, expected) in [
        ("BlockedSpawnRadius=600", true),
        ("BlockedSpawnRadius=0", false),
    ] {
        let text = cast("A.bot;A.bot;A.bot", "", radius, ["", ""]);
        let mut are_apart = (0..20).map(|seed| {
            run(&text, (&[], &[], &places), seed, |arena| {
                (0..12).for_each(|_| arena.frame(&Wish::default()));
                let mut pairs: Vec<_> = arena
                    .all
                    .iter()
                    .map(|being| (being.figure.middle().x / 2000.0) as i32)
                    .collect();
                pairs.sort_unstable();
                pairs == [0, 1, 2, 3]
            })
        });
        assert_eq!(are_apart.all(|is_apart| is_apart), expected, "{radius}");
    }
}

/// At its highest speed, a bot whose `BlockedMovementPercent` is 1 often counts as slow, because the game rounds, so it turns around long before
/// its own time. With a bit less than 1, it never does (0x1410390f0).
#[test]
fn rounding_turns_bots_around() {
    let body = "IsFlyer=true\nFlightObeysPitch=true\nGravity=0\nAcceleration=100000\nMaxSpeed=500";
    let places = [0.0, 300.0].map(|x| place(Point::new(x, 700.0, 0.0)));
    let turns = ["1", "0.99"].map(|part| {
        let dodge = format!(
            "ToggleLeftRight=true\nToggleForwardBack=false\nMinLRTimeChange=100\nMaxLRTimeChange=100\nMinTargetDistance=100000\nMaxTargetDistance=200000\n\
             BlockedMovementPercent={part}\nBlockedMovementReactionMin=0.1\nBlockedMovementReactionMax=0.1"
        );
        let text = cast("B.bot", "", "", ["", body]);
        let text = text.replace("Name=D\n", &format!("Name=D\n{dodge}\n"));
        run(&text, (&[], &[], &places), 1, |arena| {
            let mut sides = Vec::new();
            while arena.now < 6.0 {
                arena.frame(&Wish::default());
                if arena.now > 1.0 {
                    let [player, bot] = [0, 1].map(|number| &arena.all[number].figure);
                    let (way, speed) = (bot.middle() - player.middle(), bot.speed());
                    sides.push(way.x * speed.y > way.y * speed.x);
                }
            }
            sides.windows(2).filter(|pair| pair[0] != pair[1]).count()
        })
    });
    let [rounded, exact] = turns;
    assert!(rounded >= 4 && exact == 0, "{turns:?}");
}

/// Each entry of the list has its own bot, which comes back as the same one (0x1411df3c0 and 0x141032360). All of them fall below the map here and die.
#[test]
fn entries_keep_their_bots() {
    let text = cast(
        "A.bot;B.bot;A.bot",
        "",
        "MinRespawnDelay=0.1\nMaxRespawnDelay=0.1",
        ["", ""],
    );
    let places = [0.0, 1000.0, 2000.0, 3000.0].map(|x| place(Point::new(x, 0.0, 0.0)));
    run(&text, (&[], &[], &places), 1, |arena| {
        let names = |arena: &Arena| {
            arena
                .all
                .iter()
                .map(|being| being.member.name.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(arena), ["X", "X", "Y", "X"]);
        let turns = turns(arena, 4.0);
        assert!(turns[1..].iter().all(|turns| turns.len() > 2), "{turns:?}");
        assert_eq!(names(arena), ["X", "X", "Y", "X"]);
    });
}

/// Dead bots of a group wait until the last one of it is dead, and then come back after the delay of that one, whatever their own is (0x141064120). Without a
/// group, each only waits for itself (0x141073330). The first bot falls from the ground and the second one from far above it, so that dies later. A timer
/// runs in the first frame that ends after its time, so one frame and its rounding are left out of account.
#[test]
fn groups_come_back_together() {
    let delays = [
        "MinRespawnDelay=1\nMaxRespawnDelay=1",
        "MinRespawnDelay=2\nMaxRespawnDelay=2",
    ];
    let own = |x, z, name: &str| Place {
        names: Some(vec![name.to_owned()]),
        ..place(Point::new(x, 0.0, z))
    };
    let places = [own(0.0, 0.0, "X"), own(1000.0, 10_000.0, "Y")];
    for group in ["SpawnGroup=1", "SpawnGroup=0"] {
        let text = cast("A.bot;B.bot", group, "", delays);
        run(&text, (&[], &[], &places), 1, |arena| {
            let turns = turns(arena, 12.0);
            let [_, first, last] = &turns[..] else {
                panic!("there are three characters")
            };
            let ([_, dies, back, ..], [_, dies_last, back_last, ..]) = (&first[..], &last[..])
            else {
                panic!("{turns:?}")
            };
            assert!(dies_last - dies > 1.5, "{turns:?}");
            let expected = if group == "SpawnGroup=1" {
                dies_last + 2.0
            } else {
                dies + 1.0
            };
            let beat = 1.5 * crate::KOVAAKS.play.beat;
            assert!(
                (back - expected).abs() < beat && (back_last - dies_last - 2.0).abs() < beat,
                "{group} {turns:?}"
            );
        });
    }
}

/// Somebody can see a bot again after the time that conversions read, which is that until it has its place and that in which it is hidden there. In its first
/// life, it is there at once (0x141064600 and `FPSCharacter` 1849 to 1972). It falls below the map here and dies. A timer and both delays may each take a frame longer.
#[test]
fn bots_are_there_again_after_the_time_that_is_read() {
    let places = [0.0, 1000.0].map(|x| place(Point::new(x, 0.0, 0.0)));
    let firsts = [
        "RespawnAnimationDuration=0.5",
        "RespawnAnimationDuration=0.075",
        "RespawnAnimationDuration=0",
    ]
    .map(|more| {
        let text = cast(
            "A.bot",
            "",
            "MinRespawnDelay=0.2\nMaxRespawnDelay=3",
            [more, ""],
        );
        let document = Document::loaded(&text).expect("the scenario is valid");
        let profiles = Profiles::new(&document.sections);
        let bot = profiles.find(&BOT, "A", &[]).value;
        let body = profiles.character("X");
        let wait = respawns::read(&bot, &body).min + hidden(&body);
        run(&text, (&[], &[], &places), 1, |arena| {
            let is_there =
                |arena: &Arena| arena.all[1].health.is_alive() && !arena.all[1].figure.is_hidden();
            let mut until = |wanted: bool| {
                while is_there(arena) != wanted {
                    arena.frame(&Wish::default());
                    assert!(arena.now < 30.0, "{more}");
                }
                arena.now
            };
            let beat = crate::KOVAAKS.play.beat;
            let first = until(true);
            let dies = until(false);
            let late = until(true) - dies - wait;
            assert!((-0.5 * beat..3.5 * beat).contains(&late), "{more}: {late}");
            first
        })
    });
    assert_eq!(firsts, [firsts[2]; 3]);
}

/// Returns a scenario with a bot `B` for each team of a list, which do not look around because of `NoAiming`. The player is in a team too, and the bots
/// have some settings of their own and of their movement.
fn mates(teams: &str, player: &str, bots: &str, dodge: &str) -> String {
    let count = teams.split(';').count();
    let list = vec!["B.bot"; count].join(";");
    let text = cast(&list, &format!("NoAiming=true\n{bots}"), "", ["", ""]);
    let old = format!("BotTeams={}", vec!["2"; count].join(";"));
    text.replace(&old, &format!("BotTeams={teams}"))
        .replace("PlayerTeam=1", &format!("PlayerTeam={player}"))
        .replace("[Dodge Profile]\n", &format!("[Dodge Profile]\n{dodge}\n"))
}

/// Returns a point at a place along the x axis where only a character with a name can appear.
fn place_of(name: &str, x: f64, z: f64) -> Place {
    Place {
        names: Some(vec![name.to_owned()]),
        ..place(Point::new(x, 0.0, z))
    }
}

/// Returns whom each bot has as its target after some frames.
fn targets(arena: &mut Arena, frames: usize) -> Vec<Option<usize>> {
    (0..frames).for_each(|_| arena.frame(&Wish::default()));
    arena.all[1..].iter().map(|bot| bot.target()).collect()
}

/// Points for up to four characters.
fn points() -> Vec<Place> {
    let points = [0.0, 1000.0, 2000.0, 3000.0].map(|x| place(Point::new(x, 0.0, 0.0)));
    points.to_vec()
}

/// A bot without a target takes somebody of its own team, which can also be the player, if that one can be a target. Team 0 is none, so nobody has mates in it
/// (0x141038ae0). `Untargetable` only holds for bots, because the game asks the controller of a bot for it (0x14106e7d0).
#[test]
fn bots_without_a_target_follow_their_team() {
    for (teams, player, bots, expected) in [
        ("2;2", "1", "", vec![Some(2), Some(1)]),
        ("2;3", "1", "", vec![None, None]),
        ("0;0", "0", "", vec![None, None]),
        ("2", "2", "", vec![Some(PLAYER)]),
        ("2;2", "1", "Untargetable=true", vec![None, None]),
        (
            "2;2",
            "2",
            "Untargetable=true",
            vec![Some(PLAYER), Some(PLAYER)],
        ),
    ] {
        let text = mates(teams, player, bots, "");
        let found = run(&text, (&[], &[], &points()), 1, |arena| targets(arena, 24));
        assert_eq!(found, expected, "{teams} {player} {bots}");
    }
}

/// A mate is only a target as long as the bot sees nobody else. An enemy takes its place at once (0x14102f050), at the latest as the bot looks around for the
/// second time, up to 0.5 s after it has appeared (0x140d3fd20). Nobody has fallen to his death by then.
#[test]
fn enemies_come_before_mates() {
    let text = mates("2;2", "1", "", "").replace("NoAiming=true", "NoAiming=false");
    let found = run(&text, (&[], &[], &points()), 1, |arena| targets(arena, 160));
    assert_eq!(found, [Some(PLAYER); 2]);
}

/// A bot with a waypoint follows nobody, unless its movement ignores the path (+0x610 and +0xd58 in 0x141038ae0). It has the waypoint before it looks for a mate
/// (0x1410367b0 and 0x14102f7a0).
#[test]
fn bots_with_a_path_follow_nobody() {
    let path = Route {
        stops: vec![Stop {
            place: Point::new(0.0, 50_000.0, 0.0),
            wait: [0.0; 2],
        }],
        loops: false,
        is_named: true,
    };
    let both = [Some(2), Some(1)];
    for (logic, route, expected) in [
        ("Ignore", &path, both),
        ("FollowUntilCombat", &path, [None; 2]),
        ("FollowAimAtTarget", &path, [None; 2]),
        ("FollowAimAtWaypoint", &path, [None; 2]),
        ("FollowUntilCombat", &Route::default(), both),
    ] {
        let text = mates("2;2", "1", "", &format!("WaypointLogic={logic}"));
        let found = run_along(&text, (&[], &[], &points()), route, 1, |arena| {
            targets(arena, 24)
        });
        assert_eq!(found, expected, "{logic} {}", route.is_named);
    }
}

/// Each of its mates is as likely as the others, and nobody whom it cannot see yet is one (0x141038ae0). Not all appear in the same frame, so only the draws
/// count here for which all three others were there already. The bound is four standard deviations of so many draws.
#[test]
fn bots_follow_any_of_their_team() {
    let text = mates("2;2;2", "2", "", "");
    let mut counts = [0; 3];
    for seed in 0..80 {
        run(&text, (&[], &[], &points()), seed, |arena| {
            for _ in 0..24 {
                let are_there: Vec<_> = arena
                    .all
                    .iter()
                    .map(|being| being.health.is_alive() && !being.figure.is_hidden())
                    .collect();
                let before = targets(arena, 0);
                for (index, (last, target)) in (1..).zip(before.into_iter().zip(targets(arena, 1)))
                {
                    let others: Vec<_> = (0..4)
                        .filter(|other| *other != index && are_there[*other])
                        .collect();
                    let Some(target) = target.filter(|_| last.is_none()) else {
                        continue;
                    };
                    let place = others.iter().position(|other| *other == target);
                    let place = place.expect("it follows somebody who is there");
                    if others.len() == counts.len() {
                        counts[place] += 1;
                    }
                }
            }
        });
    }
    let draws = f64::from(counts.iter().sum::<i32>());
    let bound = 4.0 * (draws * (1.0 / 3.0) * (2.0 / 3.0)).sqrt();
    let is_fair = |count: &i32| (f64::from(*count) - draws / 3.0).abs() < bound;
    assert!(draws > 100.0 && counts.iter().all(is_fair), "{counts:?}");
}

/// A bot keeps the same distance to a mate as to an enemy: `MaxTargetDistance` and `MinTargetDistance` of its movement, from middle to middle. Farther away, it
/// goes ahead, and nearer, it goes back, but not at these distances themselves. If both are true, it goes back (0x1410391e0 and 0x1429fa730). Without
/// `ToggleForwardBack`, it holds no key in between. Both have no weight here, so that they stay at the same height.
#[test]
fn bots_keep_their_distance_to_mates() {
    for (least, most, away, expected) in [
        (500, 800, 499.0, -1.0),
        (500, 800, 500.0, 0.0),
        (500, 800, 650.0, 0.0),
        (500, 800, 800.0, 0.0),
        (500, 800, 801.0, 1.0),
        (900, 600, 700.0, -1.0),
    ] {
        let dodge =
            format!("ToggleForwardBack=false\nMinTargetDistance={least}\nMaxTargetDistance={most}");
        let places = [
            place_of("X", 0.0, 5000.0),
            place_of("Y", 0.0, 0.0),
            place_of("Y", away, 0.0),
        ];
        let text = mates("2;2", "1", "", &dodge).replace("Name=Y\n", "Name=Y\nGravity=0\n");
        run(&text, (&[], &[], &places), 1, |arena| {
            assert_eq!(targets(arena, 24), [Some(2), Some(1)]);
            let keys = arena.all[1..]
                .iter()
                .map(|bot| bot.figure.mind.held().ways[0]);
            assert_eq!(
                keys.collect::<Vec<_>>(),
                [expected; 2],
                "{least} {most} {away}"
            );
        });
    }
}

/// As the mate dies that a bot follows, the bot has no target for one frame, and then takes another one of its team (0x141038ae0). The first bot falls from the
/// ground and dies, while the two others are still far above it.
#[test]
fn bots_take_another_mate_after_a_frame() {
    let text = cast(
        "A.bot;B.bot;B.bot",
        "NoAiming=true",
        "MinRespawnDelay=1\nMaxRespawnDelay=1",
        ["", ""],
    );
    let places = [
        place_of("X", 0.0, 0.0),
        place_of("X", 5000.0, 0.0),
        place_of("Y", 1000.0, 10_000.0),
        place_of("Y", 2000.0, 10_000.0),
    ];
    let mut count = 0;
    for seed in 0..4 {
        run(&text, (&[], &[], &places), seed, |arena| {
            let before = targets(arena, 24);
            while arena.all[1].health.is_alive() {
                arena.frame(&Wish::default());
            }
            let [first, second] = [0; 2].map(|_| targets(arena, 1));
            for (index, other) in [(2, 3), (3, 2)] {
                let bot = index - 1;
                if before[bot] == Some(1) {
                    assert_eq!([first[bot], second[bot]], [None, Some(other)], "{seed}");
                    count += 1;
                } else {
                    assert_eq!(
                        [before[bot], first[bot], second[bot]],
                        [Some(other); 3],
                        "{seed}"
                    );
                }
            }
        });
    }
    assert!(count > 0);
}

/// Somebody who watches starts at the camera of the game as it is after the first frame: in the eyes or behind them, and turned like the spawn point (C-112).
#[test]
fn pictures_start_at_the_camera_of_the_game() {
    let seat = |more: &'static str, turn: &str| {
        let case = Case {
            more: ["", "", more],
            ..Case::default()
        };
        let text = case.text();
        let map = r#"{"version":"1.0.0","objects":[{"type":"gameObject","name":"SpawnPoint","location":"0.0, 0.0, 1000.0","rotation":"TURN","scale":"1.0, 1.0, 1.0","properties":[{"name":"TeamMask","value":1}]}]}"#.replace("TURN", turn);
        let source = format!("Name=File\nMapScale=1.0\n{text}\n[Map Data]\n{map}");
        let wish = contracts::scene::Wish {
            time: 1.0,
            life: None,
            seed: 1,
            frames: None,
            is_plain: true,
            is_uneven: false,
        };
        let show = Show::Watch(wish);
        let scene = finish(Kovaaks.play(source.as_bytes(), "File", &|_| None, show));
        let scene = scene.expect("nobody plays").expect("it is valid");
        scene.seat.expect("there is a player")
    };
    assert_eq!(seat("", "0.0, 0.0, 0.0").place, [0.0; 3]);
    assert_eq!(seat("", "0.0, 0.0, 0.0").turns, [0.0; 3]);
    let turned = seat("", "0.0, 0.0, 90.0").turns;
    assert!((turned[0] - 90.0).abs() < 0.01, "{turned:?}");
    let behind = seat(
        "ThirdPersonCamera=true\nTPSArmLength=300\nCharacterGravity=0",
        "0.0, 0.0, 0.0",
    );
    assert!((behind.place[0] + 300.0).abs() < 1.0, "{behind:?}");
    assert_eq!((behind.turns, behind.radius), ([0.0; 3], 30.0));
}

/// Targets that somebody shoots after a time live that long for the player, also if their own time goes by faster.
#[test]
fn targets_are_shot_by_the_clock_of_the_player() {
    let lives = |pace: &str| {
        let bots = "[Bot Profile]\nName=Bot\nCharacterProfile=Bot\n";
        let characters = "[Character Profile]\nName=Me\nMaxHealth=100\n[Character Profile]\nName=Bot\nMaxHealth=100\nMaxSpeed=0\nGravity=0\nMinRespawnDelay=0.5\nMaxRespawnDelay=0.5\n";
        let map = r#"{"version":"1.0.0","objects":[{"type":"gameObject","name":"SpawnPoint","location":"0.0, 0.0, 1000.0","rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0","properties":[{"name":"TeamMask","value":1}]},{"type":"gameObject","name":"SpawnPoint","location":"2000.0, 0.0, 1000.0","rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0","properties":[{"name":"TeamMask","value":2}]}]}"#;
        let source = format!(
            "Name=File\nIsChallenge=true\nTimelimit=60\nPlayerProfile=Me\nPlayerTeam=1\nAddedBots=Bot.bot\nBotTeams=2\nBotMaxLives=0\nMapScale=1.0\nTimeDilationBaseMultiplier={pace}\n{bots}{characters}\n[Map Data]\n{map}"
        );
        let wish = contracts::scene::Wish {
            time: 10.0,
            life: Some(1.0),
            seed: 1,
            frames: None,
            is_plain: true,
            is_uneven: false,
        };
        let scene = finish(Kovaaks.play(source.as_bytes(), "File", &|_| None, Show::Watch(wish)));
        let scene = scene.expect("nobody plays").expect("it is valid");
        let track: Vec<_> = scene.tracks[0].chunks(6).map(|it| it[0] >= 0.0).collect();
        let first = track
            .iter()
            .position(|is_there| *is_there)
            .expect("it appears");
        let gone = track[first..].iter().position(|is_there| !is_there);
        gone.expect("somebody shoots it") as f64 - scene.rate
    };
    for pace in ["1.0", "1.3", "0.5"] {
        let late = lives(pace);
        assert!(late.abs() < 1.5, "{late} pictures late with {pace}");
    }
}
