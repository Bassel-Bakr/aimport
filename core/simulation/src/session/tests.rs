//! Tests for runs.

use super::*;
use crate::samples::{customs, map, runner, weapon};
use crate::scene::perform;
use crate::stage::containers::Ease;
use crate::stage::customs::{Armed, Customs, Pull, Rifle, Toss};
use crate::stage::events::{Cue, Event, Feat};
use crate::stage::firearms::{Firearm, Kick, Mode, Recoil, Refill};
use crate::zones::actor::{Height, Manner};
use contracts::run::{Glance, Hit, Key, Later, Moment, Seen, Stroke, Turn};
use contracts::scenario::map::{Effect, Exit, Gate, Map};
use contracts::scenario::profiles::{Player, Range, Swing, Weapon};
use contracts::scenario::{BotKind, Bots, Scenario, Sourced};
use contracts::scene::Show;
use geometry::maths::Maths;
use geometry::solid::Surface;
use geometry::space::{Point, Rotation};
use physics::walls::Turning;
use std::future::ready;
use std::sync::Arc;

/// Returns a scenario with a bot of 100 health that waits for the first hit.
fn scenario() -> Scenario {
    let place: Map = map(&[]);
    let mut bot = runner();
    bot.waits = true;
    bot.character.health = 100.0;
    let mut character = bot.character.clone();
    character.movement.speed = 300.0;
    Scenario {
        time_scale: Sourced::unsourced(1.0),
        geometry: Some(Sourced::unsourced(place)),
        player: Some(Sourced::unsourced(Player {
            character,
            weapons: Vec::new(),
            clear_view: None,
            possession: None,
            above: None,
            rocket: None,
            bite: 0.0,
        })),
        bots: Sourced::unsourced(Bots {
            count: 1,
            kinds: vec![BotKind {
                name: "Bot".to_owned(),
                weight: 1.0,
                places: Vec::new(),
                profile: Some(Sourced::unsourced(bot)),
            }],
            ..Bots::default()
        }),
        ..Scenario::default()
    }
}

/// Plays some turns, and returns the last moment of each.
fn play(turns: &[Turn]) -> Vec<Moment> {
    let scenario = scenario();
    play_by(&rules(&scenario), &scenario, turns)
}

/// Returns a player with 100 health, and the rules of a game whose bots pull the trigger every 0.2 s and always hit for 30 health.
fn duel() -> (Scenario, Customs) {
    let mut scenario = scenario();
    let player = scenario.player.as_mut().expect("there is one");
    player.value.character.health = 100.0;
    player.value.character.invincible = false;
    let mut rules = rules(&scenario);
    rules.bots[0].rifle = Some(Rifle {
        muzzle: [0.0; 2],
        interval: 0.2,
        pull: Pull::Volley(1),
        burst: (0, 0.0),
        ammo: 10.0,
        reload: None,
        refill: 0.0,
        accuracy: 1.0,
        crit: 0.0,
        damage: [30.0; 2],
        knockback: [300.0; 2],
        slowdown: None,
        punch: [0.0; 2],
        shakes: 0.0,
        toss: None,
    });
    (scenario, rules)
}

/// Bots shoot at each interval since they appear but not at that moment, and whom they hit loses health, is pushed away from them and dies (`Reset Shooting` 103926,
/// 326 and 1415 in `AB_M_BOT`).
#[test]
fn bots_shoot_at_the_player() {
    let (scenario, rules) = duel();
    let turns = [0.1, 0.3, 0.5, 0.7, 0.9].map(|until| turn(until, None));
    let moments = play_by(&rules, &scenario, &turns);
    let health = moments.iter().map(|moment| (moment.health * 10.0).round());
    assert_eq!(
        health.collect::<Vec<_>>(),
        [10.0, 10.0, 7.0, 4.0, 1.0, 10.0]
    );
    assert_eq!(
        moments
            .iter()
            .map(|moment| moment.deaths)
            .collect::<Vec<_>>(),
        [0, 0, 0, 0, 0, 1]
    );
    let along = |index: usize| moments[index].eyes.expect("there is a player")[0];
    assert!(along(2) > along(1), "{} {}", along(1), along(2));
}

