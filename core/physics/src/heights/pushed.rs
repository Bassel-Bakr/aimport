//! Plays a bot that lifts itself with a jetpack or with jumps in the air, while others push it away
//! from the floor and the ceiling.

use super::body::{Body, Drive};
use super::bounds;
use super::dice::Dice;
use super::pace::Pace;
use crate::PHYSICS;
use crate::walking::Used;
use contracts::scenario::profiles::{Bot, Drag, Held, Jetpack, Movement, Pattern, Range};

/// The zone in which a bot is pushed away from the floor or from the ceiling.
#[derive(Debug, Clone, Copy)]
pub struct Zone {
    /// Its height, from the floor up or from the ceiling down. It is 0 if there are no pushes.
    pub height: f64,
    /// How strong the pushes are, whatever their direction is.
    pub acceleration: f64,
}

impl Zone {
    /// Joins zones into the highest one of them, in which the pushes do the work of all.
    pub fn join(zones: &[Self]) -> Self {
        let height = zones.iter().map(|zone| zone.height).fold(0.0, f64::max);
        let parts = zones
            .iter()
            .map(|zone| zone.height / height * zone.acceleration);
        Self {
            height,
            acceleration: parts.fold(0.0, |sum, part| sum + part),
        }
    }

    /// Returns the zones with what is left of their pushes if one that fills a whole room works
    /// against the other.
    pub fn left([below, above]: [Self; 2], room: f64) -> [Self; 2] {
        [(below, above), (above, below)].map(|(own, other)| {
            let against = if other.height < room {
                0.0
            } else {
                other.acceleration
            };
            Self {
                acceleration: (own.acceleration - against).max(0.0),
                ..own
            }
        })
    }

    /// Returns the geometric middle between the zone and the one in which a jetpack does as much
    /// work as the pushes, but no more than the zone.
    pub fn middle(self, thrust: f64) -> f64 {
        self.height * (self.acceleration / thrust).sqrt().min(1.0)
    }
}

/// What lifts a bot again and again in the air.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lift {
    /// A jetpack, as long as the bot holds its jump key.
    Jetpack(Jetpack),
    /// A jump in the air each time that the bot presses its jump key. A new bot has to land before the
    /// first one.
    Jumps {
        /// Speed of each jump.
        speed: f64,
        /// A jetpack that works later while the bot still holds the key.
        jetpack: Option<Jetpack>,
    },
}

/// A bot that lifts itself, its room, and what pushes it there.
#[derive(Debug, Clone, Copy)]
pub struct Pushed<'a> {
    /// The bot.
    pub bot: &'a Bot,
    /// What lifts it.
    pub lift: Lift,
    /// The acceleration of its fall.
    pub gravity: f64,
    /// Height from the floor to the ceiling.
    pub room: f64,
    /// Height above the floor at which its middle appears.
    pub start: f64,
    /// The zones above the floor and below the ceiling. It is pushed as long as any part of it is
    /// inside.
    pub zones: [Zone; 2],
    /// How it moves in its own game, if something brakes it there once it is too fast in all directions together.
    pub braked: Option<Braked<'a>>,
}

/// How a bot moves in a game that brakes it once it is too fast in all directions together. Its level speed uses up a part of that, so
/// it has to be played frame by frame (docs/porting-followup.md, C-103).
#[derive(Debug, Clone, Copy)]
pub struct Braked<'a> {
    /// What brakes it.
    pub drag: Drag,
    /// How it moves there.
    pub movement: &'a Movement,
    /// What lifts it there.
    pub lift: Lift,
}

