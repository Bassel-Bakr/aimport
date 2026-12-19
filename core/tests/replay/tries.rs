//! Plays what lifts a bot of Aimbeast: its tries to jump, its events and its jetpack (`AB_M_BOT`,
//! docs/porting-followup.md, C-011 and C-023).
//!
//! Its movement profile tries to jump after each whole timer, which starts anew with each profile.
//! The first jump only works on the ground, and the others until the count is used up. From version
//! 2.2 on, a profile has another timer for those in the air, and each landing starts the one for the
//! ground anew. Events have their own timers, which no profile changes. Both set the speed up, and a
//! jetpack adds to it.

use super::aimbeast::Records;
use super::dashes::Draws;
use super::flights::{Body, Climber, Engine, FASTEST_FALL, FRAME, Pilot};
use super::keys::choose;

/// Longest time without another one, for what never happens.
const NEVER: f64 = f64::INFINITY;

/// First version of a movement profile with a timer for the jumps in the air.
const TWO_TIMERS: f64 = 2.199;

/// What lifts a bot.
#[derive(Debug, Clone)]
pub struct Tries {
    /// Speed up of a jump.
    jump: f64,
    /// Room above the bot that a jump needs.
    clearance: f64,
    /// Its movement profiles.
    profiles: Vec<Profile>,
    /// Whether it changes them.
    changes: bool,
    /// Whether they follow each other in their order.
    in_order: bool,
    /// Its events that make it jump.
    events: Vec<Event>,
    /// Its jetpack, if it has one.
    jetpack: Option<Jetpack>,
}

/// How a bot tries to jump with a movement profile.
#[derive(Debug, Clone)]
struct Profile {
    /// How often the bot takes the profile compared to the others.
    weight: f64,
    /// Shortest and longest time until it takes the next one.
    time: [f64; 2],
    /// Shortest and longest time between two tries on the ground, which are endless if it does not
    /// try.
    timer: [f64; 2],
    /// Shortest and longest time between two tries in the air after a jump.
    air_timer: [f64; 2],
    /// Whether a landing starts the timer anew.
    restarts: bool,
    /// Share of the tries that lead to a jump.
    chance: f64,
    /// Jumps until it lands.
    count: f64,
}

/// An event that makes a bot jump.
#[derive(Debug, Clone)]
struct Event {
    /// What starts it.
    trigger: String,
    /// Whether it also works in the air.
    in_air: bool,
    /// Share of the times in which it does.
    chance: f64,
    /// Shortest and longest time between two of them, if a timer starts it.
    interval: [f64; 2],
    /// Lowest and highest speed up.
    speed: [f64; 2],
}

/// A jetpack.
#[derive(Debug, Clone)]
struct Jetpack {
    /// Shortest and longest time until it tries to start.
    interval: [f64; 2],
    /// Share of the tries in which it starts.
    starts: f64,
    /// Shortest and longest time until it tries to stop.
    duration: [f64; 2],
    /// Share of the tries in which it stops.
    stops: f64,
    /// Its lowest and highest acceleration, of which each start draws one.
    force: [f64; 2],
    /// Highest speed up while it is on, whatever led to it.
    speed: f64,
    /// Room above the bot below which it stops.
    ceiling: f64,
    /// Room below the bot below which it starts at once.
    floor: f64,
    /// How fast it takes the speed of a fall away.
    braking: f64,
}

/// Returns two numbers, or twice the first one if a switch is off.
fn range(records: &Records, switch: &str, [min, max]: [&str; 2]) -> [f64; 2] {
    let min = records.number(min, 0.0);
    let max = records.number(max, min);
    [min, if records.flag(switch) { max } else { min }]
}

