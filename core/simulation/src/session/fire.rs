//! Bots that shoot at the player (docs/porting-followup.md, C-056).

mod balls;
mod rifle;

use balls::Ball;
use contracts::run::Shot;
use logic::beats::Delay;
use physics::ground::Way;
use physics::heights::dice::Dice;
use physics::obstacles::Obstacles;
use rifle::Trigger;

/// How all bots shoot.
pub struct Fire<'a> {
    /// Seconds of a frame of the game.
    beat: f64,
    /// What stops their shots.
    screens: &'a Obstacles,
    /// What ends the way of their balls.
    hurdles: &'a Obstacles,
    /// What the bots do with their rifles.
    triggers: Vec<Trigger>,
    /// The delay of each bot after which the player is as fast as before a hit of it. A bot that dies before that never ends it, because the game
    /// forgets all that the bot still waits for (AB_M_BOT `Disable Bot` 636). After a hit of a ball that it shot before it died, that
    /// goes on in its next life.
    slows: Vec<Delay>,
    /// The balls in the air.
    balls: Vec<Ball>,
    /// How many of them have flown in this frame already.
    flown: usize,
    /// The last ways of the balls that something else than the player has ended since somebody asked that last.
    ends: Vec<Way>,
    /// The shots of the rifles in this frame.
    shots: Vec<Shot>,
    /// How far the last hit in this frame turns the view of the player up, and for how long, if there was one.
    punch: Option<[f64; 2]>,
    /// The chance for everything.
    dice: Dice,
}

impl<'a> Fire<'a> {
    /// Begins without any bots, in a room with things that stop shots and balls and in a game with frames of some seconds.
    pub fn new([screens, hurdles]: [&'a Obstacles; 2], count: usize, beat: f64) -> Self {
        Self {
            beat,
            screens,
            hurdles,
            triggers: vec![Trigger::of_nobody(); count],
            slows: vec![Delay::default(); count],
            balls: Vec::new(),
            flown: 0,
            ends: Vec::new(),
            shots: Vec::new(),
            punch: None,
            dice: Dice(1),
        }
    }

    /// Hands over the last ways of the balls that something else than the player has ended since the last time.
    pub(crate) fn ends(&mut self) -> impl Iterator<Item = Way> {
        self.ends.drain(..)
    }

    /// Tells how far the last hit since the last time turns the view of the player up, in degrees for a frame at the end of that, and for
    /// how long it does (`AB_C_Trainer` 28690).
    pub(super) fn punch(&mut self) -> Option<[f64; 2]> {
        self.punch.take()
    }
}
