//! Tests for bots that never touch anything on their way to and fro.

use super::*;
use crate::spawn::samples::kind;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{First, Flight, Pattern, WallTurn};
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::Rotation;

/// Returns a bot that flies to its left and up for a second, and back for two of them, and so on. It gets at most 100 cm to each side from its start then, and 200 cm up and down.
fn bot() -> Bot {
    let mut bot = kind("Bot", 0.0).profile.expect("it has one").value;
    (
        bot.character.movement.speed,
        bot.character.movement.acceleration,
    ) = (100.0, 1e9);
    bot.character.movement.flight = Some(Flight {
        up_speed: 200.0,
        down_speed: 200.0,
        up_acceleration: 1e9,
        down_acceleration: 1e9,
        ..Flight::default()
    });
    let second = Range::new(1.0, 1.0);
    let swing = Some(Swing {
        there: Range::new(2.0, 2.0),
        back: Range::new(2.0, 2.0),
        first: Some(second),
        ..Swing::default()
    });
    let start = Some(Start {
        half: Half::There,
        returns: true,
    });
    bot.patterns = vec![Sourced::unsourced(Pattern {
        sideways: swing,
        upward: swing,
        first: First {
            sideways: start,
            upward: start,
            ..First::default()
        },
        ..Pattern::default()
    })];
    bot
}

/// A floor and a ceiling only count if the bot gets there with its body. What is beside its way does not count, and what is there at the other end does.
#[test]
fn only_what_is_on_the_way_counts() {
    let bot = bot();
    let areas = [Area::default()];
    let far = 200.0 + bot.character.hitbox.height / 2.0;
    for (place, is_there) in [
        ([0.0, 0.0, far + 51.0], false),
        ([0.0, 0.0, -far - 51.0], false),
        ([0.0, -100.0, far + 49.0], true),
        ([0.0, 100.0, -far - 49.0], true),
        ([0.0, 400.0, 200.0], false),
    ] {
        let size = Point::new(100.0, 100.0, 100.0);
        let solid = Solid {
            shape: Shape::Box,
            position: place.into(),
            rotation: Rotation::default(),
            size,
            surface: Surface::Wall,
        };
        let found = is_free(&bot, &areas, &Obstacles::new([&solid]));
        assert_eq!(found, !is_there, "{place:?}");
    }
}

/// Bots that something else can turn around are never free, and neither are those with ways that are not even.
#[test]
fn others_are_not_free() {
    let areas = [Area::default()];
    let nothing = Obstacles::default();
    assert!(is_free(&bot(), &areas, &nothing));
    let changes: [fn(&mut Pattern); 3] = [
        |own| {
            own.walls = Some(WallTurn {
                delay: Range::default(),
                speed: None,
                gap: 0.0,
                ahead: false,
            });
        },
        |own| {
            own.upward = own.sideways.map(|it| Swing {
                back: Range::new(1.0, 1.0),
                ..it
            })
        },
        |own| own.first.upward = None,
    ];
    for change in changes {
        let mut bot = bot();
        change(&mut bot.patterns[0].value);
        assert!(!is_free(&bot, &areas, &nothing));
    }
}
