//! Tests for zones.

use super::*;
use crate::samples::{map, runner};
use contracts::scenario::map::{Effect, Harm, Launch};
use contracts::scenario::profiles::{Head, Movement};
use geometry::maths::Maths;
use geometry::space::Rotation;

/// Each pattern comes once before any comes again, and those with a higher chance come earlier. One without a chance never
/// comes.
#[test]
fn patterns_come_once() {
    let chances = [1.0, 3.0, 0.0];
    let mut dice = Dice(1);
    let (mut came, mut firsts) = (0, 0);
    for _ in 0..1000 {
        let round = [0; 2].map(|_| drawn_once(&chances, &mut came, dice.roll()));
        assert!(round == [0, 1] || round == [1, 0], "{round:?}");
        firsts += round[0];
    }
    assert!((700..800).contains(&firsts), "{firsts}");
}

/// A tiny body below a floor is on top of it if its head is above, and stays where it is without that.
#[test]
fn heads_decide_about_the_floor() {
    let mut character = runner().character;
    character.hitbox.height = 1.0;
    let map = map(&[]);
    let start = Point::new(0.0, 0.0, -120.0);
    let head = Head {
        radius: 60.0,
        offset: 200.0,
    };
    for (head, expected) in [(None, -120.0), (Some(head), 0.5)] {
        character.hitbox.head = head;
        let found = above_floor(&character, start, &Obstacles::of(&map));
        assert_eq!(found.z, expected);
    }
}

/// A tiny body with a high step does not get through a block above it.
#[test]
fn steps_end_at_the_middle() {
    let mut character = runner().character;
    character.hitbox.height = 8.0;
    character.movement.step_height = 200.0;
    let below = Point::new(0.0, 0.0, -108.0);
    let found = Obstacles::of(&map(&[])).floor(&capsule(&character, below), footing(&character));
    assert_eq!(found, None);
}

/// A body whose middle is in a block gets out of it up or down if that is shorter than to a side, unless it never moves.
#[test]
fn bodies_leave_blocks_by_the_shortest_way() {
    let map = map(&[]);
    let obstacles = Obstacles::of(&map);
    let found = |speed: f64, x: f64, z: f64| {
        let mut character = runner().character;
        character.hitbox.radius = 4.0;
        character.hitbox.height = 8.0;
        character.movement.speed = speed;
        character.movement.gravity = 0.0;
        rise(&character, Point::new(x, 0.0, z), &obstacles)
    };
    assert_eq!(found(1000.0, 0.0, -4.0), 8.0);
    assert_eq!(found(1000.0, 0.0, -96.0), -8.0);
    assert_eq!(found(1000.0, 9_999.0, -50.0), 0.0);
    assert_eq!(found(1000.0, 0.0, 1.0), 0.0);
    assert_eq!(found(0.0, 0.0, -4.0), 0.0);
}

/// Plays a bot in a map.
fn play(bot: &Bot, map: &Map) -> Fate {
    Fate::of_bot("Bot", bot, map, &Obstacles::of(map)).expect("there are zones")
}

/// Returns a zone that takes away so much health each second, or kills.
fn harm(damage: f64) -> Effect {
    Effect::Hurt(Harm {
        damage,
        pause: 1.0,
        spares_player: true,
    })
}

/// Returns the life of a bot that should die after the same time in each run.
fn life(fate: &Fate) -> f64 {
    let life = fate.life().expect("the bot always dies");
    assert!(life.is_fixed);
    life.time
}

/// A bot dies when its surface gets to a deadly zone, here after 850 cm.
#[test]
fn deadly_zones_kill_at_their_side() {
    let fate = play(
        &runner(),
        &map(&[(Point::new(1000.0, 0.0, 50.0), harm(f64::INFINITY))]),
    );
    assert!((life(&fate) - 0.86).abs() < 0.03, "{fate:?}");
}

