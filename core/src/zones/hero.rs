//! Lets a player move in the map frame by frame.

use super::{Fate, Run, Traveler};
use crate::distances::FRAME;
use crate::model::map::{GRAVITY, Map, Spawn};
use crate::model::profiles::Character;
use crate::model::space::Point;
use crate::obstacles::Obstacles;
use crate::walking::Walls;

/// How far in centimetres a player can fall below the spawn point before a new life begins.
const DEEPEST: f64 = 20_000.0;

/// What a player holds during a frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Keys {
    /// Where the player looks, as an angle to the right of the x axis.
    pub yaw: f64,
    /// How much the keys lead ahead and to the right, from -1 to 1.
    pub ways: [f64; 2],
    /// Whether the jump key is held.
    pub jumps: bool,
}

/// Where a player begins each life.
pub struct Stand<'a>(Traveler<'a>);

impl<'a> Stand<'a> {
    /// Returns the start of a player at a spawn point.
    pub fn new(
        character: &'a Character,
        spawn: &Spawn,
        map: &'a Map,
        obstacles: &'a Obstacles,
    ) -> Self {
        Self(Traveler::of_player(character, spawn, map, obstacles))
    }

    /// Begins a life.
    fn life(&'a self) -> Run<'a> {
        let mut run = Run::new(&self.0, 0);
        run.settle();
        run
    }
}

/// A player.
pub struct Hero<'a> {
    /// Where each life begins.
    stand: &'a Stand<'a>,
    /// The life.
    run: Run<'a>,
    /// When it began.
    born: f64,
    /// How often the player has died.
    pub deaths: u32,
}

impl<'a> Hero<'a> {
    /// Begins the first life.
    pub fn new(stand: &'a Stand<'a>) -> Self {
        Self {
            stand,
            run: stand.life(),
            born: 0.0,
            deaths: 0,
        }
    }

    /// Returns where the middle of the body is.
    pub fn middle(&self) -> Point {
        self.run.middle()
    }

    /// Returns where the eyes are.
    pub fn eyes(&self) -> Point {
        self.middle() + Point::new(0.0, 0.0, self.stand.0.character.eye_height)
    }

    /// Returns the part of the health that is left.
    pub fn health(&self) -> f64 {
        let whole = self.stand.0.character.health;
        if whole > 0.0 {
            (self.run.health / whole).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    /// Tells whether the player stands on something.
    pub fn stands(&self) -> bool {
        self.run.climb.stands
    }

    /// Returns how strongly hits push the player compared to others.
    pub fn lightness(&self) -> f64 {
        self.stand.0.character.knockback
    }

    /// Takes health away unless nothing can do that, and adds a speed.
    pub fn suffer(&mut self, damage: f64, speed: Point) {
        if !self.stand.0.character.invincible {
            self.run.health -= damage;
        }
        let own = &mut self.run.body.speed;
        *own = [own[0] + speed.x, own[1] + speed.y];
        if speed.z > 0.0 || !self.stands() {
            self.run.climb.speed += speed.z;
            self.run.climb.stands = false;
        }
    }

    /// Lives for a frame.
    pub fn step(&mut self, keys: Keys, now: f64) {
        let age = now - self.born;
        let Self { run, stand, .. } = self;
        let character = stand.0.character;
        let movement = &character.movement;
        run.look();
        let is_dead = run.suffer(age, &mut Fate::default()) && character.health > 0.0;
        if is_dead || run.climb.height < -DEEPEST {
            self.deaths += 1;
            self.born = now + FRAME;
            self.run = stand.life();
            return;
        }
        run.climb.hold(movement, keys.jumps, age);
        let fall = run.climb.speed - movement.gravity * GRAVITY * FRAME;
        run.climb
            .step(movement, None, None, run.heights, age, &mut run.dice);
        run.slip(fall);
        let (y, x) = keys.yaw.sin_cos();
        let walls = Walls {
            near: &run.near,
            radius: character.hitbox.radius,
            reach: 0.0,
        };
        let front = [[x, y], [-y, x]];
        run.body
            .go(movement, keys.ways, front, run.climb.stands, walls);
    }
}

/// Tests for players.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::map::{Effect, Harm};
    use crate::zones::tests::{map, runner};

    /// Lets a player hold the same keys for some seconds, and returns the player.
    fn walk(map: &Map, keys: Keys, time: f64, check: impl FnOnce(&Hero)) {
        let mut character = runner().character;
        character.movement.gravity = 1.0;
        character.movement.jump_speed = 500.0;
        character.movement.keeps_jumping = true;
        character.movement.speed = 400.0;
        character.eye_height = 30.0;
        let obstacles = Obstacles::of(&map);
        let stand = Stand::new(&character, &map.player_spawns[0], map, &obstacles);
        let mut hero = Hero::new(&stand);
        for frame in 0..(time / FRAME).round() as usize {
            hero.step(keys, frame as f64 * FRAME);
        }
        check(&hero);
    }

    /// Keys lead where the player looks, and the jump key lifts the player.
    #[test]
    fn keys_move_players() {
        let keys = Keys {
            yaw: std::f64::consts::FRAC_PI_2,
            ways: [1.0, 0.0],
            jumps: false,
        };
        walk(&map(&[]), keys, 1.0, |hero| {
            let way = hero.middle() - Point::new(3000.0, 0.0, 50.0);
            assert!(way.x.abs() < 1.0 && (way.y - 400.0).abs() < 15.0, "{way:?}");
            assert!((hero.eyes().z - 80.0).abs() < 1.0, "{:?}", hero.eyes());
        });
        let jumps = Keys {
            jumps: true,
            ..Keys::default()
        };
        walk(&map(&[]), jumps, 0.4, |hero| {
            assert!(hero.middle().z > 100.0, "{:?}", hero.middle());
        });
    }

    /// A floor lifts players who begin with their feet in it, and does not push them out of its side.
    #[test]
    fn floors_lift_players() {
        let mut map = map(&[]);
        map.player_spawns[0].position.z = 30.0;
        walk(&map, Keys::default(), 1.0, |hero| {
            let way = hero.middle() - Point::new(3000.0, 0.0, 50.0);
            assert!(way.length() < 0.1, "{way:?}");
        });
    }

    /// A deadly zone lets the player begin again.
    #[test]
    fn players_begin_again() {
        let harm = Effect::Hurt(Harm {
            damage: f64::INFINITY,
            pause: 1.0,
            spares_player: false,
        });
        let map = map(&[(Point::new(3400.0, 0.0, 50.0), harm)]);
        let keys = Keys {
            ways: [1.0, 0.0],
            ..Keys::default()
        };
        walk(&map, keys, 1.0, |hero| {
            assert_eq!(hero.deaths, 1);
            assert!(hero.middle().x < 3300.0, "{:?}", hero.middle());
        });
    }
}
