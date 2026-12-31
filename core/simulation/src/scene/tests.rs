//! Tests for the player of scenarios.

use super::*;
use crate::SIMULATION;
use contracts::scenario::map::Launch;
use contracts::scenario::profiles::{Half, Possession, Range, Recording, Step, Whims};
use contracts::scenario::{Bots, Order, Sourced};
use contracts::scene::{Scene, Show, Wish};
use geometry::maths::Maths;
use physics::PHYSICS;
use physics::walls::Turning;
use std::sync::Arc;

/// Count of the numbers of a track for each moment.
const NUMBERS: usize = 6;
use crate::samples::{customs, map, runner};
use crate::stage::gates::{Closing, Reach};
use crate::zones::actor::Height;

/// Returns a scenario with some bots of the same behaviour, and a place for each of them, 10 m apart.
fn scenario(count: i32, names: &[&str], order: Order) -> Scenario {
    let mut place = map(&[]);
    place.spawn_groups[0].bots = names.iter().map(|name| (*name).to_owned()).collect();
    let first = place.spawn_groups[0].areas[0];
    let areas = (0..count).map(|number| {
        let mut area = first;
        area.position.y = f64::from(number) * 1000.0;
        area
    });
    place.spawn_groups[0].areas = areas.collect();
    let bot = runner();
    let kinds = names.iter().map(|name| BotKind {
        name: (*name).to_owned(),
        weight: 1.0,
        places: Vec::new(),
        profile: Some(Sourced::unsourced(bot.clone())),
    });
    Scenario {
        time_scale: Sourced::unsourced(1.0),
        geometry: Some(Sourced::unsourced(place)),
        bots: Sourced::unsourced(Bots {
            count,
            kinds: kinds.collect(),
            turns: Vec::new(),
            order,
            together: false,
        }),
        ..Scenario::default()
    }
}

/// Plays a scenario in which the next bot appears half a second after one has died.
fn watch(scenario: &Scenario, time: f64, life: Option<f64>) -> Scene {
    watch_by(&rules(scenario), scenario, time, life)
}

/// Returns the rules of the game for that.
fn rules(scenario: &Scenario) -> Customs {
    let map = &scenario.geometry.as_ref().expect("there is a map").value;
    customs(map, scenario.bots.value.kinds.len(), 0.5)
}

