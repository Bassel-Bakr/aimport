//! Tests for bots that begin in the middle of their way (docs/porting-followup.md, C-051).

use super::*;
use crate::recorded::{read_weapon, scenario as sample};
use crate::spawn::samples::{kind, map};
use contracts::scenario::Sourced;
use contracts::scenario::map::SpawnGroup;
use contracts::scenario::profiles::{First, Flight, Range};

/// Returns the pattern and the place of a bot with this much health after it is settled. It begins at 0, 0, 500 with a first way of 0.5 s to its left and up, and later ones of 1 s at 300
/// and 400 cm/s.
fn settled(health: f64) -> (Pattern, Point) {
    let mut bot = kind("Bot", 0.0).profile.expect("it has one").value;
    bot.character.health = health;
    bot.keeps_view = true;
    bot.character.movement.speed = 300.0;
    bot.character.movement.flight = Some(Flight {
        up_speed: 400.0,
        down_speed: 400.0,
        ..Flight::default()
    });
    let swing = Some(Swing {
        there: Range::new(1.0, 1.0),
        back: Range::new(1.0, 1.0),
        first: Some(Range::new(0.5, 0.5)),
        ..Swing::default()
    });
    let start = Some(Start {
        half: Half::There,
        returns: true,
    });
    bot.patterns = vec![Sourced::unsourced(Pattern {
        sideways: swing,
        upward: swing,
        slope: Some(Half::There),
        first: First {
            sideways: start,
            upward: start,
            ..First::default()
        },
        ..Pattern::default()
    })];
    let mut scenario = sample(
        bot,
        read_weapon(vec![("BodyDamage", crate::file::parts::number(10.0))]).value,
    );
    scenario.time_limit.value = 60.0;
    scenario.time_scale.value = 1.0;
    let mut room = map(2000.0, &[100.0]);
    room.spawn_groups = vec![SpawnGroup {
        bots: vec![scenario.bots.value.kinds[0].name.clone()],
        areas: vec![Area {
            position: Point::new(0.0, 0.0, 500.0),
            ..Area::default()
        }],
        path: None,
    }];
    scenario.geometry = Some(Sourced::unsourced(room));
    let new = settle(&scenario).expect("its first way is shorter");
    let bot = new.bots.value.kinds[0].profile.as_ref();
    let pattern = bot.expect("it has one").value.patterns[0].value.clone();
    let map = &new.geometry.as_ref().expect("it has one").value;
    (pattern, map.spawn_groups[0].areas[0].position)
}

/// One that dies at the first hit gets the time of its first way, and stays where it begins.
#[test]
fn short_lives_get_the_first_way() {
    let (pattern, place) = settled(1.0);
    for swing in [pattern.sideways, pattern.upward] {
        let swing = swing.expect("it moves there");
        assert_eq!([swing.there.mean(), swing.back.mean()], [0.5, 1.0]);
        assert_eq!(swing.first, None);
    }
    assert_eq!(place, Point::new(0.0, 0.0, 500.0));
}

/// One that lives long begins at the end from which its first way is a whole one: to its right and down.
#[test]
fn long_lives_begin_at_the_end() {
    let (pattern, place) = settled(1e9);
    let swing = pattern.sideways.expect("it moves there");
    assert_eq!([swing.there.mean(), swing.back.mean()], [1.0, 1.0]);
    assert_eq!(place, Point::new(0.0, 150.0, 300.0));
}
