//! Tests for bots that each appear once.

use super::*;
use crate::recorded::{read_weapon, scenario as sample};
use crate::spawn::samples::{area, kind};
use contracts::scenario::map::{Harm, Spawn, SpawnGroup, Zone};
use geometry::space::Rotation;

/// Returns a scenario with bots `Foe` at places that never die, and as many `Food` as there are points for it, each with a single life. The points for either are on a line.
fn scenario(foes: usize, [points, food]: [usize; 2]) -> Scenario {
    let mut foe = kind("Foe", 0.0);
    let bot = &mut foe.profile.as_mut().expect("it has one").value;
    (bot.character.invincible, bot.scores) = (true, false);
    let mut target = kind("Food", 0.0);
    (foe.weight, target.weight) = (foes as f64, food as f64);
    foe.places = vec![1.0; foes];
    target.places = [vec![0.0; foes], vec![1.0; food]].concat();
    let bot = foe.profile.clone().expect("it has one").value;
    let mut scenario = sample(bot, read_weapon(Vec::new()).value);
    let bots = &mut scenario.bots.value;
    (bots.kinds, bots.count) = (vec![foe, target], (foes + food) as i32);
    scenario.bot_lives.value = [vec![0.0; foes], vec![1.0; food]].concat();
    let group = |name: &str, count: usize, height: f64| SpawnGroup {
        bots: vec![name.to_owned()],
        areas: (0..count)
            .map(|number| area(number as f64 * 1000.0, height, 0.0))
            .collect(),
        path: None,
    };
    scenario.geometry = Some(Sourced::unsourced(Map {
        spawn_groups: vec![group("Foe", points, 500.0), group("Food", food, 900.0)],
        ..Map::default()
    }));
    scenario
}

/// Returns the places of a scenario in which only invincible bots never die.
fn seats(scenario: &Scenario) -> Option<Seats> {
    seat([scenario; 2], |_| false)
}

/// Gives the places points as in the map of a scenario, and returns the height and the way along the line for those of each place, with what the report says.
fn given(scenario: &Scenario, seats: &Seats) -> (Vec<Vec<[i32; 2]>>, Vec<&'static str>) {
    let map = &scenario.geometry.as_ref().expect("it has one").value;
    let mut points = Points::default();
    for (group, number) in map.spawn_groups.iter().zip(1..) {
        for area in &group.areas {
            points.all.push(Spawn {
                position: area.position,
                ..Spawn::default()
            });
            points.places.push(area.position);
            points.groups.push(number);
            points.halves.push(50.0);
            points.stays.push(None);
        }
    }
    let (mut groups, mut reasons) = (vec![1, 2], Vec::new());
    seats.give(&mut points, &mut groups, &mut reasons);
    let own = |group: &i32| {
        let all = points.all.iter().zip(&points.groups);
        let own = all.filter(|(_, number)| *number == group);
        own.map(|(spawn, _)| [spawn.position.z as i32, spawn.position.x as i32])
            .collect()
    };
    (groups.iter().map(own).collect(), reasons)
}

/// Each place has a bot, a group and a point of its own, and nobody comes back as long as all of those are there that never die.
#[test]
fn everybody_has_a_point() {
    let scenario = scenario(2, [2, 3]);
    let seats = seats(&scenario).expect("it applies");
    assert_eq!(
        (seats.kinds.as_slice(), seats.staying),
        (&[0, 0, 1, 1, 1][..], 2)
    );
    let (points, reasons) = given(&scenario, &seats);
    let expected = [[500, 0], [500, 1000], [900, 0], [900, 1000], [900, 2000]];
    assert_eq!(points, expected.map(|it| vec![it]));
    assert!(reasons.is_empty(), "{reasons:?}");
    let names = ["Foe", "Food"].map(str::to_owned);
    let records = seats.records(&names);
    let value = |name: &str| records.iter().find(|(found, _)| *found == name);
    let value = |name| value(name).map(|(_, value)| value.clone());
    let list = ["Foe", "Foe", "Food", "Food", "Food"].map(FString::new);
    assert_eq!(value("Bots"), Some(Value::Strs(list.to_vec())));
    assert_eq!(value("BotsGroups"), Some(Value::Ints(vec![1, 2, 3, 4, 5])));
    assert_eq!(value("BotNumber"), Some(Value::Int(5)));
    assert_eq!(value("Spawn Bots Threshold"), Some(Value::Float(1.0)));
}

