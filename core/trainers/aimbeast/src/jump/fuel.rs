//! Limits how often a bot uses its jetpack to what its fuel allows (docs/porting-followup.md, C-096).

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use contracts::scenario::profiles::{Bot, Fuel, Held, Jetpack, Jumps, Range};
use physics::PHYSICS;
use physics::heights::dice::Dice;

/// Reason for a bot whose jetpack would run out of fuel.
const LESS_OFTEN: &str = "its jetpack is on less often instead of running out of fuel";

/// Reason for a bot whose jetpack does nothing after its first jump.
const STAYS_ON: &str = "its jetpack still works after its first jump";

/// Reason for a bot whose jetpack only starts some time after a jump.
const AT_ONCE: &str = "its jetpack starts without a delay";

/// Reason for a bot whose jetpack has an end.
const ENDLESS: &str = "the fuel of its jetpack never ends";

/// The fuel of a jetpack. While the jetpack is off, some comes back.
#[derive(Debug, Clone, Copy)]
struct Tank {
    /// For how many seconds the jetpack can be on with all of its fuel.
    size: f64,
    /// How many of these seconds come back in each second.
    refill: f64,
    /// For how many seconds it can be on now. It is below 0 after it ran dry.
    fuel: f64,
    /// For how long it does nothing because it ran dry.
    blocked: f64,
    /// How much is missing before it works again after it ran dry.
    debt: f64,
    /// For how long it does nothing then.
    block: f64,
}

impl Tank {
    /// Returns a full one.
    fn new(fuel: Fuel) -> Self {
        Self {
            size: fuel.size,
            refill: fuel.refill,
            fuel: fuel.size,
            blocked: 0.0,
            debt: fuel.debt,
            block: fuel.block,
        }
    }

    /// Lets time pass while the jetpack is off.
    fn fill(&mut self, time: f64) {
        self.fuel = (self.fuel + self.refill * time).min(self.size);
        self.blocked = (self.blocked - time).max(0.0);
    }

    /// Lets the bot hold its key for a frame, and tells whether the jetpack is on in it.
    fn burn(&mut self, frame: f64) -> bool {
        if self.blocked > 0.0 || self.fuel < 0.0 {
            self.fill(frame);
            return false;
        }
        self.fuel -= frame;
        if self.fuel <= 0.0 {
            (self.fuel, self.blocked) = (-self.debt, self.block);
        }
        true
    }

    /// Lets the bot hold its key for some time, and returns for how long the jetpack is on.
    fn hold(&mut self, mut time: f64) -> f64 {
        let mut on = 0.0;
        while time > 0.0 {
            let wait = self.blocked.max(-self.fuel / self.refill).min(time);
            self.fill(wait.max(0.0));
            time -= wait.max(0.0);
            let burnt = self.fuel.clamp(0.0, time);
            self.fuel -= burnt;
            time -= burnt;
            on += burnt;
            if time > 0.0 {
                self.fuel = -self.debt;
                self.blocked = self.block;
            }
        }
        on
    }
}

/// Returns for how long an interval lasts. The engine knows no time of 0, so such an interval never ends.
fn lasting(time: f64) -> f64 {
    if time > 0.0 {
        time.max(PHYSICS.keys.shortest)
    } else {
        f64::INFINITY
    }
}

/// Returns the share of the time with the jump key in which the jetpack is on, over runs of this length that all begin
/// with a full tank. The bot holds its key by a chance for each interval.
fn share(tank: Tank, interval: Range, chance: f64, run: f64) -> f64 {
    let mut dice = Dice(AIMBEAST.jump_fuel.seed);
    let runs = (AIMBEAST.jump_fuel.played / run).ceil() as usize;
    let [mut held, mut on] = [0.0; 2];
    for _ in 0..runs {
        let (mut tank, mut left) = (tank, run);
        while left > 0.0 {
            let is_held = dice.roll() < chance;
            let time = lasting(dice.within(interval)).min(left);
            left -= time;
            if is_held {
                held += time;
                on += tank.hold(time);
            } else {
                tank.fill(time);
            }
        }
    }
    if held > 0.0 { on / held } else { 1.0 }
}

/// How a bot with a jetpack gets up and down.
#[derive(Debug, Clone, Copy)]
struct Climber {
    /// The lowest and the highest place of its middle, and where it appears.
    heights: [f64; 3],
    /// Its jetpack.
    jetpack: Jetpack,
    /// The acceleration of its fall.
    gravity: f64,
    /// Highest speed of its fall.
    terminal: f64,
    /// Speed of a jump off the floor.
    jump: f64,
    /// How often it decides anew whether it holds its jump key.
    interval: Range,
}

impl Climber {
    /// Returns the mean height over runs of this length, frame by frame. The bot holds its key by a chance for each interval. With a tank, its jetpack only
    /// works as long as that lasts, and not right after a jump, like in the other game (docs/porting-followup.md, C-096).
    fn height(&self, chance: f64, run: f64, tank: Option<Tank>) -> f64 {
        let frame = PHYSICS.clock.frame;
        let mut dice = Dice(AIMBEAST.jump_fuel.seed);
        let runs = (AIMBEAST.jump_fuel.flown / run).ceil() as usize;
        let frames = (run / frame).ceil() as usize;
        let [lowest, highest, start] = self.heights;
        let mut sum = 0.0;
        for _ in 0..runs {
            let mut tank = tank;
            let (mut height, mut speed, mut left, mut is_held) =
                (start.clamp(lowest, highest), 0.0, 0.0, false);
            for _ in 0..frames {
                let was_held = is_held;
                if left <= 0.0 {
                    is_held = dice.roll() < chance;
                    left += lasting(dice.within(self.interval));
                }
                left -= frame;
                let jumps = is_held && !was_held && height <= lowest;
                let is_on = is_held && tank.as_mut().is_none_or(|tank| tank.burn(frame));
                if !is_held && let Some(tank) = &mut tank {
                    tank.fill(frame);
                }
                speed = if jumps {
                    self.jump
                } else {
                    self.pulled(speed, is_on)
                };
                if jumps && let Some(tank) = &mut tank {
                    tank.blocked = tank.blocked.max(self.jetpack.delay);
                }
                let next = height + speed * frame;
                height = next.clamp(lowest, highest);
                speed = if next == height { speed } else { 0.0 };
                sum += height - start;
            }
        }
        sum / (runs * frames) as f64
    }