/// The first shot of a burst that begins with the life of a bot counts, but does not come (80 to 340 in `AB_M_BOT`).
#[test]
fn bursts_lose_their_first_shot_in_the_moment_of_a_spawn() {
    let (scenario, mut rules) = duel();
    let rifle = rules.bots[0].rifle.as_mut().expect("it has one");
    (rifle.interval, rifle.pull) = (0.5, Pull::Burst);
    (rifle.burst, rifle.damage) = ((3, 0.02), [10.0; 2]);
    let turns = [0.4, 0.9].map(|until| turn(until, None));
    let moments = play_by(&rules, &scenario, &turns);
    let health = moments.iter().map(|moment| (moment.health * 10.0).round());
    assert_eq!(health.collect::<Vec<_>>(), [10.0, 8.0, 5.0]);
}

/// A wall between both stops all shots.
#[test]
fn walls_protect_the_player() {
    let (mut scenario, rules) = duel();
    let map = &mut scenario.geometry.as_mut().expect("there is one").value;
    let mut wall = map.solids[0].clone();
    wall.position = Point::new(1500.0, 0.0, 0.0);
    wall.size = Point::new(10.0, 2000.0, 2000.0);
    map.solids.push(wall);
    let moments = play_by(&rules, &scenario, &[turn(1.0, None), turn(2.0, None)]);
    assert_eq!((moments[2].health, moments[2].deaths), (1.0, 0));
}

/// Returns the part of the health that the player has after 0.4 s, in which a bot at a place pulls its trigger twice, as high as the middle of the player, with a wall before the player that
/// only stops shots and has its near side so far from their middle.
fn left_behind(wall: f64, bot: f64) -> f32 {
    let (mut scenario, rules) = duel();
    let map = &mut scenario.geometry.as_mut().expect("there is one").value;
    let mut screen = map.solids[0].clone();
    screen.position = Point::new(3000.0 - wall + 0.5, 0.0, 0.0);
    screen.size = Point::new(1.0, 2000.0, 2000.0);
    screen.surface = Surface::ShotClip;
    map.solids.push(screen);
    map.spawn_groups[0].areas[0].position.x = bot;
    let mut rules = rules;
    rules.gates = customs(map, 1, 0.5).gates;
    let rifle = rules.bots[0].rifle.as_mut().expect("it has one");
    rifle.muzzle = [0.0, 50.0];
    let moments = play_by(&rules, &scenario, &[turn(0.4, None)]);
    moments[1].health
}

/// A bot shoots if a line to the middle of the player meets the player first, wherever something is behind that place, or if it begins in the player (`IsBotInCover?` in
/// `AB_M_BOT`).
#[test]
fn only_what_is_before_the_player_is_cover() {
    assert_eq!(left_behind(60.0, 0.0), 1.0);
    assert!(left_behind(40.0, 0.0) < 1.0);
    assert!(left_behind(1000.0, 2980.0) < 1.0);
}

/// Returns the rules of a game whose next bot appears half a second after one has died.
fn rules(scenario: &Scenario) -> Customs {
    let map = &scenario.geometry.as_ref().expect("there is one").value;
    customs(map, 1, 0.5)
}

/// Plays some turns of a scenario by some rules, and returns the last moment of each.
fn play_by(rules: &Customs, scenario: &Scenario, turns: &[Turn]) -> Vec<Moment> {
    let mut turns = turns.iter();
    let mut last = Vec::new();
    let mut talk = |mut moments: Vec<Moment>| {
        last.extend(moments.pop());
        let next: Later<_> = Box::pin(ready(turns.next().cloned()));
        next
    };
    let show = Show::Play {
        seed: 1,
        talk: &mut talk,
    };
    let run = perform(scenario, rules, show, |bot, _| Manner {
        turns: Turning::pair(None, bot.character.movement.speed),
        height: Height::Stopped,
        wings: None,
        legs: None,
        bursts: None,
        beat: SIMULATION.play.beat,
        sweep: None,
        growth: None,
        acts: Arc::default(),
        glider: None,
        hops: None,
        is_raised: false,
        gait: None,
    });
    finish(run).expect("no turn has to wait");
    last
}

