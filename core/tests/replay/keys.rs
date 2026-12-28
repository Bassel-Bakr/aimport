//! Plays what lifts a bot of KovaaKs: its jump key, its jetpack and the abilities that push it up.
//!
//! The bot holds its jump key for whole intervals by a chance, and a change to another dodge
//! profile releases it and draws anew (docs/porting-followup.md, C-023). Which key makes it jump is
//! recorded in `c011_jumps.tsv`. The jetpack needs the same key and some fuel, and is blocked for a
//! time after each jump (`FUN_14120cbf0`, `FUN_14120cfc0`). An ability without a duration sets the
//! speed once (`FUN_1411debe0`).

use super::dashes::{Ability, Draws, Mood, Stock, Wish, abilities, has_keys, number_or};
use super::flights::{Body, Climber, Engine, FASTEST_FALL, FRAME, Pilot, Way};
use super::kovaaks::{PULL, Settings, Source, flag, floats, list, number};
use super::world::Heading;

/// Fuel in seconds of a jetpack right after it has run dry.
const DRY: f64 = -0.25;

/// What lifts a bot.
#[derive(Debug, Clone)]
pub struct Keys {
    /// Lowest and highest speed up of a jump off the ground.
    jump: [f64; 2],
    /// Speed up of a jump in the air.
    air_jump: f64,
    /// Jumps in the air until it lands.
    air_jumps: f64,
    /// Whether it jumps at each landing while it holds its key.
    keeps_jumping: bool,
    /// Whether a key that it pressed in the air counts when it lands.
    remembers: bool,
    /// Its jetpack, if it has one.
    jetpack: Option<Jetpack>,
    /// When it holds its key.
    dodges: Vec<Dodge>,
    /// Whether its dodge profiles follow each other in their order.
    in_order: bool,
    /// When it wants to use its abilities.
    wish: Wish,
    /// The abilities that push it up.
    pushes: Vec<Push>,
    /// Its health, which is endless if nothing hurts it.
    health: f64,
}

/// A jetpack.
#[derive(Debug, Clone)]
struct Jetpack {
    /// Its acceleration.
    thrust: f64,
    /// Speed up from which on it does nothing.
    speed: f64,
    /// Time in which it does nothing after a jump.
    delay: f64,
    /// Time for which its fuel lasts.
    fuel: f64,
    /// Fuel that comes back in a second.
    refill: f64,
    /// Whether it also comes back in the air.
    refills_in_air: bool,
    /// Whether the bot is never faster upwards than that while it is on.
    caps: bool,
}

/// When a bot holds its jump key with a dodge profile.
#[derive(Debug, Clone)]
struct Dodge {
    /// How often the bot takes the profile compared to the others.
    weight: f64,
    /// Shortest and longest time until it takes the next one.
    time: [f64; 2],
    /// Share of the intervals in which it holds its key.
    chance: f64,
    /// Shortest and longest interval.
    interval: [f64; 2],
    /// Shortest and longest pause between its keys for jumping and crouching, if it holds them in
    /// turns instead.
    turns: Option<[f64; 2]>,
}

/// An ability that pushes the bot up.
#[derive(Debug, Clone)]
struct Push {
    /// When it is ready.
    ability: Ability,
    /// Speed up that it adds.
    speed: f64,
    /// Whether it works on the ground and in the air.
    places: [bool; 2],
    /// Whether it first takes the speed up or down away.
    stops: bool,
    /// Health that it takes, which is negative if it gives some back.
    cost: f64,
}

/// Reads the time that a bot keeps a dodge profile, which may have its own.
fn time(dodge: &Settings, bot: &Settings) -> [f64; 2] {
    let own = ["MinProfileChangeTime", "MaxProfileChangeTime"].map(|key| number(dodge, key));
    if own[1] > 0.0 {
        return own;
    }
    [
        number_or(bot, "DodgeProfileMinChangeTime", 1.0),
        number_or(bot, "DodgeProfileMaxChangeTime", 5.0),
    ]
}