/// A bot that does not look at the player goes the way of its spawn point, so it misses a zone that is
/// on the way to the player and gets into one that is at its side.
#[test]
fn bots_can_keep_their_view() {
    let zones = [Point::new(1000.0, 0.0, 50.0), Point::new(0.0, 1000.0, 50.0)];
    let mut map = map(&zones.map(|place| (place, harm(f64::INFINITY))));
    map.spawn_groups[0].areas[0].rotation = Rotation::from_degrees(0.0, 0.0, 90.0);
    let mut bot = runner();
    assert!(!play(&bot, &map).touched.contains_key(&1));
    bot.keeps_view = true;
    let fate = play(&bot, &map);
    assert!(
        fate.touched.contains_key(&1) && !fate.touched.contains_key(&0),
        "{fate:?}"
    );
}

/// A bot that appears in a zone loses health after a second and then each second.
#[test]
fn harm_comes_again_after_each_pause() {
    let mut bot = runner();
    bot.character.movement.speed = 0.0;
    let zones = [(Point::new(0.0, 0.0, 50.0), harm(30.0))];
    assert!((life(&play(&bot, &map(&zones))) - 4.0).abs() < 0.03);
    bot.character.invincible = true;
    assert_eq!(play(&bot, &map(&zones)).life(), None);
    let deadly = [(zones[0].0, harm(f64::INFINITY))];
    assert_eq!(life(&play(&bot, &map(&deadly))), 0.0);
}

/// Two zones together take a bot to where it dies.
#[test]
fn bots_are_moved_to_deadly_zones() {
    let away = Passage {
        place: Point::new(0.0, 5000.0, 0.0),
        rise: 0.5,
        rotation: Rotation::default(),
        delay: 0.5,
    };
    let fate = play(
        &runner(),
        &map(&[
            (Point::new(1000.0, 0.0, 50.0), Effect::Move(away)),
            (Point::new(0.0, 5000.0, 50.0), harm(f64::INFINITY)),
        ]),
    );
    assert!((life(&fate) - 1.38).abs() < 0.05, "{fate:?}");
    assert_eq!(fate.touched[&0], Point::new(1.0, 0.0, 0.0));
    assert!(fate.touched.contains_key(&1));
}

/// A zone throws a bot up to its highest point again and again, whatever its gravity is.
#[test]
fn bots_are_thrown_to_a_point() {
    let mut bot = runner();
    bot.character.movement = Movement {
        gravity: 1960.0,
        ..Movement::default()
    };
    let peak = Point::new(0.0, 0.0, 540.0);
    let fate = play(
        &bot,
        &map(&[(Point::new(0.0, 0.0, -50.0), Effect::Throw(peak))]),
    );
    let speed = fate.throws[1].speed;
    assert!(fate.throws.len() > 10 && fate.life().is_none() && !fate.is_hurt);
    assert!((1313.0..1330.0).contains(&speed.z), "{speed:?}");
}

/// A bot without gravity keeps its speed in a zone that should throw it.
#[test]
fn nothing_throws_floating_characters() {
    let peak = Effect::Throw(Point::new(100.0, 0.0, 540.0));
    assert_eq!(peak.speed(Point::default(), 0.0), None);
    assert_eq!(peak.speed(Point::new(0.0, 0.0, 600.0), 1.0), None);
}

/// A player without keys falls through a hole, and through the zone in it.
#[test]
fn players_fall_into_zones() {
    let mut map = map(&[(Point::new(3000.0, 0.0, -1000.0), harm(f64::INFINITY))]);
    map.solids.clear();
    let mut player = runner().character;
    player.movement.gravity = 980.0;
    let spawn = map.player_spawns[0];
    let play = |map: &Map| {
        let fate = Fate::of_player(&player, &spawn, map, &Obstacles::of(map));
        fate.expect("there are zones")
    };
    let fate = play(&map);
    assert_eq!(fate.life(), None);
    assert_eq!(
        fate.touched,
        BTreeMap::from([(0, Point::new(0.0, 0.0, -1.0))])
    );
    map.zones[0].effect = Effect::Hurt(Harm {
        damage: f64::INFINITY,
        pause: 0.0,
        spares_player: false,
    });
    let fate = play(&map);
    assert!((life(&fate) - 1.35).abs() < 0.05, "{fate:?}");
    let falls = 0.5 * 980.0 * life(&fate).whole_power(2);
    assert!((fate.drop - falls).abs() < 0.1, "{fate:?}");
}