/// If all bots have one life, the threshold is 0, and the run is over by then.
#[test]
fn all_may_have_one_life() {
    let mut scenario = scenario(2, [2, 3]);
    let foe = &mut scenario.bots.value.kinds[0];
    foe.profile
        .as_mut()
        .expect("it has one")
        .value
        .character
        .invincible = false;
    assert_eq!(seats(&scenario), None);
    scenario.bot_lives.value = vec![1.0; 5];
    let seats = seats(&scenario).expect("it applies");
    assert_eq!((seats.staying, seats.threshold()), (0, 0));
}

/// A bot without a point of its own that would always be inside another one is left out, with its place among the lives, and the threshold counts those that are left.
#[test]
fn twins_are_left_out() {
    let scenario = scenario(4, [2, 3]);
    let seats = seats(&scenario).expect("it applies");
    assert_eq!((seats.twins.as_slice(), seats.staying), (&[2, 3][..], 2));
    let new = seats.free(&scenario);
    assert_eq!(new.bots.value.count, 5);
    assert_eq!(new.bot_lives.value, [0.0, 0.0, 1.0, 1.0, 1.0]);
    assert_eq!(new.bots.caveats, [TWINS]);
    let (points, reasons) = given(&scenario, &seats);
    assert!(points.iter().all(|own| own.len() == 1), "{points:?}");
    assert!(reasons.is_empty(), "{reasons:?}");
}

/// If the bots could get away from each other, all of them stay. Those without a point of their own have the points of their kind then, never one that another kind has, and the report says that two share one.
#[test]
fn others_share_a_point_of_their_kind() {
    let mut scenario = scenario(4, [2, 3]);
    let foe = &mut scenario.bots.value.kinds[0];
    foe.profile
        .as_mut()
        .expect("it has one")
        .value
        .character
        .knockback = 1.0;
    let map = &mut scenario.geometry.as_mut().expect("it has one").value;
    let common = map.spawn_groups[1].areas[0];
    map.spawn_groups[0].areas.push(common);
    let seats = seats(&scenario).expect("it applies");
    assert_eq!((seats.twins.as_slice(), seats.kinds.len()), (&[][..], 7));
    let (points, reasons) = given(&scenario, &seats);
    assert!(points.iter().all(|own| !own.is_empty()), "{points:?}");
    let [foes, food] = [points[..4].concat(), points[4..].concat()];
    assert!(foes.iter().all(|it| !food.contains(it)), "{points:?}");
    assert_eq!(reasons, [SHARED]);
}

/// Points that are left over are dealt out too, which the report says.
#[test]
fn chance_chooses_among_what_is_left() {
    let scenario = scenario(2, [5, 3]);
    let seats = seats(&scenario).expect("it applies");
    let (points, reasons) = given(&scenario, &seats);
    assert_eq!([points[0].len(), points[1].len()], [3, 2]);
    assert_eq!(reasons, [SHARES]);
}

/// Changes something about a scenario.
type Edit = fn(&mut Scenario);

/// It does not apply if somebody may come back, if more than one bot can be at a place, or if something else decides where or when they appear.
#[test]
fn others_come_back_as_before() {
    let changes: [Edit; 7] = [
        |it| it.bot_lives.value[4] = 2.0,
        |it| it.bot_lives.value[4] = 0.0,
        |it| it.bot_lives.value.clear(),
        |it| it.bots.value.kinds[0].places[1] = 0.0,
        |it| it.bots.value.kinds[1].places[0] = 1.0,
        |it| it.bots.value.order = Order::InTurn,
        |it| it.bots.value.together = true,
    ];
    for (number, change) in changes.iter().enumerate() {
        let mut scenario = scenario(2, [2, 3]);
        change(&mut scenario);
        assert_eq!(seats(&scenario), None, "{number}");
    }
}

/// A bot that survives the hit that ends the run never dies either, unless a zone can hurt it.
#[test]
fn who_ends_the_run_never_dies() {
    let mut scenario = scenario(2, [2, 3]);
    let foe = &mut scenario.bots.value.kinds[0];
    foe.profile
        .as_mut()
        .expect("it has one")
        .value
        .character
        .invincible = false;
    let found = |scenario: &Scenario| {
        let seats = seat([scenario; 2], |bot| !bot.scores);
        seats.map(|seats| seats.staying)
    };
    assert_eq!(found(&scenario), Some(2));
    let map = &mut scenario.geometry.as_mut().expect("it has one").value;
    map.zones.push(Zone {
        position: Point::default(),
        rotation: Rotation::default(),
        size: Point::new(1.0, 1.0, 1.0),
        effect: Effect::Hurt(Harm {
            damage: f64::INFINITY,
            pause: 0.0,
            spares_player: false,
        }),
    });
    assert_eq!(found(&scenario), None);
}