/// Reads the dodge profiles of a bot. One without any never presses its key.
fn dodges(source: &Source, bot: &Settings) -> Vec<Dodge> {
    if flag(bot, "NoDodging") {
        return Vec::new();
    }
    let weights = list(bot, "DodgeProfileWeights").into_iter();
    let weights = weights.map(|weight| weight.parse().unwrap_or(1.0));
    let weights = weights.chain(std::iter::repeat(1.0));
    let dodges = list(bot, "DodgeProfileNames").into_iter().zip(weights);
    let dodges = dodges.filter_map(|(name, weight)| {
        let dodge = source.find("Dodge Profile", name)?;
        let takes_turns = flag(dodge, "AlterateJumpCrouchInput");
        let interval = if takes_turns {
            ["ToggleUpDownMinTime", "ToggleUpDownMaxTime"].map(|key| number(dodge, key))
        } else {
            [
                number_or(dodge, "MinJumpTime", 0.3),
                number_or(dodge, "MaxJumpTime", 0.6),
            ]
        };
        let pause = ["UpDownSwapPauseMinTime", "UpDownSwapPauseMaxTime"];
        Some(Dodge {
            weight,
            time: time(dodge, bot),
            chance: number_or(dodge, "JumpFrequency", 0.02),
            interval,
            turns: takes_turns.then(|| pause.map(|key| number(dodge, key))),
        })
    });
    dodges.collect()
}

/// Reads the abilities that push a bot up again and again. One that only works once the bot is hurt
/// counts too, because the player hurts it at once.
fn pushes(source: &Source, character: &Settings) -> Vec<Push> {
    let found = abilities(source, character).filter(|it| {
        number(it, "AbilityDuration") == 0.0
            && number(it, "UpVelocity") > 0.0
            && !flag(it, "AIDamageReaction")
    });
    let found = found.map(|it| Push {
        ability: Ability::read(it),
        speed: number(it, "UpVelocity"),
        places: ["AIUseOnGround", "AIUseInAir"].map(|key| flag(it, key)),
        stops: flag(it, "NegateGravityForDuration"),
        cost: -number(it, "HealthRestore"),
    });
    found.collect()
}

/// Returns the side to which a bot always moves, if its only dodge profile keeps the first one for a
/// whole run.
fn only_side(source: &Source, bot: &Settings) -> Option<Heading> {
    let [name] = list(bot, "DodgeProfileNames")[..] else {
        return None;
    };
    let dodge = source.find("Dodge Profile", name)?;
    let (side, factor) = match dodge.get("InitialRightMovementState").map(String::as_str) {
        Some("Random") => return None,
        Some("Left") => (Heading::Left, "LeftStrafeTimeMult"),
        _ => (Heading::Right, "RightStrafeTimeMult"),
    };
    let time = number(dodge, "MinLRTimeChange") * number_or(dodge, factor, 1.0);
    let is_level = flag(dodge, "ToggleLeftRight") && !flag(dodge, "ToggleForwardBack");
    let keeps_distance = number_or(dodge, "MaxTargetDistance", 0.0) < 10_000.0;
    let is_always = time >= number_or(&source.top, "Timelimit", 60.0);
    (is_level && !keeps_distance && is_always).then_some(side)
}

/// Returns where a push leads besides up. It adds to the speed of the bot, if both go the same way
/// (`FUN_1411debe0`, `FUN_1411deca0`).
fn way(source: &Source, bot: &Settings, character: &Settings) -> Option<Way> {
    let push = abilities(source, character)
        .find(|it| number(it, "AbilityDuration") == 0.0 && number(it, "UpVelocity") > 0.0)?;
    let speed = number(push, "MainVelocity");
    let is_along = flag(push, "MainVelocitySetToMovementKeys") && has_keys(source, bot);
    let way = if is_along {
        Way {
            heading: only_side(source, bot).unwrap_or(Heading::Moving),
            speed: speed + number(character, "MaxSpeed"),
        }
    } else {
        Way {
            heading: if speed > 0.0 {
                Heading::Ahead
            } else {
                Heading::Back
            },
            speed: speed.abs(),
        }
    };
    (speed != 0.0).then_some(way)
}

/// Reads what moves a bot up and down, or none if nothing pulls it down.
pub fn read(source: &Source, bot: &Settings, character: &Settings) -> Option<Climber> {
    if floats(character) {
        return None;
    }
    let jumps = ["JumpVelocityMin", "JumpVelocityMax"];
    let jumps = jumps.map(|key| number_or(character, key, 800.0));
    let wish = Wish::read(bot);
    let pushes = pushes(source, character);
    let pushes_itself = wish.chance > 0.0 && !pushes.is_empty();
    let keys = Keys {
        jump: jumps.map(|speed| number_or(character, "JumpVelocity", speed)),
        air_jump: number_or(character, "AirJumpVelocity", 800.0),
        air_jumps: number(character, "AirJumpCount"),
        keeps_jumping: flag(character, "CanPogoJump"),
        remembers: !character.contains_key("AllowBufferedJumps")
            || flag(character, "AllowBufferedJumps"),
        jetpack: flag(character, "HasJetpack").then(|| Jetpack {
            thrust: number_or(character, "JetpackThrust", 4000.0),
            speed: number_or(character, "JetpackMaxZVelocity", 400.0),
            delay: Some(number(character, "JetpackActivationDelay"))
                .filter(|delay| *delay > 0.0)
                .unwrap_or(f64::INFINITY),
            fuel: number(character, "JetpackFullFuelTime"),
            refill: number(character, "JetpackFuelIncPerSec"),
            refills_in_air: flag(character, "JetpackFuelRegensInAir"),
            caps: false,
        }),
        dodges: dodges(source, bot),
        in_order: bot.contains_key("RandomizeDodgeProfiles")
            && !flag(bot, "RandomizeDodgeProfiles"),
        wish,
        pushes,
        health: if flag(character, "InvincibleBots") || flag(&source.top, "InvincibleBots") {
            f64::INFINITY
        } else {
            number(character, "MaxHealth")
        },
    };
    let fall_speed = number(character, "TerminalVelocity");
    Some(Climber {
        gravity: number_or(character, "Gravity", 3.0) * PULL,
        fall_speed: if fall_speed > 0.0 {
            fall_speed
        } else {
            FASTEST_FALL
        },
        engine: Engine::Keys(keys),
        pushes_itself,
        way: way(source, bot, character),
    })
}

