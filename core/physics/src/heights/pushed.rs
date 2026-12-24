//! Plays a bot that lifts itself with a jetpack or with jumps in the air, while others push it away
//! from the floor and the ceiling.

use super::body::{Body, Drive};
use super::dice::Dice;
use super::{FASTEST_FALL, SOON, bounds};
use crate::model::profiles::{Bot, Held, Jetpack, Pattern, Range};

/// The zone in which a bot is pushed away from the floor or from the ceiling.
#[derive(Debug, Clone, Copy)]
pub struct Zone {
    /// Its height, from the floor up or from the ceiling down. It is 0 if there are no pushes.
    pub height: f64,
    /// How strong the pushes are, whatever their direction is.
    pub acceleration: f64,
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
}

impl Pushed<'_> {
    /// Returns the lowest and the highest place of its middle.
    pub fn bounds(&self) -> [f64; 2] {
        bounds(self.room, self.bot.character.hitbox.height)
    }

    /// Returns its highest speed down.
    pub fn terminal(&self) -> f64 {
        let limit = self.bot.character.movement.fall_speed;
        limit.map_or(FASTEST_FALL, |limit| limit.min(FASTEST_FALL))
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
        legs.jump(&mut body, key.is_held, key.is_held);
        while body.time_left() > SOON {
            let drive = self.drive(body.height, edges, key.is_held && legs.wait <= SOON);
            let most = key.time_left().min(legs.time_left()).min(body.time_left());
            let time = body.advance(&drive, edges, most.max(SOON));
            let is_pressed = key.pass(time, dice);
            legs.wait -= time;
            legs.jump(&mut body, is_pressed, key.is_held);
        }
    }

    /// Returns what moves the bot at a height.
    fn drive(&self, height: f64, [low, high]: [f64; 2], is_on: bool) -> Drive {
        let [below, above] = self.zones.map(|zone| zone.acceleration);
        let up = if height < low { below } else { 0.0 };
        let down = if height > high { above } else { 0.0 };
        let [thrust, fastest] = match self.lift {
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
}

impl<'a> Legs<'a> {
    /// Starts with a new bot.
    fn new(pushed: &'a Pushed<'a>) -> Self {
        Self {
            pushed,
            has_landed: false,
            wait: 0.0,
        }
    }

    /// Returns the time until its jetpack works again, if it does not now.
    fn time_left(&self) -> f64 {
        if self.wait > SOON {
            self.wait
        } else {
            f64::INFINITY
        }
    }

    /// Lets the bot jump if it has just pressed its key, or if it stands on the floor and jumps as long
    /// as it holds the key.
    fn jump(&mut self, body: &mut Body, is_pressed: bool, is_held: bool) {
        self.has_landed |= body.stands();
        let movement = &self.pushed.bot.character.movement;
        let (own, delay) = match self.pushed.lift {
            Lift::Jetpack(_) => (0.0, 0.0),
            Lift::Jumps { speed, jetpack } => (speed, jetpack.map_or(0.0, |it| it.delay)),
        };
        let speed = if body.stands() {
            let jumps = is_pressed || is_held && movement.keeps_jumping;
            movement.jump_speed * f64::from(jumps)
        } else {
            own * f64::from(is_pressed && self.has_landed)
        };
        if speed > 0.0 {
            body.jump(speed);
            self.wait = delay;
        }
    }
}

/// When a bot holds its jump key.
struct Key<'a> {
    /// The bot.
    bot: &'a Bot,
    /// Place of the pattern that it has.
    pattern: usize,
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
        let is_new = self.change <= SOON && self.change_pattern(dice);
        if self.left > SOON && !is_new {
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
#[cfg(test)]
pub mod samples {
    use super::{Lift, Pushed, Zone};
    use crate::heights::dice::Dice;
    use crate::heights::{LENGTH, STEP};
    use crate::model::Sourced;
    use crate::model::profiles::{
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
            pattern_time: Range::new(3.0, 5.0),
            waits: false,
            respawn_delay: Range::default(),
            free_radius: 0.0,
            free_box: None,
            is_helper: false,
            pushes: Vec::new(),
            boost: None,
            dash: None,
            freeze: None,
            approach: None,
            gun: None,
            keeps_view: false,
            blocks: false,
            blast: 0.0,
            scores: true,
        }
    }

    /// Its jetpack.
    const JETPACK: Jetpack = Jetpack {
        acceleration: 640.0,
        speed: 9999.0,
        air_control: 1.0,
        delay: 0.0,
    };

    /// Jumps with a weak jetpack that works late.
    pub const JUMPS: Lift = Lift::Jumps {
        speed: 900.0,
        jetpack: Some(Jetpack {
            acceleration: 250.0,
            speed: 500.0,
            air_control: 1.0,
            delay: 0.8,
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
        let mut pattern = Vec::new();
        for run in 0..runs {
            let mut dice = Dice(1000 + run);
            let [mut height, mut speed] = [pushed.start, 0.0];
            let each = (STEP / FRAME).round() as usize;
            for frame in 0..LENGTH * each {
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
mod tests {
    use super::samples::{JUMPS, gain, play_frames, pushed, sphere, sphere_with};
    use super::{Key, Pushed};
    use crate::heights::dice::Dice;
    use crate::heights::look::assert_alike;
    use crate::model::profiles::{Bot, Held, Jumps, Range};

    /// Lets a bot use its key for a time, and returns how often it pressed it and how long it held it
    /// in each second.
    fn use_key(bot: &Bot) -> [f64; 2] {
        let mut dice = Dice(5);
        let mut key = Key::new(bot, &mut dice);
        let [mut now, mut held, mut presses] = [0.0; 3];
        while now < 100_000.0 {
            let time = key.time_left();
            held += if key.is_held { time } else { 0.0 };
            now += time;
            presses += f64::from(u8::from(key.pass(time, &mut dice)));
        }
        [presses / now, held / now]
    }

    /// A bot without another pattern presses its key in every second interval, with a pause after
    /// each, or by chance.
    #[test]
    fn keys_follow_the_pattern() {
        let pause = Range::new(0.5, 0.5);
        for (held, expected) in [
            (
                Held::InTurns {
                    pause: Range::default(),
                },
                [1.0 / 3.0, 0.5],
            ),
            (Held::InTurns { pause }, [0.25, 0.375]),
            (Held::ByChance(0.25), [0.125, 0.25]),
        ] {
            let interval = Range::new(1.0, 2.0);
            let mut bot = sphere_with(Jumps { interval, held });
            bot.patterns.truncate(1);
            let found = use_key(&bot);
            let is_near = found
                .iter()
                .zip(expected)
                .all(|(one, two)| (one - two).abs() < 0.01);
            assert!(is_near, "{held:?}: {found:?} instead of {expected:?}");
        }
    }

    /// Each change to another pattern that chance leads to starts an interval with the other key, and a
    /// pattern can have its own time. Patterns in their order change nothing.
    #[test]
    fn other_patterns_start_anew() {
        let interval = Range::new(100.0, 100.0);
        let held = Held::InTurns {
            pause: Range::default(),
        };
        let mut bot = sphere_with(Jumps { interval, held });
        bot.pattern_time = Range::new(2.0, 2.0);
        let by_chance = use_key(&bot)[0];
        assert!((by_chance - 1.0 / 6.0).abs() < 0.02, "{by_chance}");
        bot.patterns[1].value.time = Some(Range::new(5.0, 5.0));
        let with_own_time = use_key(&bot)[0];
        assert!((with_own_time - 1.0 / 9.0).abs() < 0.015, "{with_own_time}");
        bot.patterns_in_order = true;
        assert_eq!(use_key(&bot)[0], 0.005);
    }

    /// A pattern without jumps never holds the key.
    #[test]
    fn bots_without_jumps_do_not_press_the_key() {
        let mut bot = sphere();
        bot.patterns.iter_mut().for_each(|it| it.value.jumps = None);
        assert_eq!(use_key(&bot), [0.0; 2]);
    }

    /// Plays the sphere frame by frame: it holds its key in turns, and starts anew if it takes another
    /// pattern.
    fn play_slowly(pushed: &Pushed, runs: u64) -> Vec<f32> {
        let [mut next_key, mut next_pattern] = [0.0; 2];
        let (mut is_held, mut pattern) = (false, 0);
        play_frames(pushed, 1500.0, runs, |now, height, speed, dice| {
            if now == 0.0 {
                (is_held, next_key, next_pattern) = (false, 0.0, dice.span([3.0, 5.0]));
            }
            if now >= next_pattern {
                next_pattern = now + dice.span([3.0, 5.0]);
                let last = pattern;
                pattern = dice.pick(3);
                next_key = if pattern == last { next_key } else { now };
            }
            if now >= next_key {
                (is_held, next_key) = (!is_held, now + dice.span([1.0, 2.0]));
            }
            let up = if height - 31.0 < 486.0 { 400.0 } else { 0.0 };
            let down = if height + 31.0 > 1690.0 { 400.0 } else { 0.0 };
            gain(speed, up - down - 392.0 + if is_held { 640.0 } else { 0.0 })
        })
    }

    /// Plays the sphere frame by frame with jumps by chance: in the air at each new press after it has
    /// landed, on the floor as long as it holds its key, and with a jetpack 0.8 s after the last jump.
    fn jump_slowly(pushed: &Pushed, runs: u64) -> Vec<f32> {
        let [mut next_key, mut jumped] = [0.0; 2];
        let [mut is_held, mut has_landed] = [false; 2];
        play_frames(pushed, 1500.0, runs, |now, height, speed, dice| {
            if now == 0.0 {
                (is_held, has_landed, next_key, jumped) = (false, false, 0.0, -1.0);
            }
            let was_held = is_held;
            if now >= next_key {
                (is_held, next_key) = (dice.roll() < 0.4, now + dice.span([0.5, 1.0]));
            }
            let is_down = height <= 31.0;
            has_landed |= is_down;
            let speed = match (is_held, is_down) {
                (true, true) => 700.0,
                (true, false) if !was_held && has_landed => 900.0,
                _ => speed,
            };
            if is_held && (is_down || !was_held && has_landed) {
                jumped = now;
            }
            let lifts = is_held && now >= jumped + 0.8 && speed < 500.0;
            let up = if height - 31.0 < 486.0 { 400.0 } else { 0.0 };
            let down = if height + 31.0 > 1690.0 { 400.0 } else { 0.0 };
            gain(speed, up - down - 392.0 + if lifts { 250.0 } else { 0.0 })
        })
    }

    /// Bots that jump in the air move as in a player that goes frame by frame.
    #[test]
    fn jumping_bots_move_as_frame_by_frame() {
        let mut bot = sphere_with(Jumps {
            interval: Range::new(0.5, 1.0),
            held: Held::ByChance(0.4),
        });
        bot.patterns.truncate(1);
        bot.character.movement.jump_speed = 700.0;
        bot.character.movement.keeps_jumping = true;
        let pushed = Pushed {
            lift: JUMPS,
            ..pushed(&bot)
        };
        let (mut dice, mut pattern) = (Dice(1), Vec::new());
        (0..600).for_each(|_| pushed.play(&mut dice, &mut pattern));
        let slow = jump_slowly(&pushed, 600);
        assert_alike(&pattern, &slow, pushed.bounds(), pushed.room);
    }

    /// The bot moves as in a player that goes frame by frame.
    #[test]
    fn pushed_bots_move_as_frame_by_frame() {
        let bot = sphere();
        let pushed = pushed(&bot);
        let (mut dice, mut pattern) = (Dice(1), Vec::new());
        (0..600).for_each(|_| pushed.play(&mut dice, &mut pattern));
        assert_alike(
            &pattern,
            &play_slowly(&pushed, 600),
            pushed.bounds(),
            pushed.room,
        );
    }
}
