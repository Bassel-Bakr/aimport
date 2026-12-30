//! Tests for domes that become balls or plates.

use super::*;
use crate::common::hole::box_solid;
use crate::map::write::blocks;
use geometry::maths::Maths;
use geometry::space::Rotation;

/// Returns a dome on a place, with half of its width and its height.
fn dome(foot: Point, radius: f64, height: f64, surface: Surface) -> Solid {
    Solid {
        shape: Shape::Dome(0.9),
        position: foot + Point::new(0.0, 0.0, height / 2.0),
        rotation: Rotation::default(),
        size: Point::new(2.0 * radius, 2.0 * radius, height),
        surface,
    }
}

/// Returns a closed room between -1000 and 1000 with some more solids in it.
fn room(more: Vec<Solid>) -> Map {
    let walls = [0, 1, 2].into_iter().flat_map(|axis| {
        [-1050.0, 1050.0].map(|far| {
            let (mut place, mut size) = ([0.0; 3], [2200.0; 3]);
            (place[axis], size[axis]) = (far, 100.0);
            box_solid(place.into(), size.into(), Surface::Wall)
        })
    });
    Map {
        solids: walls.chain(more).collect(),
        ..Map::default()
    }
}

/// Rounds a map in which the player stands somewhere, and a bot flies about.
fn rounded(map: &Map, player: Point) -> (Map, Domes) {
    round(map.clone(), |_| Starts {
        player,
        walks: false,
        movers: vec![Point::new(700.0, 0.0, 500.0)],
        others: Vec::new(),
    })
}

/// A dome on the floor is a ball that is half in the floor, and the invisible dome around it is gone.
#[test]
fn bumps_are_balls() {
    let foot = Point::new(0.0, 0.0, -1000.0);
    let bump = |surface| dome(foot, 600.0, 200.0, surface);
    let map = room(vec![bump(Surface::Wall), bump(Surface::CharacterClip)]);
    let (new, domes) = rounded(&map, Point::new(-700.0, 0.0, 0.0));
    assert_eq!(
        domes,
        Domes {
            balls: 1,
            plates: 0
        }
    );
    let ball = new.solids.last().expect("it is there");
    assert_eq!(new.solids.len(), 7);
    assert_eq!((&ball.shape, ball.position), (&Shape::Ball, foot));
    assert_eq!(ball.size, Point::new(1200.0, 1200.0, 400.0));
}

/// A dome hangs from the ceiling in the same way.
#[test]
fn hanging_domes_are_balls() {
    let mut bump = dome(Point::default(), 600.0, 200.0, Surface::Wall);
    bump.rotation = Rotation::from_degrees(180.0, 0.0, 0.0);
    bump.position = Point::new(0.0, 0.0, 900.0);
    let (new, domes) = rounded(&room(vec![bump]), Point::new(-700.0, 0.0, 0.0));
    assert_eq!(
        domes,
        Domes {
            balls: 1,
            plates: 0
        }
    );
    let ball = new.solids.last().expect("it is there");
    let place = Point::new(0.0, 0.0, 1000.0);
    assert!((ball.position - place).length() < 1e-9, "{ball:?}");
}

/// A dome is no ball if somebody is inside, or if its other half would be in the room.
#[test]
fn other_domes_stay_hollow() {
    let around = dome(
        Point::new(-700.0, 0.0, -1000.0),
        250.0,
        1500.0,
        Surface::Wall,
    );
    let above = dome(Point::new(0.0, 0.0, 0.0), 300.0, 200.0, Surface::Wall);
    for solid in [around, above] {
        let map = room(vec![solid]);
        let (new, domes) = rounded(&map, Point::new(-700.0, 0.0, -800.0));
        assert_eq!(
            domes,
            Domes {
                balls: 0,
                plates: 1
            }
        );
        assert_eq!(new, map);
    }
}

/// Invisible domes alone stay, and nobody looks around for them.
#[test]
fn invisible_domes_stay() {
    let map = room(vec![dome(
        Point::default(),
        300.0,
        200.0,
        Surface::CharacterClip,
    )]);
    let (new, domes) = round(map.clone(), |_| unreachable!("nobody looks around"));
    assert_eq!((new, domes), (map, Domes::default()));
}

/// The plates of a dome are nearly as high as the dome everywhere. Inside, the top of the dome is flat and that of its plates is not. Outside, the plates of a
/// flat dome lie aslant in its wall, so their ends stick out by up to 4.4% of its height. With 6 rings of 16 plates, that was 4.2%.
#[test]
fn plates_follow_the_dome() {
    for (radius, height) in [(500.0, 500.0), (1000.0, 250.0)] {
        for surface in [Surface::Wall, Surface::CharacterClip] {
            let dome = dome(Point::default(), radius, height, surface);
            let map = Map {
                solids: vec![dome.clone()],
                ..Map::default()
            };
            let (walls, invisible) = blocks(&map);
            let plates = [&walls[..], &invisible].concat();
            let kind = if surface == Surface::Wall {
                crate::common::blocks::CUBE
            } else {
                crate::common::blocks::INVISIBLE
            };
            let plates: Vec<_> = plates.iter().map(|plate| kind.solid(plate)).collect();
            let [old, new] = [Obstacles::new([&dome]), Obstacles::new(&plates)];
            let mut worst = [0.0_f64; 2];
            for step in 0..40 {
                let (sin, cos) = (f64::from(step) * 0.7).sine_cosine();
                let far = radius * f64::from(step) / 50.0;
                let [old, new] = [&old, &new].map(|it| it.column(far * cos, far * sin));
                let ends = |ranges: &[contracts::scenario::profiles::Range]| {
                    let last = ranges.last().expect("it is there");
                    [last.min, last.max]
                };
                let [old, new] = [ends(&old), ends(&new)];
                worst = [0, 1].map(|end| worst[end].max((old[end] - new[end]).abs()));
            }
            let [inside, outside] = worst.map(|step| step / height);
            assert!(
                inside < 0.07 && outside < 0.045,
                "{radius} {height} {inside} {outside}"
            );
        }
    }
}