/// Number of jumps in the air from which on a bot never runs out of them. No known file has a number
/// between 10 and 1000.
const ENDLESS: f64 = 100.0;

/// Chooses one of several things by their weights.
pub(super) fn choose(weights: impl Iterator<Item = f64> + Clone, draws: &mut Draws) -> usize {
    let mut left = draws.next() * weights.clone().sum::<f64>();
    let mut weights = weights;
    let found = weights.position(|weight| {
        left -= weight;
        left < 0.0
    });
    found.unwrap_or_default()
}

/// What a bot does with its keys now.
pub struct Hand<'a> {
    /// Its settings.
    keys: &'a Keys,
    /// The dodge profile that it has, if it has chosen one.
    dodge: Option<usize>,
    /// When it chooses the next one.
    next_dodge: f64,
    /// Whether it holds its jump key.
    is_held: bool,
    /// Whether the jump key had the last turn.
    had_turn: bool,
    /// Whether it makes the pause between two keys.
    is_pausing: bool,
    /// When it draws anew whether it does.
    next_key: f64,
    /// Whether its key was already used for a jump off the ground, and for one in the air.
    used: [bool; 2],
    /// Jumps in the air that are left.
    air_jumps: f64,
    /// Time until which the jetpack is blocked.
    blocked: f64,
    /// Fuel that is left.
    fuel: f64,
    /// Whether it wants to use its abilities.
    mood: Mood,
    /// When it tries them.
    next_try: f64,
    /// Which of them are ready.
    stocks: Vec<Stock>,
    /// Health that is left.
    health: f64,
}

impl Keys {
    /// Returns the bot with a jetpack like those of Aimbeast, if it has one. That never runs out of
    /// fuel, starts at once and without a jump, and caps the speed up, whatever led to it. With one,
    /// the pushes have no pause.
    pub(super) fn with_plain_jetpack(&self) -> Option<Self> {
        let jetpack = Jetpack {
            delay: 0.0,
            fuel: f64::INFINITY,
            caps: true,
            ..self.jetpack.clone()?
        };
        let pushes = self.pushes.iter().map(|push| Push {
            ability: push.ability.without_pause(),
            ..push.clone()
        });
        Some(Self {
            jump: [0.0; 2],
            jetpack: Some(jetpack),
            pushes: pushes.collect(),
            ..self.clone()
        })
    }

    /// Tells whether the bot can rise in the air again and again, with a jetpack or with jumps that
    /// never run out.
    pub(super) fn rises(&self) -> bool {
        self.jetpack.is_some() || self.air_jumps >= ENDLESS
    }

    /// Returns a new bot.
    pub(super) fn start(&self) -> Hand<'_> {
        Hand {
            keys: self,
            dodge: None,
            next_dodge: 0.0,
            is_held: false,
            had_turn: false,
            is_pausing: true,
            next_key: 0.0,
            used: [false; 2],
            air_jumps: 0.0,
            blocked: 0.0,
            fuel: self.jetpack.as_ref().map_or(0.0, |it| it.fuel),
            mood: Mood::default(),
            next_try: 0.0,
            stocks: self
                .pushes
                .iter()
                .map(|it| Stock::new(&it.ability))
                .collect(),
            health: self.health,
        }
    }
}

