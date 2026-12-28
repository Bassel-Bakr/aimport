//! Tests for the player of scenarios.

use super::*;
use crate::SIMULATION;
use contracts::scenario::map::Launch;
use contracts::scenario::profiles::{Half, Range};
use contracts::scenario::{Bots, Order, Sourced};
use contracts::scene::{Scene, Show, Wish};
use physics::walls::Turning;
use std::sync::Arc;

/// Count of the numbers of a track for each moment.
const NUMBERS: usize = 6;
use crate::samples::{map, runner};
use crate::zones::actor::Height;

/// Returns a scenario with some bots of the same behaviour that wait half a second before they appear
/// again.
fn scenario(count: i32, names: &[&str], order: Order) -> Scenario {
    let mut place = map(&[]);
    place.spawn_groups[0].bots = names.iter().map(|name| (*name).to_owned()).collect();
    place.spawn_groups[0].areas[0].size = Point::new(0.0, 4000.0, 0.0);
    let mut bot = runner();
    bot.respawn_delay = Range::new(0.5, 0.5);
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
            order,
            together: false,
        }),
        ..Scenario::default()
    }
}

/// Plays a scenario by the rules of KovaaKs.
fn watch(scenario: &Scenario, time: f64, life: Option<f64>) -> Scene {
    let wish = Wish {
        time,
        life,
        seed: 1,
    };
    let run = perform(scenario, Show::Watch(wish), |bot, _| Manner {
        turns: Turning::pair(None, bot.character.movement.speed),
        height: Height::Stopped,
        wings: None,
        legs: None,
        bursts: None,
        sweep: None,
        growth: None,
        acts: Arc::default(),
        glider: None,
        hops: None,
        is_raised: false,
    });
    session::finish(run).expect("nobody plays it")
}

/// Returns the numbers of the kinds that a track shows after each other, with -1 for none.
fn kinds(track: &[f32]) -> Vec<f32> {
    let mut kinds: Vec<_> = track.iter().step_by(NUMBERS).copied().collect();
    kinds.dedup();
    kinds
}