/// Returns a turn until some time, with a hit on the bot with a number if one is wanted. It happened later
/// than the turn began, so it counts from there.
fn turn(until: f64, hit: Option<(u64, f64)>) -> Turn {
    let hits = hit.map(|(number, damage)| Hit {
        slot: 0,
        number,
        damage,
        time: until - 0.1,
    });
    Turn {
        until,
        hits: hits.into_iter().collect(),
        ..Turn::default()
    }
}

/// The first hit wakes a bot, enough of them kill it, and the next one appears after the delay.
#[test]
fn hits_wake_and_kill() {
    let moments = play(&[
        turn(0.5, None),
        turn(1.0, Some((1, 60.0))),
        turn(1.4, Some((1, 60.0))),
        turn(2.0, Some((1, 60.0))),
    ]);
    let bots: Vec<_> = moments.iter().map(|it| it.bots[0].clone()).collect();
    let place = |index: usize| bots[index].as_ref().map(|bot: &Seen| bot.place[0]);
    assert_eq!(place(0), None);
    assert_eq!(place(1), Some(0.0));
    assert!(place(2) > Some(300.0), "{:?}", place(2));
    let health = bots[2].as_ref().map(|bot| bot.health);
    assert_eq!(health, Some(40.0));
    assert_eq!(bots[3], None);
    let next = bots[4].as_ref().expect("the next bot is there");
    assert_eq!((next.number, next.health), (2, 100.0));
}

/// The player moves by the keys, and bots look where the player is.
#[test]
fn players_move() {
    let turns = [0.1, 1.0, 2.0].map(|until| Turn {
        keys: [0.0, 5.0],
        ..turn(until, (until == 1.0).then_some((1, 0.0)))
    });
    let moments = play(&turns);
    let last = moments.last().expect("there are four");
    let eyes = last.eyes.expect("there is a player");
    assert!((eyes[1] - 600.0).abs() < 15.0, "{eyes:?}");
    let bot = last.bots[0].as_ref().expect("the bot lives");
    assert!(bot.place[1] > 50.0, "{bot:?}");
    assert!((last.time - 2.0).abs() < 0.02);
}

/// Returns a stroke of a key at a time, with the angle to the right at which the player looks then.
fn stroke(key: Key, is_down: bool, [time, yaw]: [f64; 2]) -> Stroke {
    let at = Glance {
        time,
        yaw,
        pitch: 0.0,
        steps: 0.0,
    };
    Stroke {
        key,
        index: 0,
        is_down,
        at: Some(at),
    }
}

/// A key that leads counts from the frame on in which it was pressed, until the one in which it was let go of. So a turn that says when that was moves the player
/// like turns that end there.
#[test]
fn keys_lead_from_their_frame_on() {
    let ahead = |until, is_held: bool| Turn {
        keys: [f64::from(is_held), 0.0],
        ..turn(until, None)
    };
    let stroke = |time, is_down| stroke(Key::Way, is_down, [time, 0.0]);
    let within = SIMULATION.play.beat / 2.0;
    let whole = Turn {
        strokes: vec![stroke(0.5 + within, true), stroke(0.75 + within, false)],
        ..ahead(1.0, false)
    };
    let eyes = |turns: &[Turn]| play(turns).pop().and_then(|last| last.eyes);
    let parts = [ahead(0.5, false), ahead(0.75, true), ahead(1.0, false)];
    assert_eq!(eyes(&[whole]), eyes(&parts));
    assert_ne!(eyes(&parts), eyes(&[ahead(1.0, false)]));
}

