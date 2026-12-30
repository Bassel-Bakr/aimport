//! Tests for bots that fly straight on (docs/porting-followup.md, C-042).

use super::*;
use crate::recorded::{read_weapon, scenario as sample};
use crate::spawn::samples::{kind, map};
use contracts::scenario::Sourced;
use contracts::scenario::map::{Area, SpawnGroup};
use contracts::scenario::profiles::Pattern;
use geometry::space::Point;

/// Returns the bot of a scenario after it is settled, if that changes it. It is changed before and appears with its middle at a height above a floor.
fn settled(height: f64, change: impl Fn(&mut Bot)) -> Option<Bot> {
    let mut bot = kind("Bot", 0.0).profile.expect("it has one").value;
    let movement = &mut bot.character.movement;
    (movement.speed, movement.acceleration) = (300.0, 100_000.0);
    movement.first_step = Some(0.004);
    bot.patterns = vec![Sourced::unsourced(Pattern {
        sideways: Some(Swing {
            there: Range::new(0.5, 1.0),
            back: Range::new(0.5, 1.0),
            ..Swing::default()
        }),
        distance: Some(Range::new(0.0, 1000.0)),
        ..Pattern::default()
    })];
    change(&mut bot);
    let mut scenario = sample(bot, read_weapon(Vec::new()).value);
    scenario.time_limit.value = 60.0;
    scenario.time_scale.value = 1.0;
    let mut room = map(2000.0, &[100.0]);
    room.spawn_groups = vec![SpawnGroup {
        bots: vec![scenario.bots.value.kinds[0].name.clone()],
        areas: vec![Area {
            position: Point::new(0.0, 0.0, height),
            ..Area::default()
        }],
        path: None,
    }];
    scenario.geometry = Some(Sourced::unsourced(room));
    let mut new = settle(&scenario)?;
    new.bots.value.kinds.remove(0).profile.map(|bot| bot.value)
}

/// A bot without any force in the air keeps its first direction and looks where it looked as it appeared.
#[test]
fn loose_bots_hold_their_first_key() {
    let bot = settled(1000.0, |_| {}).expect("nothing steers it");
    assert_eq!(bot.character.movement.air_control, 1.0);
    assert_eq!(bot.character.movement.speed, 300.0);
    assert!(bot.keeps_view);
    let pattern = &bot.patterns[0].value;
    assert_eq!(pattern.distance, None);
    let swing = pattern.sideways.expect("it goes to its side");
    assert_eq!([swing.there.min, swing.back.min], [60.0; 2]);
}

/// A gravity that does not lead it to the floor in a run changes nothing.
#[test]
fn slow_falls_are_none() {
    let with = |gravity: f64| settled(1000.0, |bot| bot.character.movement.gravity = gravity);
    assert!(with(0.1).is_some());
    assert!(with(1.0).is_none());
}

/// Its speed is what it gains in a single frame.
#[test]
fn slow_bots_only_get_the_speed_of_a_frame() {
    let slow = |bot: &mut Bot| bot.character.movement.acceleration = 2500.0;
    let bot = settled(1000.0, slow).expect("nothing steers it");
    assert_eq!(bot.character.movement.speed, 10.0);
}

/// One that stands on a floor walks, one with control, friction or gravity in the air has a force, and some games do not let any walk in the air.
#[test]
fn all_others_move_as_before() {
    assert!(settled(75.0, |bot| bot.character.hitbox.height = 150.0).is_none());
    let changes: [fn(&mut Movement); 4] = [
        |it| it.first_step = None,
        |it| it.air_control = 0.1,
        |it| it.air_friction = 1.0,
        |it| it.gravity = 980.0,
    ];
    for change in changes {
        assert!(settled(1000.0, |bot| change(&mut bot.character.movement)).is_none());
    }
}