impl Hand<'_> {
    /// Changes the dodge profile and the key if it is time for that. The same profile again changes
    /// nothing. Profiles in their order do not release the key, because the game then compares the
    /// new one with itself (`FUN_1411d8060`).
    fn decide(&mut self, now: f64, draws: &mut Draws) {
        let dodges = &self.keys.dodges;
        if dodges.is_empty() {
            return;
        }
        if now >= self.next_dodge {
            let next = match self.dodge {
                Some(last) if self.keys.in_order => (last + 1) % dodges.len(),
                None if self.keys.in_order => 0,
                _ => choose(dodges.iter().map(|it| it.weight), draws),
            };
            self.next_dodge = now + draws.between(dodges[next].time).max(FRAME);
            if self.dodge != Some(next) && !self.keys.in_order {
                (self.next_key, self.is_pausing) = (now, true);
            }
            self.dodge = Some(next);
        }
        let dodge = &dodges[self.dodge.unwrap_or_default()];
        if now >= self.next_key {
            let time = self.turn(dodge, draws);
            self.next_key = now + draws.between(time).max(FRAME);
        }
    }

    /// Takes the next key, or makes the pause before it, and returns for how long. After a pause, and
    /// with a new dodge profile, the next key comes at once.
    fn turn(&mut self, dodge: &Dodge, draws: &mut Draws) -> [f64; 2] {
        let Some(pause) = dodge.turns else {
            self.is_held = draws.next() < dodge.chance;
            return dodge.interval;
        };
        self.is_pausing = !self.is_pausing && pause[1] > 0.0;
        if self.is_pausing {
            self.is_held = false;
            return pause;
        }
        self.had_turn = !self.had_turn;
        self.is_held = self.had_turn;
        dodge.interval
    }

    /// Returns the speed of a jump if the key leads to one.
    fn jump(&mut self, body: &Body, draws: &mut Draws) -> Option<f64> {
        if body.is_down {
            self.air_jumps = self.keys.air_jumps;
        }
        if !self.is_held {
            let is_up = body.is_down || self.keys.remembers;
            self.used = [self.used[0] && !is_up, false];
            return None;
        }
        let is_blocked = if body.is_down {
            self.used[0]
        } else {
            self.used[1] || self.air_jumps < 1.0
        };
        if is_blocked || self.keys.jump[1] == 0.0 {
            return None;
        }
        self.used = [self.used[0] || !self.keys.keeps_jumping, true];
        if body.is_down {
            return Some(draws.between(self.keys.jump));
        }
        self.air_jumps -= 1.0;
        Some(self.keys.air_jump)
    }

    /// Returns the speed of a bot after a frame with its jetpack.
    fn thrust(&mut self, now: f64, body: &Body, speed: f64) -> f64 {
        let Some(jetpack) = &self.keys.jetpack else {
            return speed;
        };
        if !self.is_held || now < self.blocked || self.fuel < 0.0 {
            if body.is_down || jetpack.refills_in_air {
                self.fuel = (self.fuel + jetpack.refill * FRAME).min(jetpack.fuel);
            }
            return speed;
        }
        self.fuel -= FRAME;
        if self.fuel <= 0.0 {
            self.fuel = DRY;
        }
        let added = if body.speed < jetpack.speed {
            jetpack.thrust * FRAME
        } else {
            0.0
        };
        let highest = if jetpack.caps {
            jetpack.speed
        } else {
            f64::INFINITY
        };
        (speed + added).min(highest)
    }

    /// Tries the abilities, and returns the speed up after their pushes.
    fn push(&mut self, now: f64, body: &Body, draws: &mut Draws) -> Option<f64> {
        let wants = self.mood.wants(now, &self.keys.wish, draws);
        for (stock, push) in self.stocks.iter_mut().zip(&self.keys.pushes) {
            stock.fill(&push.ability, FRAME);
        }
        if now < self.next_try {
            return None;
        }
        self.next_try += self.keys.wish.step;
        let pushes = self.stocks.iter_mut().zip(&self.keys.pushes);
        let mut speed = None;
        for (stock, push) in pushes {
            let works = push.places[usize::from(!body.is_down)];
            if wants && works && stock.is_used(&push.ability, now, draws) {
                self.health = (self.health - push.cost).min(self.keys.health);
                let own = if push.stops { 0.0 } else { 2.0 * body.speed };
                speed = Some(own + push.speed);
            }
        }
        speed
    }
}

impl Pilot for Hand<'_> {
    fn steer(&mut self, now: f64, body: &Body, draws: &mut Draws) -> f64 {
        self.decide(now, draws);
        let jump = self.jump(body, draws);
        if let Some((_, jetpack)) = jump.zip(self.keys.jetpack.as_ref()) {
            self.blocked = now + jetpack.delay;
        }
        let push = self.push(now, body, draws);
        self.thrust(now, body, push.or(jump).unwrap_or(body.speed))
    }

    fn is_dead(&self) -> bool {
        self.health <= 0.0
    }
}
