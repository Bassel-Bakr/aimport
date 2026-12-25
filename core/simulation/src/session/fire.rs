//! Bots that shoot at the player (docs/porting-followup.md, C-056).

mod shots;

use physics::heights::dice::Dice;
use physics::obstacles::Obstacles;

/// Chance of a shot to hit if nobody knows it.
const USUAL: f64 = 0.35;

/// How far in centimetres a miss is off along each axis.
const MISS: [f64; 2] = [150.0, 300.0];

/// A bot that may shoot.
#[derive(Debug, Clone, Copy)]
struct Shooter {
    /// Its number.
    number: u64,
    /// When it shoots next, if it sees the player.
    next: f64,
}

/// How all bots shoot.
pub struct Fire<'a> {
    /// What stops their shots.
    screens: &'a Obstacles,
    /// The bots at the places of the list.
    shooters: Vec<Shooter>,
    /// The chance for everything.
    dice: Dice,
}

impl<'a> Fire<'a> {
    /// Begins without any bots, in a room with things that stop shots.
    pub fn new(screens: &'a Obstacles, count: usize) -> Self {
        let nobody = Shooter {
            number: 0,
            next: f64::INFINITY,
        };
        Self {
            screens,
            shooters: vec![nobody; count],
            dice: Dice(1),
        }
    }
}