impl Pushed<'_> {
    /// Returns the lowest and the highest place of its middle.
    pub fn bounds(&self) -> [f64; 2] {
        bounds(self.room, self.bot.character.hitbox.height)
    }

    /// Returns how it moves in its own game.
    fn movement(&self) -> &Movement {
        self.braked
            .map_or(&self.bot.character.movement, |braked| braked.movement)
    }

    /// Returns what lifts it in its own game.
    fn lifted(&self) -> Lift {
        self.braked.map_or(self.lift, |braked| braked.lift)
    }

    /// Returns its highest speed down.
    pub fn terminal(&self) -> f64 {
        let limit = self.movement().fall_speed;
        limit.map_or(PHYSICS.heights.fastest_fall, |limit| {
            limit.min(PHYSICS.heights.fastest_fall)
        })
    }

    /// Plays one run and adds its heights to a pattern.
    pub fn play(&self, dice: &mut Dice, pattern: &mut Vec<f32>) {
        let [lowest, highest] = self.bounds();
        let start = self.start.clamp(lowest, highest);
        let mut body = Body::new([lowest, highest], self.terminal(), start, pattern);
        let edges = [
            lowest + self.zones[0].height,
            highest - self.zones[1].height,
        ];
        let mut key = Key::new(self.bot, dice);
        let mut legs = Legs::new(self);
        let braked = self.braked;
        let mut pace = braked.map(|braked| Pace::new(braked, key.now(), dice));
        let longest = braked.map_or(f64::INFINITY, |_| PHYSICS.clock.frame);
        legs.jump(&mut body, [key.is_held; 2], dice);
        while body.time_left() > PHYSICS.heights.soon {
            let drive = self.drive(
                body.height,
                edges,
                key.is_held && legs.wait <= PHYSICS.heights.soon,
            );
            let most = key.time_left().min(legs.time_left()).min(body.time_left());
            let most = most.min(longest);
            let time = body.advance(&drive, edges, most.max(PHYSICS.heights.soon));
            let is_pressed = key.pass(time, dice);
            legs.wait -= time;
            legs.age += time;
            if let Some(pace) = &mut pace {
                pace.follow((key.taken, key.now()), dice);
                body.slow(pace.pass(
                    (time, body.speed()),
                    drive.thrust > 0.0,
                    body.stands(),
                    dice,
                ));
            }
            legs.jump(&mut body, [is_pressed, key.is_held], dice);
        }
    }

    /// Returns what moves the bot at a height.
    fn drive(&self, height: f64, [low, high]: [f64; 2], is_on: bool) -> Drive {
        let [below, above] = self.zones.map(|zone| zone.acceleration);
        let up = if height < low { below } else { 0.0 };
        let down = if height > high { above } else { 0.0 };
        let [thrust, fastest] = match self.lifted() {
            Lift::Jetpack(jetpack)
            | Lift::Jumps {
                jetpack: Some(jetpack),
                ..
            } if is_on => [jetpack.acceleration, jetpack.speed],
            _ => [0.0, f64::INFINITY],
        };
        Drive {
            pull: up - down - self.gravity,
            thrust,
            fastest,
            braking: 0.0,
        }
    }
}

/// How a bot jumps.
struct Legs<'a> {
    /// The bot and its room.
    pushed: &'a Pushed<'a>,
    /// Whether it has stood on the floor before.
    has_landed: bool,
    /// Time until its jetpack works again after a jump.
    wait: f64,
    /// Time since it appeared.
    age: f64,
    /// What its jump key was used for.
    used: Used,
}

impl<'a> Legs<'a> {
    /// Starts with a new bot.
    fn new(pushed: &'a Pushed<'a>) -> Self {
        Self {
            pushed,
            has_landed: false,
            wait: 0.0,
            age: 0.0,
            used: Used::default(),
        }
    }

    /// Returns the time until its jetpack works again or its jump key counts, if they do not now.
    fn time_left(&self) -> f64 {
        let key = self.used.time_left(self.pushed.movement(), self.age);
        if self.wait > PHYSICS.heights.soon {
            self.wait.min(key)
        } else {
            key
        }
    }

    /// Lets the bot jump if its key, which it may just have pressed or hold, makes it jump.
    fn jump(&mut self, body: &mut Body, key: [bool; 2], dice: &mut Dice) {
        self.has_landed |= body.stands();
        let movement = self.pushed.movement();
        let (own, delay) = match self.pushed.lifted() {
            Lift::Jetpack(_) => (0.0, 0.0),
            Lift::Jumps { speed, jetpack } => (speed, jetpack.map_or(0.0, |it| it.delay)),
        };
        let now = self.age + PHYSICS.heights.soon;
        if !self.used.works(movement, key, body.stands(), now) {
            return;
        }
        let speed = if body.stands() {
            dice.within(movement.jump_speed)
        } else {
            own * f64::from(self.has_landed)
        };
        if speed > 0.0 {
            body.jump(speed);
            self.wait = delay;
            self.used.jump(movement);
        }
    }
}

