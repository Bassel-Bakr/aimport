//! Tests for the things of a map that do something to the player.

use super::*;
use crate::samples::{customs, map, runner};
use crate::zones::actor::Manner;
use crate::zones::hero::{Keys, Stand};
use contracts::scenario::Bots;
use contracts::scenario::map::{Map, Pad};
use contracts::scenario::profiles::{Bot, Pattern, Range};
use geometry::space::Rotation;
use physics::obstacles::Obstacles;
use physics::walls::Turning;

/// The speed with which the launch pad throws.
const THROW: f64 = 500.0;

/// Lets a player with 100 health begin at the only spawn point, in a launch pad, walk away from it for a second without touching anything, and then do something. The player may come back there
/// after a death, and a death may end the run.
fn wounded([is_rooted, dies_once]: [bool; 2], act: impl FnOnce(&mut Stage<Turning>, &mut Hero)) {
    let pad = Pad {
        rotation: Rotation::default(),
        direction: Rotation::default(),
        speed: Range::new(THROW, THROW),
        angles: [Range::default(); 2],
        push: None,
    };
    let map: Map = map(&[(Point::new(3000.0, 0.0, 50.0), Effect::Pad(pad))]);
    let mut character = runner().character;
    (character.health, character.invincible) = (100.0, false);
    (character.movement.speed, character.movement.gravity) = (400.0, 980.0);
    let obstacles = Obstacles::of(&map);
    let beat = SIMULATION.play.beat;
    let spawn = &map.player_spawns[0];
    let stand = Stand::new(&character, spawn, (&map, &obstacles), beat);
    let stand = if is_rooted { stand } else { stand.staying() };
    let (bots, mut rules) = (Bots::default(), customs(&map, 1, 0.0));
    rules.end.dies_once = dies_once;
    let manners = |_: &Bot, _: Option<&Pattern>| -> Manner<Turning> { unreachable!("no bot") };
    let mut stage = Stage::new(&bots, &[], &manners, (1, beat), false).ruled_by(&rules);
    stage.begin_clock(1.0);
    let mut hero = Hero::new(&stand);
    for frame in 0..(1.0 / beat).round() as usize {
        hero.step(ahead(), frame as f64 * beat);
    }
    assert!(hero.middle().x > 3300.0, "{:?}", hero.middle());
    act(&mut stage, &mut hero);
}

/// Returns the key ahead.
fn ahead() -> Keys {
    Keys {
        ways: [1.0, 0.0],
        ..Keys::default()
    }
}

/// A launch pad at the place of a new life throws the player within the hit that killed them (`AB_C_Trainer` 66240 and 66788).
#[test]
fn pads_throw_the_player_within_a_deadly_hit() {
    wounded([true, false], |stage, hero| {
        hero.shove(Point::new(0.0, 300.0, 0.0));
        assert!(stage.hurt(hero, 1000.0));
        hero.step(Keys::default(), 1.0);
        let speed = hero.speed();
        assert!(speed.z > THROW * 0.9 && speed.y == 0.0, "{speed:?}");
    });
}

/// The push of the hit comes after that throw and takes its place. The player touches the pad since the hit, so it does not throw them in the next frame either (`AB_M_BOT` 1799 and
/// 2065, 0x1429fd730).
#[test]
fn pushes_of_a_deadly_hit_come_after_pads() {
    wounded([true, false], |stage, hero| {
        assert!(stage.hurt(hero, 1000.0));
        hero.shove(Point::new(0.0, 300.0, 0.0));
        for frame in 0..5 {
            let now = 1.0 + f64::from(frame) * SIMULATION.play.beat;
            hero.step(Keys::default(), now);
            stage.meet(hero, Came::Moved, now + SIMULATION.play.beat);
            let speed = hero.speed();
            assert!(speed.z <= 0.0 && speed.y > 100.0, "{frame}: {speed:?}");
        }
    });
}

/// With `END SESSION`, a deadly hit ends the run where the player is. Nobody comes to a spawn point, so no pad throws them, but they have all health again (`AB_C_Trainer` 65065 to
/// 65101).
#[test]
fn deaths_that_end_the_run_lead_nowhere() {
    wounded([true, true], |stage, hero| {
        let before = (hero.middle(), hero.speed());
        assert!(!stage.hurt(hero, 30.0) && stage.hurt(hero, 1000.0));
        assert_eq!((hero.middle(), hero.speed()), before);
        assert_eq!((hero.health(), hero.deaths, hero.falls), (1.0, 1, 0));
        stage.look_at_deaths(hero.deaths - hero.falls);
        assert!(stage.is_over());
    });
}

/// In a map without a spawn point, a death by a hit gives health back, and one in a box does not even do that. Neither moves nor stops the player, nor does the pad throw
/// them (`AB_C_Trainer` 64898, 64912, 65349 and 65963).
#[test]
fn deaths_without_a_spawn_point_lead_nowhere() {
    wounded([false, false], |stage, hero| {
        let before = (hero.middle(), hero.speed());
        assert!(stage.hurt(hero, 1000.0));
        assert_eq!((hero.middle(), hero.speed()), before);
        assert_eq!((hero.health(), hero.deaths), (1.0, 1));
        assert!(!stage.hurt(hero, 30.0) && !hero.fall(1.0));
        assert_eq!((hero.middle(), hero.speed()), before);
        assert!((hero.health() - 0.7).abs() < 1e-6);
        assert_eq!((hero.deaths, hero.falls), (2, 1));
    });
}