/// Reads the events of a bot that make it jump.
fn events(bot: &Records) -> Vec<Event> {
    let count = if bot.flag("EnableEvents?") {
        bot.number("EventsCount", 0.0) as usize
    } else {
        0
    };
    let events = (1..=count).filter_map(|slot| {
        let in_air = match bot.text(&format!("EventTriggered_{slot}")).as_str() {
            "JUMP" => false,
            "JUMP (IN AIR)" => true,
            _ => return None,
        };
        Some(Event {
            trigger: bot.text(&format!("EventTrigger_{slot}")),
            in_air,
            chance: bot.number(&format!("EventChance_{slot}"), 0.0),
            interval: range(
                bot,
                &format!("EventRandomizeInterval_{slot}?"),
                [
                    &format!("EventInterval_{slot}"),
                    &format!("EventIntervalMax_{slot}"),
                ],
            ),
            speed: range(
                bot,
                &format!("EventIsRandomized_{slot}?"),
                [
                    &format!("EventPowerMin_{slot}"),
                    &format!("EventPowerMax_{slot}"),
                ],
            ),
        })
    });
    events.collect()
}

/// Reads the jetpack of a bot, if it uses one.
fn jetpack(bot: &Records) -> Option<Jetpack> {
    let is_one = bot.text("Fly System").eq_ignore_ascii_case("JETPACK");
    let number = |name| bot.number(name, 0.0);
    is_one.then(|| Jetpack {
        interval: range(
            bot,
            "JetpackRandomizeActivationInterval",
            [
                "JetpackActivationIntervalMin",
                "JetpackActivationIntervalMax",
            ],
        ),
        starts: number("JetpackActivationChance"),
        duration: ["JetpackForceDurationMin", "JetpackForceDurationMax"].map(number),
        stops: number("JetpackDeactivationChance"),
        force: range(
            bot,
            "JetpackRandomizeForce",
            ["JetpackForceMin", "JetpackForceMax"],
        ),
        speed: number("JetpackMaxSpeed"),
        ceiling: number("JetpackMinCeilingClearance"),
        floor: number("JetpackMinFloorClearance"),
        braking: number("JetpackFallingBrakingSpeedSpin"),
    })
}

/// Reads what moves a bot up and down with its movement profiles, which come from a function that
/// finds them by their name. Returns none if nothing pulls the bot down.
pub(super) fn read(bot: &Records, find: impl Fn(&str) -> Option<Records>) -> Option<Climber> {
    let gravity = bot.number("GravityScale", 1.0);
    if gravity == 0.0 {
        return None;
    }
    let count = bot.number("MovementProfilesCount", 0.0) as usize;
    let profiles = (1..=count).filter_map(|slot| {
        let records = find(&bot.text(&format!("MovementProfile{slot:02}")))?;
        let own = format!("MovementProfile{slot:02}OverrideSwapTime");
        let [min, max] = ["Min", "Max"].map(|end| {
            if bot.flag(&own) {
                format!("MovementProfile{slot:02}SwapTime{end}")
            } else {
                format!("SwapProfileTime{end}")
            }
        });
        let has_two = records.number("GameVersion", 0.0) >= TWO_TIMERS;
        let number = |name| records.number(name, 0.0);
        let timer = match (records.flag("CanJump?"), has_two) {
            (false, _) => [NEVER; 2],
            (true, false) => [number("JumpTimer"); 2],
            (true, true) => ["JumpTimer", "JumpTimerMax"].map(number),
        };
        Some(Profile {
            weight: bot.number(&format!("MovementProfileWeight{slot:02}"), 1.0),
            time: [bot.number(&min, 0.0), bot.number(&max, 0.0)],
            timer,
            air_timer: if has_two && timer[0] < NEVER {
                ["InAirJumpTimer", "InAirJumpTimerMax"].map(number)
            } else {
                timer
            },
            restarts: has_two,
            chance: records.number("JumpChance", 0.0),
            count: records.number("JumpMaxCount", 1.0),
        })
    });
    let tries = Tries {
        jump: bot.number("JumpVelocity", 0.0),
        clearance: bot.number("MinJumpCeilingClearance", 0.0),
        profiles: profiles.collect(),
        changes: bot.flag("SwapMovementProfiles?"),
        in_order: bot.flag("CycleMovementProfiles?"),
        events: events(bot),
        jetpack: jetpack(bot),
    };
    Some(Climber {
        gravity,
        fall_speed: if bot.flag("LimitTerminalVelocity?") {
            bot.number("TerminalVelocity", FASTEST_FALL)
        } else {
            FASTEST_FALL
        },
        engine: Engine::Tries(tries),
        pushes_itself: false,
    })
}

