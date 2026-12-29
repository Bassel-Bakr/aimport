//! Tests for new zones.

use super::*;
use crate::file::format;
use crate::read::map as maps;
use contracts::scenario::profiles::Range;

/// A player and a bot.
const FRAMES: [Frame; 2] = [
    Frame {
        half: 85.0,
        gravity: 1200.0,
        moves: true,
    },
    Frame {
        half: 85.0,
        gravity: 0.0,
        moves: true,
    },
];

/// Builds a zone that is turned around all axes.
fn zone(effect: Effect) -> Zone {
    Zone {
        position: Point::new(300.0, -200.0, 500.0),
        rotation: Rotation::from_degrees(25.0, -35.0, 50.0),
        size: Point::new(400.0, 300.0, 20.0),
        effect,
    }
}

/// Writes zones and reads them again.
fn round(zones: &[Zone], frames: &[Frame]) -> (Vec<Zone>, Vec<&'static str>) {
    let mut reasons = Vec::new();
    let objects = write(zones, frames, &mut reasons);
    let text = json!({"objects": objects, "version": "1.0.0"}).to_string();
    let layout = maps::read(&format::Map::Json(text.into()), 1.0, "");
    (layout.zones, reasons)
}

/// Zones stay the same.
#[test]
fn zones_are_kept() {
    let harm = |damage| {
        Effect::Hurt(Harm {
            damage,
            pause: 0.5,
            spares_player: false,
        })
    };
    let zones = [
        harm(f64::INFINITY),
        harm(25.0),
        Effect::Throw(Point::new(100.0, 200.0, 900.0)),
        Effect::Move(Passage {
            place: Point::new(-100.0, 20.0, 30.0),
            rise: 1.0,
            rotation: Rotation::from_degrees(0.0, 0.0, 90.0),
            delay: 2.5,
        }),
    ];
    let zones = zones.map(zone);
    let (found, reasons) = round(&zones, &FRAMES);
    assert_eq!(reasons, [""; 0]);
    assert_eq!(found.len(), zones.len());
    for (found, zone) in found.iter().zip(&zones) {
        assert!((found.position - zone.position).length() < 1e-3);
        assert!((found.size - zone.size).length() < 1e-3);
        match (found.effect, zone.effect) {
            (Effect::Move(found), Effect::Move(passage)) => {
                assert!((found.place - passage.place).length() < 1e-3);
                assert_eq!((found.rise, found.delay), (passage.rise, passage.delay));
            }
            (found, effect) => assert_eq!(found, effect),
        }
    }
}

/// A launch pad gives the player who stands in it the same speed, and a teleporter from a game
/// without such a rise puts the player at the same place.
#[test]
fn launches_become_throws() {
    let way = Point::new(0.6, 0.0, 0.8);
    let launch = |way| {
        let speed = Range::new(1000.0, 1000.0);
        zone(Effect::Launch(Launch { way, speed }))
    };
    let pad = launch(way);
    let (found, reasons) = round(std::slice::from_ref(&pad), &FRAMES);
    assert_eq!(reasons, [OTHERS]);
    let middle = pad.position + Point::new(0.0, 0.0, 85.0 - pad.height() / 2.0);
    let speed = found[0]
        .effect
        .speed(middle, FRAMES[0].gravity)
        .expect("it throws");
    assert!((speed - way * 1000.0).length() < 0.01, "{speed:?}");
    for (way, frames) in [(way * -1.0, &FRAMES[..1]), (way, &FRAMES[1..])] {
        let (found, reasons) = round(&[launch(way)], frames);
        assert_eq!((found.len(), reasons), (0, vec![NO_THROW]));
    }
    let passage = Passage {
        place: Point::new(5.0, 6.0, 700.0),
        rise: 0.0,
        rotation: Rotation::default(),
        delay: 0.0,
    };
    let (found, reasons) = round(&[zone(Effect::Move(passage))], &FRAMES);
    assert_eq!(reasons, [""; 0]);
    let Effect::Move(passage) = found[0].effect else {
        panic!("it moves characters");
    };
    assert_eq!(passage.place, Point::new(5.0, 6.0, 530.0));
}

/// If the player stands still, a launch pad gives the bot its speed, although the player falls more slowly.
#[test]
fn launches_count_who_gets_there() {
    let way = Point::new(0.6, 0.0, 0.8);
    let speed = Range::new(1000.0, 1000.0);
    let pad = zone(Effect::Launch(Launch { way, speed }));
    let [player, _] = FRAMES;
    let frames = [
        Frame {
            moves: false,
            ..player
        },
        Frame {
            gravity: 2.0 * player.gravity,
            ..player
        },
    ];
    let (found, reasons) = round(std::slice::from_ref(&pad), &frames);
    assert_eq!(reasons, [""; 0]);
    let middle = pad.position + Point::new(0.0, 0.0, 85.0 - pad.height() / 2.0);
    let speed = found[0].effect.speed(middle, frames[1].gravity);
    let speed = speed.expect("it throws");
    assert!((speed - way * 1000.0).length() < 0.01, "{speed:?}");
}
