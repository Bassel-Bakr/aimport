//! Tests of where characters appear, against the code of the game (docs/porting-followup.md, C-107).

use super::*;
use geometry::space::Rotation;

/// Who looks for a place.
const GUEST: Guest = Guest {
    name: "Me",
    team: 0,
};

/// How often a place is drawn to see how likely it is.
const DRAWS: u32 = 4000;

/// Returns a place at a point along both level axes, with the same length along each axis, or none if it is a point.
fn place([x, y]: [f64; 2], size: f64) -> Place {
    Place {
        area: Area {
            position: Point::new(x, y, 0.0),
            rotation: Rotation::default(),
            turn: Rotation::default(),
            size: Point::new(size, size, size),
            spread: Point::default(),
            step: Point::default(),
            weight: 1.0,
        },
        is_volume: size > 0.0,
        view: [0.0; 3],
        teams: u8::MAX,
        names: None,
        weight: 1.0,
    }
}

/// Returns a ball around a character at such a point.
fn ball([x, y]: [f64; 2], radius: f64) -> Ball {
    Ball {
        middle: Point::new(x, y, 0.0),
        radius,
    }
}

/// Bots appear out of the view of the player or farther away than it reaches, or only in it or farther away if it is inverted (0x14111a7a0). If no place is
/// so, any that is away from others counts, and then any at all (0x141068ac0).
#[test]
fn points_count_by_how_good_they_are() {
    let [ahead, aside, away] = [[500.0, 0.0], [0.0, 500.0], [2000.0, 0.0]];
    for (points, is_inverted, taken, expected) in [
        (vec![ahead, aside], false, None, 1),
        (vec![ahead, away], false, None, 1),
        (vec![ahead, aside], true, None, 0),
        (vec![aside, away], true, None, 1),
        (vec![ahead], false, None, 0),
        (vec![ahead, aside], false, Some(aside), 0),
        (vec![ahead], false, Some(ahead), 0),
    ] {
        let watch = Watch {
            place: Point::default(),
            view: [0.0; 3],
            angle: 45.0,
            distance: 1000.0,
            is_inverted,
        };
        let places: Vec<_> = points.iter().map(|point| place(*point, 0.0)).collect();
        let balls: Vec<_> = taken.iter().map(|point| ball(*point, 100.0)).collect();
        for seed in 0..20 {
            let chosen =
                Search::default().choose(&places, &GUEST, (&balls, Some(&watch)), &mut Dice(seed));
            assert_eq!(
                chosen,
                Some((expected, places[expected].area.position)),
                "{points:?} {is_inverted} {taken:?}"
            );
        }
    }
}

/// A volume of which only a part is free is drawn as often as one that is free, because the whole weight of a place counts (+0x24c in 0x141068ac0). In it,
/// nobody appears in the ball around somebody else (0x14111be00). The bound is four standard deviations of so many draws.
#[test]
fn volumes_with_a_free_part_stay_as_likely() {
    let places = [place([0.0, 0.0], 400.0), place([5000.0, 0.0], 400.0)];
    let other = ball([200.0, 0.0], 200.0);
    let mut dice = Dice(1);
    let mut count = 0;
    for _ in 0..DRAWS {
        let (index, point) = Search::default()
            .choose(&places, &GUEST, (&[other], None), &mut dice)
            .expect("a place is free");
        assert!((point - other.middle).length() > other.radius, "{point:?}");
        count += u32::from(index == 0);
    }
    let bound = 4.0 * (f64::from(DRAWS) / 4.0).sqrt();
    assert!(
        (f64::from(count) - f64::from(DRAWS) / 2.0).abs() < bound,
        "{count}"
    );
}

/// A volume without any free part only counts if no other place is free (0x141068ac0).
#[test]
fn full_volumes_come_last() {
    let places = [place([0.0, 0.0], 400.0), place([5000.0, 0.0], 400.0)];
    let mut dice = Dice(1);
    for _ in 0..100 {
        let mut draw = |places: &[Place]| {
            Search::default()
                .choose(
                    places,
                    &GUEST,
                    (&[ball([0.0, 0.0], 1000.0)], None),
                    &mut dice,
                )
                .map(|(index, _)| index)
        };
        assert_eq!([draw(&places), draw(&places[..1])], [Some(1), Some(0)]);
    }
}
