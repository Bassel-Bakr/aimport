//! Tests for the room at the ends of teleporters. The game only moves a body that has room there (0x142a4cd20 and 0x142d53320).

use super::*;
use contracts::scenario::map::Zone;
use contracts::scenario::profiles::Character;
use geometry::space::Rotation;
use physics::heights::pushed::samples::sphere;
use simulation::zones::Fate;

/// Half of the height of the player in the source.
const HALF: f64 = 150.0;

/// Where the feet of that player get.
const END: Point = Point::new(3000.0, 500.0, 100.0);

/// Builds a map with a floor, and a teleporter that leads between four walls. These are so far away from the place where it leads.
fn shaft(way: f64, surface: Surface) -> Map {
    let thick = 10.0;
    let far = way + thick / 2.0;
    let long = 2.0 * (way + thick);
    let sides = [(-far, 0.0), (far, 0.0), (0.0, -far), (0.0, far)];
    let walls = sides.map(|(x, y)| {
        let size = if y == 0.0 {
            Point::new(thick, long, 900.0)
        } else {
            Point::new(long, thick, 900.0)
        };
        box_solid(END + Point::new(x, y, 450.0), size, surface)
    });
    let floor = box_solid(
        Point::new(0.0, 0.0, 50.0),
        Point::new(9000.0, 9000.0, 100.0),
        Surface::Wall,
    );
    let passage = Passage {
        place: END,
        rise: 0.5,
        rotation: Rotation::default(),
        delay: 0.0,
    };
    Map {
        solids: [floor].into_iter().chain(walls).collect(),
        zones: vec![Zone {
            position: Point::new(0.0, 0.0, 200.0),
            rotation: Rotation::default(),
            size: Point::new(100.0, 100.0, 100.0),
            effect: Effect::Move(passage),
        }],
        ..Map::default()
    }
}

/// Returns the player of the source, who is 4 cm wide.
fn player() -> Character {
    let mut player = sphere().character;
    player.hitbox.radius = 2.0;
    player.hitbox.height = 2.0 * HALF;
    player
}

/// Finds the ends without room in a map for a player who can walk, and the reasons for that.
fn found(map: &Map) -> (Vec<Arrival>, Vec<&'static str>) {
    let (character, fate, mut reasons) = (player(), Fate::default(), Vec::new());
    let visitor = Visitor {
        character: &character,
        fate: &fate,
        walks: true,
        rise: AIMBEAST.common_bodies.half_player - HALF,
        exits: Vec::new(),
    };
    let all = arrivals([map, map], &visitor, &Obstacles::of(map), &mut reasons);
    (all, reasons)
}

/// Returns a body of the new player.
fn body(middle: Point) -> Capsule {
    let bodies = &AIMBEAST.common_bodies;
    Capsule::upright(middle, [bodies.player_radius, bodies.half_player])
}

/// Invisible walls that hold a narrow player get as much farther away as the new body is wider. So the game moves it there, and it can go as far to each side as the old one.
#[test]
fn invisible_shafts_get_wider() {
    let map = shaft(12.0, Surface::CharacterClip);
    let (all, reasons) = found(&map);
    let [arrival] = &all[..] else {
        panic!("there is one: {all:?}");
    };
    assert_eq!(reasons, [WIDENED]);
    let solids = [&map.solids[0]].into_iter().chain(&arrival.walls);
    let new = Obstacles::new(solids);
    let step = new.free_step(&body(arrival.place), (&[], &[]), false);
    assert_eq!(step, Some(Point::default()));
    let feet = arrival.place.z - AIMBEAST.common_bodies.half_player - END.z;
    assert!((0.0..=AIMBEAST.common_room.gap).contains(&feet), "{feet}");
    for side in [
        Point::new(1.0, 0.0, 0.0),
        Point::new(-1.0, 0.0, 0.0),
        Point::new(0.0, 1.0, 0.0),
        Point::new(0.0, -1.0, 0.0),
    ] {
        let way = new.way(arrival.place, side).expect("a wall is there");
        let free = way - AIMBEAST.common_bodies.player_radius;
        assert!(
            (free - 10.0 - AIMBEAST.common_room.gap).abs() < 1e-6,
            "{free}"
        );
    }
}

/// Nothing changes where the new body has room, and nothing can be done if everybody sees what is in its way, which the report says.
#[test]
fn other_ends_stay_as_they_are() {
    let (wide, reasons) = found(&shaft(60.0, Surface::CharacterClip));
    assert!(wide.is_empty() && reasons.is_empty(), "{reasons:?}");
    let (closed, reasons) = found(&shaft(12.0, Surface::Wall));
    assert!(closed.is_empty());
    assert_eq!(reasons, [CLOSED]);
}
