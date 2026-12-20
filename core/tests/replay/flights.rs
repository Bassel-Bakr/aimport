//! Plays how a bot goes up and down between a flat floor and its ceiling, and measures how it leaves
//! the floor. Both games pull a body down in the same way. What lifts it differs, so each has its
//! own pilot.

use std::fmt;

use super::dashes::Draws;
use super::habits::{RUN, STEP, Stage};
use super::keys::Keys;
use super::tries::Tries;
use super::world::Heading;

/// Time in seconds of a frame.
pub(super) const FRAME: f64 = 1.0 / 120.0;

/// Number of times that a bot leaves the floor until chance hardly matters. They come in groups, so
/// fewer are not enough.
const ENOUGH: f64 = 6000.0;

/// Longest time in seconds that a bot is played for.
const LONGEST: f64 = 360_000.0;

/// Time in seconds after which a bot that has never left the floor does not either later on.
const QUIET: f64 = 3600.0;

/// Acceleration of a fall with the gravity 1.
const GRAVITY: f64 = 980.0;

/// Highest speed of a fall without another limit, which is that of the engine.
pub(super) const FASTEST_FALL: f64 = 4000.0;

/// Where a bot is, and how fast it moves up.
#[derive(Debug)]
pub(super) struct Body {
    /// Its height above the floor.
    height: f64,
    /// Its speed up.
    pub(super) speed: f64,
    /// Whether it stands on the floor.
    pub(super) is_down: bool,
    /// Whether it did not in the frame before.
    pub(super) has_landed: bool,
    /// How high it can go.
    room: f64,
}

impl Body {
    /// Returns its height above the floor.
    pub(super) fn height(&self) -> f64 {
        self.height
    }

    /// Returns how far the ceiling is away.
    pub(super) fn gap(&self) -> f64 {
        self.room - self.height
    }

    /// Moves it for a frame in which it is in the air.
    fn fly(&mut self, speed: f64, fall_speed: f64) {
        self.speed = speed.max(-fall_speed);
        self.height += self.speed * FRAME;
        self.has_landed = self.height <= 0.0;
        self.is_down = self.has_landed;
        if self.is_down {
            (self.height, self.speed) = (0.0, 0.0);
        } else if self.height >= self.room {
            (self.height, self.speed) = (self.room, self.speed.min(0.0));
        }
    }
}

/// Decides what lifts a bot.
pub(super) trait Pilot {
    /// Returns the speed up that the bot has in the next frame, before gravity changes it.
    fn steer(&mut self, now: f64, body: &Body, draws: &mut Draws) -> f64;

    /// Tells whether the bot has just died of something that it did itself.
    fn is_dead(&self) -> bool;
}

/// Where a push of a bot leads besides up.
#[derive(Debug, Clone, Copy)]
pub struct Way {
    /// Its direction.
    pub heading: Heading,
    /// The level speed of the bot right after it.
    pub speed: f64,
}

/// What lifts a bot in one of the games.
#[derive(Debug, Clone)]
pub(super) enum Engine {
    /// The keys and the abilities of a bot of KovaaKs.
    Keys(Keys),
    /// The tries, the events and the jetpack of a bot of Aimbeast.
    Tries(Tries),
}

/// What moves a bot up and down.
#[derive(Debug, Clone)]
pub struct Climber {
    /// Its gravity, where 1 is normal.
    pub(super) gravity: f64,
    /// Highest speed of its fall.
    pub(super) fall_speed: f64,
    /// What lifts it.
    pub(super) engine: Engine,
    /// Whether an ability of its own pushes it up again and again.
    pub(super) pushes_itself: bool,
    /// Where its pushes lead, if they are not only up.
    pub way: Option<Way>,
}

/// How a bot leaves the floor.
#[derive(Debug, Clone, Copy)]
pub struct Flight {
    /// How often it does in a minute.
    pub starts: f64,
    /// Its mean highest speed up each time until it is back.
    pub speed: f64,
    /// Share of its time on the floor.
    pub on_floor: f64,
    /// Its mean height in all its time.
    pub height: f64,
}