/// When a bot holds its jump key.
struct Key<'a> {
    /// The bot.
    bot: &'a Bot,
    /// Place of the pattern that it has.
    pattern: usize,
    /// How many patterns it has taken since the first one.
    taken: usize,
    /// Time until it takes the next one.
    change: f64,
    /// Time until it holds its key or lets go of it anew.
    left: f64,
    /// Whether it holds the key.
    is_held: bool,
    /// Whether it was the turn of the jump key last time, if both keys take turns.
    is_turn: bool,
    /// Whether it makes the pause between both keys.
    waits: bool,
}

impl<'a> Key<'a> {
    /// Starts with the first pattern.
    fn new(bot: &'a Bot, dice: &mut Dice) -> Self {
        let mut key = Self {
            bot,
            pattern: 0,
            taken: 0,
            change: 0.0,
            left: 0.0,
            is_held: false,
            is_turn: false,
            waits: false,
        };
        if !bot.patterns_in_order {
            key.pattern = key.draw(dice);
        }
        key.change = dice.span(ends(key.time()));
        key.decide(true, dice);
        key
    }

    /// Returns the pattern that it has, if there is any.
    fn now(&self) -> Option<&'a Pattern> {
        self.bot.patterns.get(self.pattern).map(|it| &it.value)
    }

    /// Returns how long it keeps the pattern.
    fn time(&self) -> Range {
        let own = self.now().and_then(|pattern| pattern.time);
        own.unwrap_or(self.bot.pattern_time)
    }

    /// Draws a pattern by how often each is used.
    fn draw(&self, dice: &mut Dice) -> usize {
        let weights = self.bot.patterns.iter().map(|it| it.value.weight);
        let mut left = dice.roll() * weights.clone().sum::<f64>();
        let mut places = weights.map(|weight| {
            left -= weight;
            left
        });
        places.position(|left| left < 0.0).unwrap_or_default()
    }

    /// Returns the time until something can change.
    fn time_left(&self) -> f64 {
        self.left.min(self.change)
    }

    /// Lets time pass, and tells whether the bot has pressed its key after that.
    fn pass(&mut self, time: f64, dice: &mut Dice) -> bool {
        self.left -= time;
        self.change -= time;
        let is_new = self.change <= PHYSICS.heights.soon && self.change_pattern(dice);
        if self.left > PHYSICS.heights.soon && !is_new {
            return false;
        }
        let was_held = self.is_held;
        self.decide(is_new, dice);
        self.is_held && !was_held
    }

    /// Takes the next pattern, and tells whether the bot uses its key anew. It does with another one,
    /// but not if the patterns follow each other in their order, unless it does not use its key yet.
    fn change_pattern(&mut self, dice: &mut Dice) -> bool {
        let last = self.pattern;
        self.taken += 1;
        self.pattern = if self.bot.patterns_in_order {
            (last + 1) % self.bot.patterns.len().max(1)
        } else {
            self.draw(dice)
        };
        self.change = dice.span(ends(self.time()));
        let uses_key = self.left.is_finite();
        self.pattern != last && !(self.bot.patterns_in_order && uses_key)
    }

    /// Decides whether it holds its key, and for how long. A new pattern ends the pause between two
    /// keys.
    fn decide(&mut self, is_new: bool, dice: &mut Dice) {
        let Some(jumps) = self.now().and_then(|pattern| pattern.jumps) else {
            (self.is_held, self.left) = (false, f64::INFINITY);
            return;
        };
        match jumps.held {
            Held::ByChance(chance) => self.is_held = dice.roll() < chance,
            Held::InTurns { pause } if !is_new && !self.waits && pause.max > 0.0 => {
                (self.is_held, self.waits) = (false, true);
                self.left = dice.span(ends(pause));
                return;
            }
            Held::InTurns { .. } => {
                self.is_turn = !self.is_turn;
                (self.is_held, self.waits) = (self.is_turn, false);
            }
        }
        self.left = dice.span(ends(jumps.interval));
    }
}

/// Returns both ends of a range.
pub fn ends(range: Range) -> [f64; 2] {
    [range.min, range.max]
}

/// Bots for tests, and a player that shares nothing with the one above.
#[cfg(any(test, feature = "samples"))]
pub mod samples {
    use super::{Lift, Pushed, Zone};
    use crate::PHYSICS;
    use crate::heights::dice::Dice;

    use contracts::scenario::Sourced;
    use contracts::scenario::profiles::{
        Bot, Character, Held, Hitbox, Jetpack, Jumps, Movement, Pattern, Range, Shape,
    };