/// What lifts a bot now.
pub struct Timers<'a> {
    /// Its settings.
    tries: &'a Tries,
    /// Whether it has just appeared.
    is_new: bool,
    /// The movement profile that it has.
    profile: usize,
    /// When it takes the next one.
    next_profile: f64,
    /// When it tries to jump.
    next_jump: f64,
    /// Jumps since it landed.
    jumps: f64,
    /// When each event comes whose timer starts it.
    next_events: Vec<f64>,
    /// Acceleration of its jetpack since its last start, if it is on.
    force: Option<f64>,
    /// When that tries to start.
    next_start: f64,
    /// When it tries to stop.
    next_stop: f64,
}

impl Tries {
    /// Tells whether the bot has a jetpack.
    pub(super) fn has_jetpack(&self) -> bool {
        self.jetpack.is_some()
    }

    /// Returns a new bot.
    pub(super) fn start(&self) -> Timers<'_> {
        Timers {
            tries: self,
            is_new: true,
            profile: 0,
            next_profile: 0.0,
            next_jump: NEVER,
            jumps: 0.0,
            next_events: Vec::new(),
            force: None,
            next_start: NEVER,
            next_stop: NEVER,
        }
    }
}

impl Timers<'_> {
    /// Starts all timers of a new bot.
    fn begin(&mut self, draws: &mut Draws) {
        let events = self.tries.events.iter();
        let next = events.map(|it| match it.trigger.as_str() {
            "TIMER" => draws.between(it.interval).max(FRAME),
            _ => NEVER,
        });
        self.next_events = next.collect();
        let jetpack = self.tries.jetpack.as_ref();
        self.next_start = jetpack.map_or(NEVER, |it| draws.between(it.interval));
        self.is_new = false;
    }

    /// Takes the next movement profile if it is time for that, which starts its timer.
    fn change(&mut self, now: f64, draws: &mut Draws) {
        let profiles = &self.tries.profiles;
        if profiles.is_empty() || now < self.next_profile {
            return;
        }
        self.profile = if self.tries.in_order {
            (self.profile + usize::from(now > 0.0)) % profiles.len()
        } else {
            choose(profiles.iter().map(|it| it.weight), draws)
        };
        let profile = &profiles[self.profile];
        self.next_jump = now + self.wait(draws);
        self.next_profile = if self.tries.changes {
            now + draws.between(profile.time).max(FRAME)
        } else {
            NEVER
        };
    }

    /// Returns the time until the next try to jump.
    fn wait(&self, draws: &mut Draws) -> f64 {
        let profile = &self.tries.profiles[self.profile];
        let timer = if self.jumps == 0.0 {
            profile.timer
        } else {
            profile.air_timer
        };
        if timer[0] < NEVER {
            draws.between(timer).max(FRAME)
        } else {
            NEVER
        }
    }

    /// Returns the speed that the events of a kind lead to, if one works.
    fn happen(&self, trigger: &str, body: &Body, draws: &mut Draws) -> Option<f64> {
        let events = self.tries.events.iter();
        let events = events.filter(|it| it.trigger == trigger);
        events.fold(None, |speed, it| it.speed(body, draws).or(speed))
    }

    /// Returns the speed of a jump of the movement profile, if it is time for a try that works.
    fn jump(&mut self, now: f64, body: &Body, draws: &mut Draws) -> Option<f64> {
        if now < self.next_jump {
            return None;
        }
        let profile = &self.tries.profiles[self.profile];
        let is_possible = if self.jumps == 0.0 {
            body.is_down
        } else {
            self.jumps < profile.count
        };
        let has_room = body.gap() >= self.tries.clearance;
        let works = draws.next() < profile.chance && is_possible && has_room;
        self.jumps += f64::from(works);
        self.next_jump = now + self.wait(draws);
        if !works {
            return None;
        }
        let event = self.happen("ON JUMP", body, draws);
        Some(event.unwrap_or(self.tries.jump))
    }

    /// Starts the timer for the next try at a landing, if the profile does that.
    fn restart(&mut self, now: f64, draws: &mut Draws) {
        let profile = self.tries.profiles.get(self.profile);
        if profile.is_some_and(|it| it.restarts) {
            self.next_jump = now + self.wait(draws);
        }
    }

    /// Returns the speed of the events whose timers are over, if one works.
    fn ring(&mut self, now: f64, body: &Body, draws: &mut Draws) -> Option<f64> {
        let mut speed = None;
        for (next, event) in self.next_events.iter_mut().zip(&self.tries.events) {
            if now >= *next {
                *next = now + draws.between(event.interval).max(FRAME);
                speed = event.speed(body, draws).or(speed);
            }
        }
        speed
    }

    /// Starts a jetpack.
    fn turn_on(&mut self, now: f64, jetpack: &Jetpack, draws: &mut Draws) {
        self.force = Some(draws.between(jetpack.force));
        self.next_start = NEVER;
        self.next_stop = now + draws.between(jetpack.duration).max(FRAME);
    }

    /// Stops a jetpack, which waits for its next start from now on.
    fn turn_off(&mut self, now: f64, jetpack: &Jetpack, draws: &mut Draws) {
        self.force = None;
        self.next_start = now + draws.between(jetpack.interval).max(FRAME);
    }

    /// Does what the two timers of a jetpack want if they are over. The one for the next stop also goes
    /// on after the ceiling has stopped the jetpack.
    fn switch(&mut self, now: f64, jetpack: &Jetpack, draws: &mut Draws) {
        if now >= self.next_stop {
            if draws.next() < jetpack.stops {
                self.next_stop = NEVER;
                self.turn_off(now, jetpack, draws);
            } else {
                self.next_stop = now + draws.between(jetpack.duration).max(FRAME);
            }
        }
        if now >= self.next_start {
            if draws.next() < jetpack.starts {
                self.turn_on(now, jetpack, draws);
            } else {
                self.next_start = now + draws.between(jetpack.interval).max(FRAME);
            }
        }
    }

    /// Returns the speed of a bot after a frame with its jetpack. It also limits a speed that came
    /// from something else, and minds the floor only while it is off.
    fn thrust(&mut self, now: f64, body: &Body, draws: &mut Draws, speed: f64) -> f64 {
        let Some(jetpack) = &self.tries.jetpack else {
            return speed;
        };
        self.switch(now, jetpack, draws);
        let Some(force) = self.force else {
            if body.height() < jetpack.floor {
                self.turn_on(now, jetpack, draws);
            }
            return speed;
        };
        if body.gap() < jetpack.ceiling {
            self.turn_off(now, jetpack, draws);
            return speed;
        }
        let braking = (jetpack.braking * FRAME).min(1.0);
        let braked = if speed < 0.0 {
            speed * (1.0 - braking)
        } else {
            speed
        };
        (braked + force * FRAME).min(jetpack.speed)
    }
}

impl Event {
    /// Returns the speed up that the event leads to, if it works.
    fn speed(&self, body: &Body, draws: &mut Draws) -> Option<f64> {
        let works = draws.next() < self.chance && (self.in_air || body.is_down);
        works.then(|| draws.between(self.speed))
    }
}

impl Pilot for Timers<'_> {
    fn steer(&mut self, now: f64, body: &Body, draws: &mut Draws) -> f64 {
        let mut speed = None;
        if self.is_new {
            self.begin(draws);
            speed = self.happen("ON SPAWN", body, draws);
        }
        self.change(now, draws);
        if body.is_down {
            self.jumps = 0.0;
        }
        if body.has_landed {
            speed = self.happen("ON LANDED", body, draws);
            self.restart(now, draws);
        }
        let jump = self.jump(now, body, draws);
        let event = self.ring(now, body, draws);
        let speed = event.or(jump).or(speed).unwrap_or(body.speed);
        self.thrust(now, body, draws, speed)
    }
}
