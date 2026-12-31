//! Tests for the things of a map that do something to the player.

use super::*;
use crate::samples::{customs, map, runner, trap};
use crate::stage::containers::{Change, Cue};
use crate::stage::events::News;
use crate::zones::actor::Manner;
use crate::zones::hero::{Keys, Stand};
use contracts::scenario::Bots;
use contracts::scenario::map::{Map, Pad};
use contracts::scenario::profiles::{Bot, Pattern, Range};
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::Rotation;
use physics::heights::dice::Dice;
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

/// Lets a player come to rest at the only spawn point of a map with a container, and then do something. A wall may be 60 cm ahead of the player.
fn standing(
    container: Container,
    is_walled: bool,
    act: impl FnOnce(&mut Stage<Turning>, &mut Hero),
) {
    let mut map: Map = map(&[]);
    if is_walled {
        map.solids.push(Solid {
            shape: Shape::Box,
            position: Point::new(3110.0, 0.0, 500.0),
            rotation: Rotation::default(),
            size: Point::new(100.0, 1000.0, 1000.0),
            surface: Surface::Wall,
        });
    }
    let mut character = runner().character;
    (character.movement.speed, character.movement.gravity) = (400.0, 980.0);
    let obstacles = Obstacles::of(&map);
    let beat = SIMULATION.play.beat;
    let stand = Stand::new(&character, &map.player_spawns[0], (&map, &obstacles), beat);
    let (bots, mut rules) = (Bots::default(), customs(&map, 1, 0.0));
    rules.containers = vec![container];
    let manners = |_: &Bot, _: Option<&Pattern>| -> Manner<Turning> { unreachable!("no bot") };
    let mut stage = Stage::new(&bots, &[], &manners, (1, beat), false).ruled_by(&rules);
    stage.begin_clock(1.0);
    stage.fill(0.0, &mut ());
    act(&mut stage, &mut Hero::new(&stand));
}

/// Lets a second go by from a moment on, in which the player holds some keys and turns to a side all the time.
fn pass(stage: &mut Stage<Turning>, hero: &mut Hero, (start, spin): (f64, f64), keys: Keys) {
    let beat = SIMULATION.play.beat;
    for frame in 0..(1.0 / beat).round() as usize {
        let now = start + frame as f64 * beat;
        stage.glide();
        let yaw = spin * now;
        hero.step(Keys { yaw, ..keys }, now);
        stage.meet(hero, Came::Moved, now + beat);
        stage.end_moves();
    }
}

/// Where a trap is that nobody touches, and where one is whose side goes through a player at the only spawn point.
const PLACES: [Point; 2] = [
    Point::new(3080.0, 1000.0, 50.0),
    Point::new(3080.0, 0.0, 50.0),
];

/// A container that moves onto a player does nothing before the player moves, and turning the view is no movement (0x142e8bf3d to 0x142e8bf41, 0x142bac46e to 0x142bac499, 0x142b8fdb1).
#[test]
fn traps_only_notice_players_who_move() {
    for (ends_run, spin) in [(false, 0.0), (false, 3.0), (true, 0.0), (true, 3.0)] {
        standing(trap(PLACES, ends_run), false, |stage, hero| {
            pass(stage, hero, (0.0, spin), Keys::default());
            stage.notice(News::Kills(1), 1.0);
            pass(stage, hero, (1.0, spin), Keys::default());
            assert_eq!(
                (hero.falls, stage.is_over()),
                (0, false),
                "{ends_run} {spin}"
            );
            pass(stage, hero, (2.0, spin), ahead());
            assert_eq!((hero.falls > 0, stage.is_over()), (!ends_run, ends_run));
        });
    }
}

/// A player whom a wall holds where they are does not move either, whatever keys they hold (0x142b8fd81, 0x142bb1d0b).
#[test]
fn traps_do_not_notice_players_at_a_wall() {
    standing(trap(PLACES, false), true, |stage, hero| {
        pass(stage, hero, (0.0, 0.0), ahead());
        let before = hero.middle();
        assert!(before.x > 3005.0, "{before:?}");
        stage.notice(News::Kills(1), 1.0);
        pass(stage, hero, (1.0, 0.0), ahead());
        assert_eq!((hero.falls, hero.middle()), (0, before));
        let back = Keys {
            ways: [-1.0, 0.0],
            ..Keys::default()
        };
        pass(stage, hero, (2.0, 0.0), back);
        assert!(hero.falls > 0);
    });
}

/// A hidden container that appears around a player does nothing before the player moves (`Container` 3743 to 3980, 0x142b9bbd0).
#[test]
fn traps_that_appear_only_notice_players_who_move() {
    let mut container = trap([PLACES[1]; 2], false);
    container.change = Some(Change::Toggle { stays: false });
    container.cue = Some(Cue::Timer {
        time: 0.1,
        delay: 0.0,
        chance: 1.0,
    });
    standing(container, false, |stage, hero| {
        let change = |stage: &mut Stage<Turning>, now: f64| {
            stage
                .containers
                .tick(stage.changing(), 0, now, &mut Dice(1));
            stage
                .containers
                .fields(stage.changing())
                .next()
                .and_then(|(field, _)| field)
                .is_some()
        };
        assert!(!change(stage, 0.15));
        pass(stage, hero, (1.0, 0.0), Keys::default());
        assert!(change(stage, 0.25));
        pass(stage, hero, (2.0, 0.0), Keys::default());
        assert_eq!(hero.falls, 0);
        pass(stage, hero, (3.0, 0.0), ahead());
        assert!(hero.falls > 0);
    });
}