    /// Seconds between two frames.
    const FRAME: f64 = 1.0 / 240.0;

    /// Returns the target of VT Controlsphere Intermediate S5, which takes a new one of three equal
    /// patterns every few seconds.
    pub fn sphere() -> Bot {
        let jumps = Jumps {
            interval: Range::new(1.0, 2.0),
            held: Held::InTurns {
                pause: Range::default(),
            },
        };
        sphere_with(jumps)
    }

    /// Returns the same target with another way to use its jump key.
    pub fn sphere_with(jumps: Jumps) -> Bot {
        let patterns = ["One", "Two", "Three"].map(|name| {
            Sourced::unsourced(Pattern {
                name: name.to_owned(),
                weight: 1.0,
                jumps: Some(jumps),
                ..Pattern::default()
            })
        });
        Bot {
            character: Character {
                name: "Sphere".to_owned(),
                hitbox: Hitbox {
                    shape: Shape::Sphere,
                    radius: 31.0,
                    height: 62.0,
                    head: None,
                    only_headshots: false,
                },
                eye_height: 0.0,
                health: 100.0,
                regeneration: 0.0,
                hit_pause: 0.0,
                invincible: true,
                knockback: 1.0,
                movement: Movement {
                    gravity: 0.4,
                    fall_speed: Some(1500.0),
                    jetpack: Some(JETPACK),
                    ..Movement::default()
                },
            },
            patterns: patterns.into(),
            patterns_in_order: false,
            patterns_once: Vec::new(),
            pattern_time: Range::new(3.0, 5.0),
            waits: false,
            respawn_delay: Range::default(),
            hidden: 0.0,
            group: None,
            free_radius: 0.0,
            free_box: None,
            player_radius: 0.0,
            is_helper: false,
            pushes: Vec::new(),
            shove: None,
            boost: None,
            dash: None,
            freeze: None,
            approach: None,
            gun: None,
            keeps_view: false,
            finds_late: false,
            team: None,
            blocks: false,
            blast: 0.0,
            bite: 0.0,
            jaw: 0.0,
            touch: None,
            scores: true,
        }
    }

    /// Its jetpack.
    const JETPACK: Jetpack = Jetpack {
        acceleration: 640.0,
        speed: 9999.0,
        air_control: 1.0,
        delay: 0.0,
        fuel: None,
    };

    /// Jumps with a weak jetpack that works late.
    pub const JUMPS: Lift = Lift::Jumps {
        speed: 900.0,
        jetpack: Some(Jetpack {
            acceleration: 250.0,
            speed: 500.0,
            air_control: 1.0,
            delay: 0.8,
            fuel: None,
        }),
    };

    /// Puts it in its room with its pushes.
    pub fn pushed(bot: &Bot) -> Pushed<'_> {
        let zone = Zone {
            height: 486.0,
            acceleration: 400.0,
        };
        Pushed {
            bot,
            lift: Lift::Jetpack(JETPACK),
            gravity: 392.0,
            room: 2176.0,
            start: 1088.0,
            zones: [zone; 2],
            braked: None,
        }
    }

    /// Plays so many runs frame by frame. A function gets the time, the height and the speed, and
    /// returns the speed after a frame without the limits of the room and of the fall.
    pub fn play_frames(
        pushed: &Pushed,
        terminal: f64,
        runs: u64,
        mut steer: impl FnMut(f64, f64, f64, &mut Dice) -> f64,
    ) -> Vec<f32> {
        let [floor, ceiling] = pushed.bounds();
        let mut pattern = Vec::with_capacity(runs as usize * PHYSICS.clock.length);
        for run in 0..runs {
            let mut dice = Dice(1000 + run);
            let [mut height, mut speed] = [pushed.start, 0.0];
            let each = (PHYSICS.clock.step / FRAME).round() as usize;
            for frame in 0..PHYSICS.clock.length * each {
                if frame % each == 0 {
                    pattern.push(height as f32);
                }
                speed = steer(frame as f64 * FRAME, height, speed, &mut dice).max(-terminal);
                height += speed * FRAME;
                if height <= floor || height >= ceiling {
                    (height, speed) = (height.clamp(floor, ceiling), 0.0);
                }
            }
        }
        pattern
    }

    /// Returns the speed after a frame with an acceleration.
    pub fn gain(speed: f64, acceleration: f64) -> f64 {
        speed + acceleration * FRAME
    }
}

#[cfg(test)]
mod tests;
