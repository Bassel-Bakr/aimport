//! Tests for bots that begin in the middle of their way (docs/porting-followup.md, C-051).

use super::*;
use crate::recorded::{read_weapon, scenario as sample};
use crate::spawn::samples::{kind, map};
use contracts::scenario::Sourced;
use contracts::scenario::map::{Area, SpawnGroup};
use contracts::scenario::profiles::{First, Flight, Half, Swing};
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::{Point, Rotation};

/// The first way of a bot to the side is a movement of its own, which lasts as long as that. The later one goes to the other side first, lasts as long as the run, and has whole ways. Its flight keeps its direction and its
/// first way with both, because it has a clock of its own. The bot begins where it did before. One that would turn around before it moves begins with the next way.
/// One that waits for a hit is led by its flight if nothing is in its way, so it needs no other movement.
#[test]
fn first_ways_are_movements_of_their_own() {
    let mut bot = kind("Bot", 0.0).profile.expect("it has one").value;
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
    scenario.geometry = Some(Sourced::unsourced(room.clone()));
    let waits = |scenario: &Scenario| {
        let mut waiting = scenario.clone();
        let bot = waiting.bots.value.kinds[0].profile.as_mut();
        bot.expect("it has one").value.waits = true;
        waiting
    };
    assert_eq!(settle(&waits(&scenario)), None);
    assert!(settle(&scenario).is_some());
    room.solids.push(Solid {
        shape: Shape::Box,
        position: Point::new(0.0, 0.0, 700.0),
        rotation: Rotation::default(),
        size: Point::new(4000.0, 4000.0, 100.0),
        surface: Surface::Wall,
    });
    scenario.geometry = Some(Sourced::unsourced(room));
    let new = settle(&scenario).expect("its first way is shorter");
    let bot = new.bots.value.kinds[0].profile.as_ref();
    let bot = &bot.expect("it has one").value;
    let patterns: Vec<_> = bot.patterns.iter().map(|pattern| &pattern.value).collect();
    let times = patterns.iter().map(|it| it.time.map(|time| time.mean()));
    assert_eq!(times.collect::<Vec<_>>(), [Some(0.65), Some(60.0)]);
    assert!(bot.patterns_in_order && patterns.iter().all(|it| it.turns));
    for (pattern, half) in patterns.into_iter().zip([Half::There, Half::Back]) {
        let starts = [pattern.first.sideways, pattern.first.upward];
        let halves = starts.map(|start| start.map(|it| it.half));
        assert_eq!(halves, [Some(half), Some(Half::There)]);
        let ways = [pattern.sideways, pattern.upward].map(|it| it.expect("it moves there"));
        for swing in ways {
            assert_eq!([swing.there.mean(), swing.back.mean()], [1.0, 1.0]);
        }
        let first = ways.map(|swing| swing.first.map(Range::mean));
        assert_eq!(first, [None, Some(0.5)]);
    }
    let map = &new.geometry.as_ref().expect("it has one").value;
    let place = map.spawn_groups[0].areas[0].position;
    assert_eq!(place, Point::new(0.0, 0.0, 500.0));
    assert_eq!(settle(&new), None);
    let mut soon = scenario;
    let bot = soon.bots.value.kinds[0].profile.as_mut();
    let own = &mut bot.expect("it has one").value.patterns[0].value;
    for swing in [&mut own.sideways, &mut own.upward].into_iter().flatten() {
        swing.first = Some(Range::new(0.1, 0.1));
    }
    let new = settle(&soon).expect("its first way is shorter");
    let bot = new.bots.value.kinds[0].profile.as_ref();
    let patterns = &bot.expect("it has one").value.patterns;
    let first = patterns[0].value.first;
    let halves = [first.sideways, first.upward].map(|start| start.map(|it| it.half));
    assert_eq!((patterns.len(), halves), (1, [Some(Half::Back); 2]));
}