/// Returns a weapon that shoots one straight ray with each click and does not turn the view.
fn pistol() -> Armed {
    let firearm = Firearm {
        mode: Some(Mode::Single),
        pulls: Some(Mode::Single),
        shoots: true,
        bullets: 1,
        burst: (0, 0.0),
        interval: 0.1,
        ammo: 1,
        is_endless: true,
        reload: [0.0; 2],
        refills: [Refill::Some(0); 2],
        spread: [0.0; 2],
        spread_factors: [[1.0; 2]; 2],
        speeds: [[300.0; 2]; 2],
        recoil: Recoil {
            is_on: false,
            is_split: false,
            places: Vec::new(),
            kick: Kick::Random([[0.0; 2]; 2]),
            scales: [[0.0; 2]; 2],
            rate: 0.0,
            ease: Ease::Even,
            back: None,
        },
        toss: None,
    };
    Armed {
        firearm: Some(firearm),
        ..Armed::default()
    }
}

/// The game hears the keys of a frame (0x142f1873f) before it turns the view (0x142f18874), and a click shoots at once. So it goes where the mouse was at the begin of
/// its own frame.
#[test]
fn clicks_shoot_where_the_mouse_was_before_their_frame() {
    let scenario = scenario();
    let mut rules = rules(&scenario);
    rules.arms = vec![pistol()];
    let count = SIMULATION.play.frames();
    let [begin, end] = [30 * count, 31 * count].map(|frame| frame as f64 * SIMULATION.play.beat);
    for frame in 0..count {
        let time = begin + (frame as f64 + 0.5) * SIMULATION.play.beat;
        let yaw = |time: f64| 0.4 * (time - begin) / (end - begin);
        let still = Turn {
            glides: true,
            ..turn(begin, None)
        };
        let flick = Turn {
            until: end,
            yaw: yaw(end),
            strokes: vec![stroke(Key::Fire, true, [time, yaw(time)])],
            fires: true,
            ..still.clone()
        };
        let moments = play_by(&rules, &scenario, &[still, flick]);
        let shot = &moments[2].volleys[0];
        let [x, y, _] = [0, 1, 2].map(|axis| f64::from(shot.to[axis] - shot.from[axis]));
        let angle = y.arctangent_over(x);
        let share = frame as f64 / count as f64;
        assert!((angle - 0.4 * share).abs() < 1e-6, "{frame}: {angle}");
    }
}

/// Shoots a ball of the player so many frames later across the way of a bot that goes about 200 cm to one side and back, or of a model that does, through the middle of that way. Returns how many
/// hits and misses the game counts until the ball has passed the bot.
fn crossed(is_model: bool, late: u32) -> [u32; 2] {
    let mut scenario = scenario();
    let bot = &mut scenario.bots.value.kinds[0].profile;
    let bot = &mut bot.as_mut().expect("there is one").value;
    (bot.waits, bot.character.movement.speed) = (false, 900.0);
    let time = Range::new(0.25, 0.25);
    let pattern = &mut bot.patterns[0].value;
    (pattern.forward, pattern.first.forward) = (None, None);
    pattern.sideways = Some(Swing {
        there: time,
        back: time,
        ..Swing::default()
    });
    let mut rules = rules(&scenario);
    rules.bots[0].is_model = is_model;
    let mut arm = pistol();
    let gun = arm.firearm.as_mut().expect("it shoots");
    gun.toss = Some(Toss {
        speed: 3000.0,
        gravity: 0.0,
        pull: 0.0,
        radius: 10.0,
        predicts: false,
        lift: 0.0,
        splash: 0.0,
        fades: false,
    });
    rules.arms = vec![arm];
    let begin = 0.5 + f64::from(late) * SIMULATION.play.beat;
    let view = Turn {
        yaw: 120.0_f64.arctangent_over(-3000.0),
        ..Turn::default()
    };
    let turns = [
        Turn {
            until: begin,
            ..view.clone()
        },
        Turn {
            until: begin + 1.5,
            strokes: vec![stroke(Key::Fire, true, [begin, view.yaw])],
            fires: true,
            ..view
        },
    ];
    let moments = play_by(&rules, &scenario, &turns);
    let [all, hits] = moments[2].counted;
    [hits, all - hits]
}