/// Lives that take different times have a mean one. Those that last longer than the run make it
/// longer, and zones that seldom kill give none.
#[test]
fn lives_have_a_mean_time() {
    let life = |deaths: &[Option<f64>]| {
        let fate = Fate {
            deaths: deaths.to_vec(),
            is_hurt: true,
            ..Fate::default()
        };
        fate.life().map(|life| (life.time, life.is_fixed))
    };
    assert_eq!(life(&[Some(2.0), Some(2.1)]), Some((2.05, true)));
    assert_eq!(life(&[Some(2.0), Some(4.0)]), Some((3.0, false)));
    assert_eq!(life(&[Some(2.0), None]), Some((62.0, false)));
    assert_eq!(life(&[Some(2.0), None, None]), None);
}

/// A bot without a movement of its own stops being played once nothing can change any more. That never leaves out anything that zones do to it later: teleporters with
/// timers on which it sits, pads that throw it, and harm that comes again.
#[test]
fn bots_only_rest_where_nothing_happens() {
    let far = SIMULATION.zones.longest / 4.0;
    let to = |x: f64, delay: f64| {
        Effect::Move(Passage {
            place: Point::new(x, 0.0, 0.0),
            rise: 0.5,
            rotation: Rotation::default(),
            delay,
        })
    };
    let at = |x: f64| Point::new(x, 0.0, 50.0);
    let peak = Effect::Throw(Point::new(1000.0, 0.0, 540.0));
    let launch = Effect::Launch(Launch {
        way: Point::new(0.0, 1.0, 0.0),
        speed: Range::new(700.0, 700.0),
    });
    let hurts = (at(4000.0), harm(30.0));
    let cases: [(&[(Point, Effect)], usize); 7] = [
        (
            &[
                (at(0.0), to(2000.0, far)),
                (at(2000.0), to(4000.0, far)),
                hurts,
            ],
            3,
        ),
        (&[(at(0.0), to(2000.0, far)), hurts], 1),
        (&[(at(0.0), peak), (at(2000.0), to(4000.0, far)), hurts], 3),
        (&[(at(0.0), launch)], 1),
        (&[(at(0.0), harm(1.0))], 1),
        (&[(at(140.0), harm(1.0)), (at(-140.0), to(4000.0, far))], 2),
        (&[hurts], 0),
    ];
    for (index, (zones, touched)) in cases.into_iter().enumerate() {
        for gravity in [0.0, 980.0] {
            for height in [50.0, 700.0] {
                let mut map = map(zones);
                map.spawn_groups[0].areas[0].position.z = height;
                let mut bot = runner();
                bot.patterns.clear();
                bot.character.movement.gravity = gravity;
                let obstacles = Obstacles::of(&map);
                let traveler = Traveler::of_bot("Bot", &bot, &map, &obstacles);
                let traveler = traveler.expect("the player is there");
                let whole = traveler.play_until(|_, _| false).expect("there are zones");
                assert_eq!(traveler.play().as_ref(), Some(&whole), "{index} {gravity}");
                if gravity > 0.0 && height == 50.0 {
                    assert_eq!(whole.touched.len(), touched, "{index}: {whole:?}");
                }
            }
        }
    }
}

/// A bot that stands still beside a zone is not played to the end.
#[test]
fn resting_bots_are_not_played_to_the_end() {
    let map = map(&[(Point::new(4000.0, 0.0, 50.0), harm(30.0))]);
    let mut bot = runner();
    bot.patterns.clear();
    bot.character.movement.gravity = 980.0;
    let obstacles = Obstacles::of(&map);
    let traveler = Traveler::of_bot("Bot", &bot, &map, &obstacles).expect("the player is there");
    let frames = std::cell::Cell::new(0);
    let fate = traveler.play_until(|run, last| {
        frames.set(frames.get() + 1);
        run.rests(last)
    });
    assert!(fate.is_some());
    let second = (PHYSICS.clock.frame.recip() * SIMULATION.zones.runs as f64) as usize;
    assert!(frames.get() < second, "{} frames", frames.get());
}