/// Bots stay until they are killed, and the next one appears after the delay.
#[test]
fn bots_die_and_appear_again() {
    let scenario = scenario(1, &["Bot"], Order::Fixed);
    let calm = watch(&scenario, 3.0, None);
    assert_eq!(kinds(&calm.tracks[0]), [0.0]);
    assert_eq!(calm.tracks[0].len(), NUMBERS * 90);
    let shot = watch(&scenario, 3.0, Some(1.0));
    assert_eq!(kinds(&shot.tracks[0]), [0.0, -1.0, 0.0, -1.0]);
    let gone = shot.tracks[0]
        .iter()
        .step_by(NUMBERS)
        .position(|kind| *kind < 0.0);
    let gone = gone.expect("the bot dies") as f64 / shot.rate;
    assert!((gone - 1.0).abs() < 0.05, "{gone}");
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

/// Bots can come in turn, and each place of the list can have its own bot.
#[test]
fn bots_come_in_their_order() {
    let turns = watch(&scenario(1, &["A", "B"], Order::InTurn), 3.0, Some(0.5));
    assert_eq!(kinds(&turns.tracks[0]), [0.0, -1.0, 1.0, -1.0, 0.0, -1.0]);
    let fixed = watch(&scenario(2, &["A", "B"], Order::Fixed), 2.0, Some(0.5));
    assert_eq!(kinds(&fixed.tracks[0]), [0.0, -1.0, 0.0, -1.0]);
    assert_eq!(kinds(&fixed.tracks[1]), [1.0, -1.0, 1.0, -1.0]);
}

/// Bots that need room around them do not appear next to each other.
#[test]
fn bots_appear_apart() {
    let mut scenario = scenario(3, &["Bot"], Order::Fixed);
    let bot = scenario.bots.value.kinds[0].profile.as_mut();
    bot.expect("the bot is known").value.free_radius = 600.0;
    let scene = watch(&scenario, 0.1, None);
    let places: Vec<_> = scene.tracks.iter().map(|track| track[2]).collect();
    for (index, place) in places.iter().enumerate() {
        let mut others = places[..index].iter();
        assert!(
            others.all(|other| (other - place).abs() >= 600.0),
            "{places:?}"
        );
    }
}

/// No bot appears near the player, whom both games treat like another character (0x141068ac0 of KovaaKs 3.9.16 and
/// `IsAnyBotInRange?` of Aimbeast).
#[test]
fn bots_appear_away_from_the_player() {
    let mut scenario = scenario(1, &["Bot"], Order::Fixed);
    let mut character = runner().character;
    character.movement.speed = 0.0;
    let bot = scenario.bots.value.kinds[0].profile.as_mut();
    let bot = &mut bot.expect("the bot is known").value;
    bot.character.movement.speed = 0.0;
    bot.player_radius = 900.0;
    let map = &mut scenario.geometry.as_mut().expect("there is a map").value;
    map.player_spawns[0].position = map.spawn_groups[0].areas[0].position;
    scenario.player = Some(Sourced::unsourced(Player {
        character,
        weapons: Vec::new(),
        clear_view: None,
        possession: None,
    }));
    let scene = watch(&scenario, 20.0, Some(0.1));
    let moments = scene.tracks[0].chunks(NUMBERS);
    let places: Vec<_> = moments
        .filter(|moment| moment[0] >= 0.0)
        .map(|moment| moment[2])
        .collect();
    assert!(places.len() > 20);
    assert!(places.iter().all(|side| side.abs() >= 899.0), "{places:?}");
}

/// A spawn volume that the player blocks in part comes up as often as a free one, because `FUN_14111ce50` of KovaaKs 3.9.16
/// keeps a volume with any free place, and 0x141068ac0 draws the volume before the place in it.
#[test]
fn volumes_blocked_in_part_stay_as_likely() {
    let mut scenario = scenario(1, &["Bot"], Order::Fixed);
    let mut character = runner().character;
    character.movement.speed = 0.0;
    let bot = scenario.bots.value.kinds[0].profile.as_mut();
    let bot = &mut bot.expect("the bot is known").value;
    bot.character.movement.speed = 0.0;
    bot.respawn_delay = Range::new(0.0, 0.0);
    bot.player_radius = 800.0;
    let map = &mut scenario.geometry.as_mut().expect("there is a map").value;
    let areas = &mut map.spawn_groups[0].areas;
    areas[0].size.y = 2000.0;
    let mut free = areas[0];
    free.position.y = 5000.0;
    map.player_spawns[0].position = areas[0].position;
    areas.push(free);
    scenario.player = Some(Sourced::unsourced(Player {
        character,
        weapons: Vec::new(),
        clear_view: None,
        possession: None,
    }));
    let scene = watch(&scenario, 400.0, Some(0.1));
    let moments = scene.tracks[0].chunks(NUMBERS);
    let sides = moments.filter(|moment| moment[0] >= 0.0);
    let sides: Vec<_> = sides.map(|moment| moment[2]).collect();
    let near = sides.iter().filter(|side| **side < 2500.0).count();
    let share = near as f64 / sides.len() as f64;
    assert!((share - 0.5).abs() < 0.05, "{share}");
}

/// Bots with a box around them can appear near each other if they are outside in one direction.
#[test]
fn boxes_keep_bots_apart() {
    for (width, is_apart) in [(600.0, true), (0.0, false)] {
        let mut scenario = scenario(3, &["Bot"], Order::Fixed);
        let bot = scenario.bots.value.kinds[0].profile.as_mut();
        let bot = &mut bot.expect("the bot is known").value;
        bot.free_radius = 5000.0;
        bot.free_box = Some([5000.0, width, 5000.0]);
        bot.character.hitbox.radius = 0.0;
        let scene = watch(&scenario, 0.1, None);
        let mut places: Vec<_> = scene.tracks.iter().map(|track| track[2]).collect();
        places.sort_by(f32::total_cmp);
        let gaps = places.windows(2).map(|pair| pair[1] - pair[0]);
        let least = gaps.fold(f32::INFINITY, f32::min);
        assert_eq!(least >= 600.0, is_apart, "{places:?}");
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

/// Bots that run to the same place push each other aside there if they block each other, and else meet in it.
#[test]
fn bots_block_each_other() {
    for blocks in [true, false] {
        let mut scenario = scenario(3, &["Bot"], Order::Fixed);
        let bot = scenario.bots.value.kinds[0].profile.as_mut();
        bot.expect("the bot is known").value.blocks = blocks;
        let scene = watch(&scenario, 6.0, None);
        let places = scene.tracks.iter().map(|track| {
            let last = &track[track.len() - NUMBERS..];
            [f64::from(last[1]), f64::from(last[2])]
        });
        let places: Vec<_> = places.collect();
        let far = |one: usize, other: usize| {
            let way = [0, 1].map(|axis| places[one][axis] - places[other][axis]);
            way[0].hypot(way[1])
        };
        let least = far(0, 1).min(far(0, 2)).min(far(1, 2));
        assert_eq!(least > 98.0, blocks, "{places:?}");
    }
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
        }));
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