/// A ball hits a bot also if the bot has moved into it, because only the next flight of the ball notices that. Only a model notices the ball by itself, which counts as a miss
/// (0x142e8bf3d to 0x142e8bf41, `AB_Projectile` 2677 to 5771).
#[test]
fn only_models_that_move_into_balls_are_missed() {
    let [others, models] = [false, true].map(|is_model| {
        let all = (0..120).map(|late| crossed(is_model, late));
        all.reduce(|one, other| [one[0] + other[0], one[1] + other[1]])
            .expect("there are some")
    });
    assert!(
        others[0] > models[0] && models[0] > 0,
        "{others:?} {models:?}"
    );
    assert!(others[1] == 0 && models[1] > 0, "{others:?} {models:?}");
}

/// Returns a turn with which the player begins the run again.
fn again() -> Turn {
    Turn {
        restarts: true,
        ..Turn::default()
    }
}

/// A run that somebody begins again has its own times, but every other bot of the last one is still there. The first try of the spawner comes in its first frame, because bots have just gone away
/// (`OnBotDisabled` 7823), so without a delay, there are two at once here (`RestartSession` 7080 to 8482 in `T_HUD`, `Reset Bots Pool` 344 to 757 in `AI_Spawner_Manager`).
#[test]
fn bots_of_the_last_run_are_still_there() {
    let mut scenario = scenario();
    scenario.bots.value.count = 2;
    let mut rules = rules(&scenario);
    rules.spawning.skips_first = false;
    let whole = [1.0, 2.0, 3.0].map(|until| turn(until, None));
    let first = play_by(&rules, &scenario, &whole);
    let there = |moment: &Moment| moment.bots.iter().flatten().count();
    assert_eq!((there(&first[0]), there(&first[3])), (0, 2));
    let both = [&whole[..], &[again()], &whole].concat();
    let moments = play_by(&rules, &scenario, &both);
    assert_eq!(moments[..4], first[..]);
    assert_eq!((moments[4].time, there(&moments[4])), (0.0, 1));
    let numbers = |moment: &Moment| -> Vec<u64> {
        moment.bots.iter().flatten().map(|bot| bot.number).collect()
    };
    assert!(numbers(&moments[3]).contains(&numbers(&moments[4])[0]));
    assert!((moments[7].time - 3.0).abs() < 0.02);
    assert_eq!(there(&moments[7]), 2);
    rules.spawning.skips_first = true;
    let moments = play_by(&rules, &scenario, &both);
    assert_eq!((moments[4].time, there(&moments[4])), (0.0, 2));
}

/// The player appears at the spawn point with all health back, without the speed and the deaths of the last run (`TPMainSpawn` 66803 to 67572 and `ResetStats` in `AB_C_Trainer`).
#[test]
fn the_player_begins_at_the_spawn_point_again() {
    let (scenario, mut rules) = duel();
    let rifle = rules.bots[0].rifle.as_mut().expect("it has one");
    rifle.damage = [40.0; 2];
    let walk = |until| Turn {
        keys: [0.0, 1.0],
        ..turn(until, None)
    };
    let turns = [walk(0.8), again(), turn(0.1, None)];
    let moments = play_by(&rules, &scenario, &turns);
    let eyes = |index: usize| moments[index].eyes.expect("there is a player");
    assert!(eyes(1)[1] > 50.0 && (moments[1].deaths > 0 || moments[1].health < 1.0));
    assert_eq!(eyes(2), eyes(0));
    assert_eq!((moments[2].health, moments[2].deaths), (1.0, 0));
    assert_eq!(eyes(3)[1], eyes(0)[1]);
}

