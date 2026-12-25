//! Somebody who shoots as fast as the weapon can, and always has a target if there is one.

use super::gallery::Gallery;
use super::run::Run;
use contracts::scenario::Scenario;
use contracts::scenario::profiles::{Magazine, Weapon};
use physics::distances::FRAME;

/// Most shots of a run. One that is still not over never ends.
const MOST: usize = 200_000;

/// Shortest time in seconds between two shots that is reckoned with. The games shoot several times in a frame if they
/// have to, so frames set no limit.
const SHORTEST: f64 = 0.001;

/// Seconds before the end from which on a time is the end, because many added numbers are not exact.
const NEAR: f64 = 1e-6;

/// Where all shots go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Aim {
    /// To the body.
    Body,
    /// To the head, if there is one.
    Head,
}

/// What ends a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum End {
    /// The time is over.
    Time,
    /// There were enough kills.
    Kills,
    /// There was enough damage.
    Damage,
    /// No bot has a life left.
    Lives,
    /// Nothing.
    Never,
}

/// A run that somebody has played.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Feat {
    /// What it comes to.
    pub run: Run,
    /// What ended it.
    pub end: End,
    /// Seconds of the game that it took.
    pub time: f64,
    /// Seconds of the game in which no bot was there.
    pub idle: f64,
}

/// Returns the seconds of the game from one shot to the next.
pub(super) fn interval(weapon: &Weapon) -> f64 {
    weapon.shot_interval.max(SHORTEST)
}

/// Returns the seconds of the game that a run has at first.
pub(super) fn length(scenario: &Scenario) -> f64 {
    let time = scenario.time_limit.value;
    if scenario.infinite_time.value || time <= 0.0 {
        f64::INFINITY
    } else {
        time * scenario.time_scale.value.max(super::SLOWEST)
    }
}

/// Plays a scenario with one weapon, of whose shots this share hits, evenly spread. Without more, the run ends at a time
/// of the game.
pub(super) fn play(
    scenario: &Scenario,
    weapon: &Weapon,
    aim: Aim,
    accuracy: f64,
    end: f64,
) -> Feat {
    Game::new(scenario, weapon, aim, end).play(accuracy)
}

/// A run while it is played.
struct Game<'a> {
    /// The scenario.
    scenario: &'a Scenario,
    /// The weapon.
    weapon: &'a Weapon,
    /// Where the shots go.
    aim: Aim,
    /// The bots.
    gallery: Gallery<'a>,
    /// The shots in the magazine.
    loaded: f64,
    /// When the time is over.
    end: f64,
    /// What the run comes to so far.
    run: Run,
}

impl<'a> Game<'a> {
    /// Returns a run before the first shot.
    fn new(scenario: &'a Scenario, weapon: &'a Weapon, aim: Aim, end: f64) -> Self {
        Self {
            scenario,
            weapon,
            aim,
            gallery: Gallery::new(scenario),
            loaded: weapon
                .magazine
                .map_or(f64::INFINITY, |it| it.shots.max(1.0)),
            end,
            run: Run::default(),
        }
    }

    /// Plays until something ends the run.
    fn play(mut self, accuracy: f64) -> Feat {
        let (mut now, mut last, mut idle) = (0.0, 0.0, 0.0);
        for _ in 0..MOST {
            if now + NEAR >= self.end {
                return self.over(End::Time, self.end, idle);
            }
            self.gallery.fill(now);
            let Some(index) = self.gallery.aim(self.weapon, self.aim) else {
                let Some(next) = self.gallery.next().filter(|next| *next > now) else {
                    return self.over(End::Lives, last, idle);
                };
                idle += next.min(self.end) - now;
                now = next;
                continue;
            };
            self.shoot(index, accuracy, now);
            if let Some(end) = self.limit() {
                return self.over(end, now, idle);
            }
            last = now;
            now += self.pause();
        }
        self.over(End::Never, now, idle)
    }

    /// Shoots once, and hits as often as the accuracy says.
    fn shoot(&mut self, index: usize, accuracy: f64, now: f64) {
        let run = &mut self.run;
        run.shots += 1.0;
        run.possible += self.gallery.damage(index, self.weapon, self.aim);
        self.loaded -= 1.0;
        if (run.shots * accuracy + f64::EPSILON).floor() <= run.hits {
            return;
        }
        let strike = self.gallery.shoot(index, self.weapon, self.aim, now);
        run.hits += 1.0;
        run.heads += f64::from(u8::from(strike.is_head));
        run.damage += strike.damage;
        if let Some(age) = strike.age {
            let speed = self.scenario.time_scale.value.max(super::SLOWEST);
            run.kills += 1.0;
            run.haste += speed / age.max(FRAME);
            self.end += self.scenario.time_per_kill.value * speed;
        }
        if let Some(magazine) = &self.weapon.magazine {
            let back = magazine.shots_per_hit;
            let back = back + strike.age.map_or(0.0, |_| magazine.shots_per_kill);
            self.loaded = (self.loaded + back).min(magazine.shots.max(1.0));
        }
    }

    /// Returns the time until the next shot, after the magazine has been loaded if it is empty.
    fn pause(&mut self) -> f64 {
        let interval = interval(self.weapon);
        let empty = |_: &&Magazine| self.loaded < 1.0;
        let Some(magazine) = self.weapon.magazine.as_ref().filter(empty) else {
            return interval;
        };
        self.loaded = magazine.shots.max(1.0);
        self.run.reloads += 1.0;
        interval.max(magazine.reload_time)
    }

    /// Tells whether the kills or the damage end the run now.
    fn limit(&self) -> Option<End> {
        let is_reached = |limit: Option<f64>, value: f64| limit.is_some_and(|limit| value >= limit);
        if is_reached(self.scenario.kill_limit.value, self.run.kills) {
            Some(End::Kills)
        } else {
            let limit = self.scenario.damage_limit.value;
            is_reached(limit, self.run.damage).then_some(End::Damage)
        }
    }

    /// Ends the run.
    fn over(&self, end: End, time: f64, idle: f64) -> Feat {
        let speed = self.scenario.time_scale.value.max(super::SLOWEST);
        let left = if self.end.is_finite() {
            ((self.end - time) / speed).max(0.0)
        } else {
            0.0
        };
        Feat {
            run: Run { left, ..self.run },
            end,
            time,
            idle,
        }
    }
}