    /// Returns the speed after a frame. The jetpack does not make the bot faster than its own highest speed.
    fn pulled(&self, speed: f64, is_on: bool) -> f64 {
        let frame = PHYSICS.clock.frame;
        let falling = (speed - self.gravity * frame).max(-self.terminal);
        if is_on && speed < self.jetpack.speed {
            (falling + self.jetpack.acceleration * frame).min(self.jetpack.speed)
        } else if is_on && speed == self.jetpack.speed {
            speed
        } else {
            falling
        }
    }

    /// Returns the chance with which the bot is as high on average with an endless jetpack as with its tank and its own chance.
    fn chance(&self, chance: f64, run: f64, tank: Tank) -> f64 {
        let wanted = self.height(chance, run, Some(tank));
        let mut limits = [0.0, chance];
        for _ in 0..AIMBEAST.jump_fuel.halvings {
            let middle = (limits[0] + limits[1]) / 2.0;
            limits[usize::from(self.height(middle, run, None) >= wanted)] = middle;
        }
        (limits[0] + limits[1]) / 2.0
    }
}

/// Tells whether a jetpack can lift somebody. One whose fuel does not even last for a frame, and does not come back in the air,
/// only does that for a moment (docs/porting-followup.md, C-097).
fn lifts(jetpack: &Jetpack) -> bool {
    jetpack
        .fuel
        .is_none_or(|fuel| fuel.size > AIMBEAST.common_engine.frame || fuel.refills_in_air)
}

/// Lets a bot that nothing kills hold its jump key only as often as its jetpack is on in a run with this time, and tells
/// whether that changes something. Without an endless life, a bot would mostly die before its first fuel ends. If its heights are known, it holds the key as
/// often as it takes to be as high as with its fuel.
fn limit(
    bot: &mut Bot,
    (jetpack, fuel): (Jetpack, Fuel),
    run: f64,
    heights: impl FnOnce(f64) -> Option<[f64; 3]>,
) -> bool {
    if !(bot.character.invincible && fuel.refills_in_air && fuel.refill > 0.0 && run > 0.0) {
        return false;
    }
    let tank = Tank::new(fuel);
    let movement = &bot.character.movement;
    let (gravity, jump) = (movement.gravity, movement.jump_speed.mean());
    let terminal = movement.fall_speed.unwrap_or(f64::INFINITY);
    let half = bot.character.hitbox.height / 2.0;
    let mut heights = Some(heights);
    let mut known = None;
    let mut is_limited = false;
    let patterns = bot.patterns.iter_mut();
    for jumps in patterns.filter_map(|it| it.value.jumps.as_mut()) {
        let Jumps { interval, held } = jumps;
        let Held::ByChance(chance) = held else {
            continue;
        };
        let part = share(tank, *interval, *chance, run);
        if part >= 1.0 {
            continue;
        }
        is_limited = true;
        known = heights.take().map_or(known, |heights| heights(half));
        *chance = match known {
            Some(heights) => {
                let climber = Climber {
                    heights,
                    jetpack,
                    gravity,
                    terminal,
                    jump,
                    interval: *interval,
                };
                climber.chance(*chance, run, tank)
            }
            None => *chance * part,
        };
    }
    is_limited
}

/// Gives a bot a jetpack whose fuel only comes back on the ground, in a run with this time. Returns what is lost of its own one,
/// if it uses that.
pub(crate) fn settle(
    bot: &mut Bot,
    run: f64,
    heights: impl FnOnce(f64) -> Option<[f64; 3]>,
) -> Vec<&'static str> {
    let movement = &mut bot.character.movement;
    movement.jetpack = movement.jetpack.filter(lifts);
    let Some(jetpack) = movement.jetpack else {
        return Vec::new();
    };
    let is_limited = jetpack
        .fuel
        .is_some_and(|fuel| limit(bot, (jetpack, fuel), run, heights));
    let kept = jetpack
        .fuel
        .filter(|fuel| !(fuel.refills_in_air && fuel.refill > 0.0));
    bot.character.movement.jetpack = Some(Jetpack {
        fuel: kept,
        ..jetpack
    });
    let ends = jetpack
        .fuel
        .is_some_and(|fuel| fuel.size < AIMBEAST.jump_fuel.endless);
    let starts_late = jetpack.delay.is_finite() && jetpack.delay > AIMBEAST.common_engine.frame;
    let losses = [
        (jetpack.delay.is_infinite(), STAYS_ON),
        (starts_late, AT_ONCE),
        (ends, ENDLESS),
        (is_limited, LESS_OFTEN),
    ];
    let is_used = bot.patterns.iter().any(|it| it.value.jumps.is_some());
    let losses = losses
        .into_iter()
        .filter(|(is_lost, _)| is_used && *is_lost);
    losses.map(|(_, reason)| reason).collect()
}