impl fmt::Display for Flight {
    fn fmt(&self, text: &mut fmt::Formatter) -> fmt::Result {
        let Self {
            starts,
            speed,
            on_floor,
            height,
        } = self;
        let on_floor = on_floor * 100.0;
        write!(
            text,
            "{starts:.1} times a minute with {speed:.0} cm/s, {on_floor:.0} % on the floor, \
             {height:.0} cm high"
        )
    }
}

impl Climber {
    /// Returns a bot of KovaaKs with a jetpack like those of Aimbeast, if it has one.
    pub fn with_plain_jetpack(&self) -> Option<Self> {
        let Engine::Keys(keys) = &self.engine else {
            return None;
        };
        Some(Self {
            engine: Engine::Keys(keys.with_plain_jetpack()?),
            ..self.clone()
        })
    }

    /// Tells whether the bot can rise in the air again and again.
    pub(super) fn rises(&self) -> bool {
        match &self.engine {
            Engine::Keys(keys) => keys.rises(),
            Engine::Tries(tries) => tries.rises(),
        }
    }

    /// Returns what lifts the bot when it appears.
    fn pilot(&self) -> Box<dyn Pilot + '_> {
        match &self.engine {
            Engine::Keys(keys) => Box::new(keys.start()),
            Engine::Tries(tries) => Box::new(tries.start()),
        }
    }

    /// Plays a run of the bot between pushes away from the floor and the ceiling, and returns its
    /// heights.
    pub(super) fn heights(&self, stage: &Stage, run: u64) -> Vec<f64> {
        let mut pilot = self.pilot();
        let mut body = Body {
            height: stage.start.clamp(0.0, stage.room),
            speed: 0.0,
            is_down: false,
            has_landed: false,
            room: stage.room,
        };
        let mut draws = Draws(run << 32);
        let between = (STEP / FRAME).round() as usize;
        let frames = (RUN / FRAME).round() as usize;
        let mut heights = Vec::with_capacity(frames / between);
        for frame in 0..frames {
            if frame % between == 0 {
                heights.push(body.height);
            }
            let lift = (stage.lift([body.height, body.gap()]) - self.gravity * GRAVITY) * FRAME;
            let speed = pilot.steer(frame as f64 * FRAME, &body, &mut draws) + lift;
            if body.is_down && speed <= 0.0 {
                body.has_landed = false;
            } else {
                body.fly(speed, self.fall_speed);
            }
        }
        heights
    }

    /// Plays the bot in a room with this height until it has left the floor often enough. Each time
    /// that it dies, it appears anew at once.
    pub fn play(&self, room: f64) -> Flight {
        let new_body = || Body {
            height: 0.0,
            speed: 0.0,
            is_down: true,
            has_landed: false,
            room,
        };
        let (mut pilot, mut body) = (self.pilot(), new_body());
        let mut draws = Draws(0);
        let pull = self.gravity * GRAVITY * FRAME;
        let [mut frames, mut starts, mut speeds, mut down, mut heights] = [0.0; 5];
        let [mut birth, mut highest] = [0.0; 2];
        while starts < ENOUGH && frames * FRAME < if starts > 0.0 { LONGEST } else { QUIET } {
            let speed = pilot.steer((frames - birth) * FRAME, &body, &mut draws);
            frames += 1.0;
            if pilot.is_dead() {
                (pilot, body, birth) = (self.pilot(), new_body(), frames);
                continue;
            }
            body.has_landed = false;
            if body.is_down && speed <= pull {
                down += 1.0;
                continue;
            }
            if body.is_down {
                starts += 1.0;
                highest = 0.0;
            }
            speeds += (speed - highest).max(0.0);
            highest = speed.max(highest);
            body.fly(speed - pull, self.fall_speed);
            heights += body.height;
        }
        Flight {
            starts: starts / (frames * FRAME) * 60.0,
            speed: speeds / f64::max(starts, 1.0),
            on_floor: down / frames,
            height: heights / frames,
        }
    }
}