/// Plays a scenario by some rules.
fn watch_by(rules: &Customs, scenario: &Scenario, time: f64, life: Option<f64>) -> Scene {
    let wish = Wish {
        time,
        life,
        seed: 1,
        frames: None,
        is_plain: false,
        is_uneven: false,
    };
    let run = perform(scenario, rules, Show::Watch(wish), |bot, _| Manner {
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
    session::finish(run).expect("nobody plays it")
}

/// Returns the numbers of the kinds that a track shows after each other, with -1 for none.
fn kinds(track: &[f32]) -> Vec<f32> {
    let mut kinds: Vec<_> = track.iter().step_by(NUMBERS).copied().collect();
    kinds.dedup();
    kinds
}

/// Bots stay until they are killed, and the next one appears after the delay (`OnBotDisabled` 10413 and `Spawn AI` 4814 in `AI_Spawner_Manager`). The first one does so
/// when the timer of the spawner has run once.
#[test]
fn bots_die_and_appear_again() {
    let scenario = scenario(1, &["Bot"], Order::Fixed);
    let calm = watch(&scenario, 3.0, None);
    assert_eq!(kinds(&calm.tracks[0]), [-1.0, 0.0]);
    assert_eq!(calm.tracks[0].len(), NUMBERS * 90);
    let shot = watch(&scenario, 3.0, Some(1.0));
    assert_eq!(kinds(&shot.tracks[0]), [-1.0, 0.0, -1.0, 0.0, -1.0]);
    let there = shot.tracks[0]
        .iter()
        .step_by(NUMBERS)
        .map(|kind| *kind >= 0.0);
    let there = there.skip(1).take_while(|is_there| *is_there).count() as f64;
    assert!((there / shot.rate - 1.0).abs() < 0.05, "{there}");
}

/// A bot that waits for the first hit gets one after a second, or none is needed because bots die.
#[test]
fn hits_wake_bots() {
    let mut scenario = scenario(1, &["Bot"], Order::Fixed);
    let bot = scenario.bots.value.kinds[0].profile.as_mut();
    bot.expect("the bot is known").value.waits = true;
    let way = |scene: &Scene| scene.tracks[0][NUMBERS * 20 + 1] - scene.tracks[0][1];
    assert_eq!(way(&watch(&scenario, 1.0, None)), 0.0);
    let late = watch(&scenario, 2.0, None);
    assert!(late.tracks[0][NUMBERS * 50 + 1] - late.tracks[0][1] > 100.0);
    assert!(way(&watch(&scenario, 1.0, Some(5.0))) > 100.0);
}

/// What a bot presses is written down for each frame, leads where it goes, and is missing while no bot is there.
#[test]
fn keys_lead_where_the_bot_goes() {
    let mut scenario = scenario(1, &["Bot"], Order::Fixed);
    let bot = scenario.bots.value.kinds[0].profile.as_mut();
    let pattern = &mut bot.expect("the bot is known").value.patterns[0].value;
    let swing = pattern.forward.as_mut().expect("it goes ahead");
    [swing.there, swing.back] = [Range::new(1.0, 1.0); 2];
    let scene = watch(&scenario, 2.0, None);
    let [keys, track] = [scene.keys[0].len(), scene.tracks[0].len() / NUMBERS];
    assert_eq!(keys, SIMULATION.scene.every * track);
    let place = |moment: usize| scene.tracks[0][NUMBERS * moment + 1];
    for (middle, half) in [(track / 4, Half::There), (track * 3 / 4, Half::Back)] {
        let press = scene.keys[0][SIMULATION.scene.every * middle].expect("the bot is there");
        assert_eq!((press.forward, press.sideways), (Some(half), None));
        let goes_on = place(middle + 5) > place(middle);
        assert_eq!(goes_on, half == Half::There);
    }
    let shot = watch(&scenario, 1.4, Some(1.0));
    assert_eq!(shot.keys[0].last(), Some(&None));
}

/// Bots can come in turn, and after the last one the first one comes again (`Spawn AI` L89 to L93).
#[test]
fn bots_come_in_their_order() {
    let turns = watch(&scenario(1, &["A", "B"], Order::InTurn), 3.0, Some(0.5));
    let expected = [-1.0, 0.0, -1.0, 1.0, -1.0, 0.0, -1.0];
    assert_eq!(kinds(&turns.tracks[0]), expected);
}

/// A bot closes the point at which it appears and those within the reach of that (`Spawn AI` L184 and L185, `DisableSpawn` of `AI_Spawn`). Without a time, no timer
/// opens them again, so the last bot has no place.
#[test]
fn bots_close_the_points_around_them() {
    let scenario = scenario(3, &["Bot"], Order::Fixed);
    let mut rules = rules(&scenario);
    let bots = |rules: &Customs| {
        let scene = watch_by(rules, &scenario, 0.5, None);
        let last = scene
            .tracks
            .iter()
            .map(|track| track[track.len() - NUMBERS]);
        last.filter(|kind| *kind >= 0.0).count()
    };
    rules.spawning.delay = None;
    assert_eq!(bots(&rules), 3);
    rules.gates.closing = Closing::Bots;
    assert_eq!(bots(&rules), 3);
    rules.gates.is_in_turn = false;
    rules.gates.points[1].place.y = 500.0;
    rules.gates.reach = Reach::Ball(600.0);
    assert_eq!(bots(&rules), 2);
}

/// No bot appears at a point that the body of the player touches (`IsAnyBotInRange?` of `AI_Spawn`), unless the scenario turns the protection of the points off
/// (`Spawn AI` L162).
#[test]
fn bots_do_not_appear_in_the_player() {
    let mut scenario = scenario(1, &["Bot"], Order::Fixed);
    let mut character = runner().character;
    character.movement.speed = 0.0;
    let map = &mut scenario.geometry.as_mut().expect("there is a map").value;
    map.player_spawns[0].position = map.spawn_groups[0].areas[0].position;
    scenario.player = Some(Sourced::unsourced(Player {
        character,
        weapons: Vec::new(),
        clear_view: None,
        possession: None,
        above: None,
        rocket: None,
        bite: 0.0,
    }));
    let mut rules = rules(&scenario);
    for (closing, expected) in [
        (Closing::Nothing, &[-1.0, 0.0][..]),
        (Closing::Deaths, &[-1.0]),
    ] {
        rules.gates.closing = closing;
        let scene = watch_by(&rules, &scenario, 1.0, None);
        assert_eq!(kinds(&scene.tracks[0]), expected);
    }
}

/// A slow game shows the same moments in more real seconds.
#[test]
fn slow_games_look_slow() {
    let mut scenario = scenario(1, &["Bot"], Order::Fixed);
    let normal = watch(&scenario, 2.0, None);
    scenario.time_scale.value = 0.5;
    let slow = watch(&scenario, 4.0, None);
    assert_eq!(slow.rate, normal.rate / 2.0);
    assert_eq!(slow.tracks, normal.tracks);
}

/// Bots that run to the same place push each other aside there if they block each other, and else meet in it. They only do so from the second file on that the same bot
/// reads, because the game asks the switch before it reads it (`LoadBotModel` 10292 and `Load Bot Config` 997 in `AB_M_BOT`).
#[test]
fn bots_block_each_other_from_the_second_file_on() {
    let many = ["A", "B", "C", "D", "E", "F"];
    for (names, blocks, time, expected) in [
        (&many[..], true, 5.0, false),
        (&many[..], true, 10.0, true),
        (&many[..], false, 10.0, false),
        (&many[..1], true, 10.0, false),
    ] {
        let mut scenario = scenario(3, names, Order::InTurn);
        for kind in &mut scenario.bots.value.kinds {
            let bot = kind.profile.as_mut();
            bot.expect("the bot is known").value.blocks = blocks;
        }
        let scene = watch(&scenario, time, Some(5.0));
        let places = scene.tracks.iter().map(|track| {
            let last = &track[track.len() - NUMBERS..];
            assert!(last[0] >= 0.0, "all of them are there");
            [f64::from(last[1]), f64::from(last[2])]
        });
        let places: Vec<_> = places.collect();
        let far = |one: usize, other: usize| {
            let way = [0, 1].map(|axis| places[one][axis] - places[other][axis]);
            way[0].hypotenuse(way[1])
        };
        let least = far(0, 1).min(far(0, 2)).min(far(1, 2));
        assert_eq!(least > 98.0, expected, "{names:?}, {time}: {places:?}");
    }
}

/// Puts the player where the engine leaves somebody who stands, so that nothing lifts the player at the begin (`AdjustFloorHeight`, 0x1429f08b0).
fn stand(scenario: &mut Scenario) {
    let map = scenario.geometry.as_mut().expect("there is a map");
    let [_, gap, _] = PHYSICS.ground.heights;
    map.value.player_spawns[0].position.z += gap;
}

/// Returns a scenario whose player runs 400 cm/s by a recording that only goes to the left, in steps of a time, and looks along the x axis.
fn led(time: f64) -> Scenario {
    let mut scenario = scenario(1, &["Bot"], Order::Fixed);
    let step = Step {
        sideways: Some(Half::There),
        forward: None,
        time,
    };
    let whims = Whims {
        steps: vec![Some(step); 6],
        times: 6,
        run: 5,
        frames: 3.0,
        pause: 0.2,
        jumps: 0.0,
        stops: 0.0,
        time: Range::default(),
        is_empty: false,
    };
    let possession = Possession {
        name: String::new(),
        recording: Recording {
            steps: vec![step; 6],
            run: 5,
        },
        turns: true,
        stands: None,
        whims: Some(whims),
    };
    let mut character = runner().character;
    character.movement.speed = 400.0;
    scenario.player = Some(Sourced::unsourced(Player {
        character,
        weapons: Vec::new(),
        clear_view: None,
        possession: Some(Sourced::unsourced(possession)),
        above: None,
        rocket: None,
        bite: 0.0,
    }));
    scenario
}

/// Returns how far the player is ahead of the start and to its right at each moment.
fn ways(scene: &Scene) -> Vec<[f32; 2]> {
    let places = scene.player.chunks(3);
    places.map(|place| [place[0] - 3000.0, place[1]]).collect()
}

/// A recording takes the place of the player's keys (`StartPossession` 52355 in `AB_C_Trainer`).
#[test]
fn recordings_lead_players() {
    let scene = watch(&led(0.1), 2.0, None);
    let ways = ways(&scene);
    let second = scene.rate as usize;
    let [from, to] = [ways[second / 2], ways[second * 3 / 2]];
    let way = [to[0] - from[0], to[1] - from[1]];
    assert!(
        way[0].abs() < 1.0 && (way[1] + 400.0).abs() < 1.0,
        "{way:?}"
    );
}

/// A wall to the left turns the player to the right while the step still lasts, once it is as near as the marks for that (`CheckWallDistance` 59988). The player
/// hears of that after 2 frames at most, turns the step in the next one, takes its direction after 4 more and goes there in the one after that.
#[test]
fn walls_turn_players_during_a_step() {
    let mut scenario = led(2.0);
    let map = &mut scenario.geometry.as_mut().expect("there is a map").value;
    let mut wall = map.solids[0].clone();
    wall.position = map.player_spawns[0].position + Point::new(0.0, -400.0, 0.0);
    wall.size = Point::new(500.0, 20.0, 500.0);
    map.solids.push(wall);
    let scene = watch(&scenario, 2.0, None);
    let sides: Vec<_> = ways(&scene).iter().map(|way| f64::from(way[1])).collect();
    let nearest = sides
        .iter()
        .fold(f64::INFINITY, |near, side| near.min(390.0 + side));
    let ([mark, _], late) = (
        SIMULATION.zones_reins.mark,
        400.0 * 8.0 * SIMULATION.play.beat,
    );
    let between = 400.0 / scene.rate;
    assert!(
        (mark - late..mark + between).contains(&nearest),
        "{nearest}"
    );
    assert!(sides.last() > Some(&0.0), "{sides:?}");
}

/// A launch pad moves a player who touches no key, and nobody else moves without one.
#[test]
fn scenarios_move_the_player() {
    let launch = Effect::Launch(Launch {
        way: Point::new(0.0, 1.0, 0.0),
        speed: Range::new(300.0, 300.0),
    });
    for zones in [&[][..], &[(Point::new(3000.0, 0.0, 50.0), launch)]] {
        let mut scenario = scenario(1, &["Bot"], Order::Fixed);
        let map = scenario.geometry.as_mut().expect("there is a map");
        map.value.zones = crate::samples::map(zones).zones;
        let mut character = runner().character;
        character.movement.speed = 0.0;
        character.movement.friction = 0.0;
        character.movement.gravity = 980.0;
        scenario.player = Some(Sourced::unsourced(Player {
            character,
            weapons: Vec::new(),
            clear_view: None,
            possession: None,
            above: None,
            rocket: None,
            bite: 0.0,
        }));
        stand(&mut scenario);
        let scene = watch(&scenario, 2.0, None);
        assert_eq!(scene.player.is_empty(), zones.is_empty());
        if let [.., x, y, _] = scene.player[..] {
            assert_eq!(scene.player.len(), scene.tracks[0].len() / NUMBERS * 3);
            assert!(
                (x - 3000.0).abs() < 1.0 && (550.0..650.0).contains(&y),
                "{x} {y}"
            );
        }
    }
}

/// The map and the bots are written down as they are.
#[test]
fn maps_and_bots_are_written_down() {
    let scene = watch(&scenario(1, &["Bot"], Order::Fixed), 0.1, None);
    assert_eq!(scene.eyes, [3000.0, 0.0, 50.0]);
    assert_eq!(scene.ahead, [1.0, 0.0, 0.0]);
    assert_eq!(scene.solids.len(), 1);
    assert_eq!(scene.solids[0].kind, "wall");
    assert_eq!(scene.solids[0].sides.len(), 6);
    assert!(scene.solids[0].sides.iter().all(|side| side.len() == 4));
    assert_eq!(scene.bots[0].radius, 50.0);
    assert!(!scene.bots[0].is_helper);
}