/// What a click waits for goes on over the begin of a run, and the count of the shots does not (`ResetStats` 0 to 703, `CanFire?` 12779).
#[test]
fn the_weapon_still_waits_in_the_next_run() {
    let scenario = scenario();
    let mut rules = rules(&scenario);
    let mut arm = pistol();
    arm.firearm.as_mut().expect("it shoots").interval = 1.0;
    rules.arms = vec![arm];
    let click = |time: f64| Turn {
        strokes: vec![
            stroke(Key::Fire, true, [time, 0.0]),
            stroke(Key::Fire, false, [time + 0.05, 0.0]),
        ],
        ..turn(time + 0.1, None)
    };
    for (time, expected) in [(0.2, 0), (1.2, 1)] {
        let turns = [click(0.5), again(), click(time)];
        let moments = play_by(&rules, &scenario, &turns);
        let shots = [1, 2, 3].map(|index: usize| moments[index].counted[0]);
        assert_eq!(shots, [1, 0, expected], "{time}");
    }
}

/// A teleporter with several ways out in turn goes on with the next one, because nothing in the begin of a run asks it to begin anew (`Teleporter`, `RestartSession` in `T_HUD`).
#[test]
fn teleporters_go_on_with_the_next_way_out() {
    let mut scenario = scenario();
    let begin = Point::new(3000.0, 0.0, 50.0);
    let ends = [-3000.0, 3000.0].map(|y| Point::new(6000.0, y, 50.0));
    let gate = |exits| {
        Effect::Gate(Gate {
            exits,
            is_random: false,
            speed: Some(0.0),
            pause: 0.1,
        })
    };
    let beside = Point::new(100.0, 0.0, 0.0);
    let mut place = map(&[
        (begin + beside, gate([0, 2])),
        (ends[0] + beside, gate([2, 0])),
        (ends[1] + beside, gate([2, 0])),
    ]);
    let exits = [1, 2].into_iter().zip(ends);
    place.exits = exits
        .map(|(gate, place)| Exit {
            gate: Some(gate),
            place,
            rotation: Rotation::default(),
            weight: 1.0,
        })
        .collect();
    scenario.geometry = Some(Sourced::unsourced(place));
    let rules = rules(&scenario);
    let wait = || turn(0.5, None);
    let turns = [wait(), again(), wait(), again(), wait()];
    let moments = play_by(&rules, &scenario, &turns);
    let sides = [1, 3, 5].map(|index: usize| moments[index].eyes.expect("there is a player")[1]);
    assert_eq!(sides, [-3000.0, 3000.0, -3000.0]);
}

/// A weapon that goes on by itself does so if the player begins the run again while its key is held, in the same steps, unless the run was over (`Full Auto Timer`, which only `ForceStopFire` 33110 in
/// `AB_C_Trainer` clears).
#[test]
fn held_weapons_go_on_in_the_next_run() {
    let scenario = scenario();
    let mut arm = pistol();
    let gun = arm.firearm.as_mut().expect("it shoots");
    (gun.mode, gun.pulls) = (Some(Mode::Auto), Some(Mode::Auto));
    let held = |until| Turn {
        fires: true,
        ..turn(until, None)
    };
    for (limit, expected) in [(None, true), (Some(0.4), false)] {
        let mut rules = rules(&scenario);
        rules.arms = vec![arm.clone()];
        (rules.end.limit, rules.end.whole) = (limit, limit.unwrap_or_default());
        let moments = play_by(&rules, &scenario, &[held(0.5), again(), held(0.3)]);
        let counts = [1, 2, 3].map(|index: usize| moments[index].counted[0]);
        assert_eq!((counts[0] > 2, counts[1] > 0), (true, false), "{counts:?}");
        assert_eq!(counts[2] > 0, expected, "{counts:?}");
    }
}

/// Plays 0.9 s in which the player looks at the place of the bots and presses the key of a weapon after 0.5 s, which gets other automatic weapons by an event. Each of them kills with one hit.
/// Returns how many bullets the game has counted, how many of them as hits, and the number of the last weapon.
fn swapped(first: Armed, cue: Cue, feats: Vec<Feat>) -> ([u32; 2], usize) {
    let mut scenario = scenario();
    scenario.bots.value.count = 2;
    let mut rules = rules(&scenario);
    rules.bots[0].life = matches!(cue, Cue::Bots(_)).then_some(0.6);
    (rules.end.limit, rules.end.whole) = (Some(2.7), 2.7);
    rules.end.length = 2.7;
    let mut second = pistol();
    let gun = second.firearm.as_mut().expect("it shoots");
    (gun.mode, gun.pulls) = (Some(Mode::Auto), Some(Mode::Auto));
    gun.interval = 10.0;
    second.weapon = Some(deadly());
    rules.arms = vec![first, second.clone(), second];
    rules.events.all = vec![Event {
        cue,
        chance: 1.0,
        feats,
    }];
    let view = Turn {
        yaw: std::f64::consts::PI,
        ..Turn::default()
    };
    let turns = [
        Turn {
            until: 0.5,
            ..view.clone()
        },
        Turn {
            until: 0.9,
            strokes: vec![stroke(Key::Fire, true, [0.5, view.yaw])],
            fires: true,
            ..view
        },
    ];
    let moments = play_by(&rules, &scenario, &turns);
    (moments[2].counted, moments[2].arm)
}

/// Returns a weapon that kills with one hit.
fn deadly() -> Weapon {
    let mut weapon = weapon();
    weapon.damage.body = 100.0;
    weapon.damage.head = 100.0;
    weapon
}

/// Returns a weapon whose clicks do nothing.
fn blank() -> Armed {
    let mut arm = pistol();
    arm.firearm.as_mut().expect("it is one").shoots = false;
    arm
}

/// Returns a weapon whose bullets fly far off.
fn wild() -> Armed {
    let mut arm = pistol();
    arm.firearm.as_mut().expect("it shoots").spread = [80.0; 2];
    arm
}

/// The other weapon shoots before the event that gives it to the player goes on, so it still hits a bot that the event takes away after that (`Execute Event` 1643 to 2891 in
/// `AI_Spawner_Manager`, `Override Weapon` 4329 in `AB_C_Trainer`). After a kill, that is the bot that has just died.
#[test]
fn weapons_of_events_shoot_before_the_event_goes_on() {
    let time = Range::new(0.7, 0.7);
    let killer = Armed {
        weapon: Some(deadly()),
        ..pistol()
    };
    let cases = [
        (blank(), Cue::Timer(time), [1, 1]),
        (blank(), Cue::Left(1.0), [1, 1]),
        (blank(), Cue::Bots(1.0), [1, 1]),
        (wild(), Cue::Miss, [2, 1]),
        (killer, Cue::Kills(1.0), [2, 2]),
    ];
    for (first, cue, expected) in cases {
        let feats = vec![Feat::Arm(1), Feat::Destroy(Vec::new())];
        let found = swapped(first, cue, feats);
        assert_eq!(found, (expected, 1), "{cue:?}");
    }
}

/// A shot whose miss always brings the weapons again that it comes from never ends in the game. Here it does, with the last one (docs/app.md).
#[test]
fn weapons_that_bring_each_other_come_to_an_end() {
    let feats = [1, 2, 1, 2, 1, 2, 1, 2, 1, 2].map(Feat::Arm);
    let feats = [vec![Feat::Destroy(Vec::new())], feats.to_vec()].concat();
    let ([shots, hits], arm) = swapped(wild(), Cue::Miss, feats);
    assert!(shots > 2, "{shots}");
    assert_eq!((hits, arm), (0, 2));
}

/// The game has nobody to begin with once the player has left the world, so the run is over and the next one is a first one (`RestartSession` 7328 to 7393 in `T_HUD`).
#[test]
fn nobody_begins_again_outside_of_the_world() {
    let mut scenario = scenario();
    let map = &mut scenario.geometry.as_mut().expect("there is one").value;
    map.player_spawns[0].position.z = 2.0 * SIMULATION.zones_hero.deepest;
    let rules = rules(&scenario);
    let turns = [turn(0.1, None), again(), turn(0.1, None)];
    assert_eq!(play_by(&rules, &scenario, &turns).len(), 2);
}
