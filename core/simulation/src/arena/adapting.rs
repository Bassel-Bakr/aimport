//! How a scenario gets harder or easier by how well the player does, and how big and how fast its bots are before that (0x14136b0b0,
//! 0x14136b350, 0x14136bd00 and 0x14136ca30 in KovaaKs, docs/porting-followup.md, C-107).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Arena;
use crate::SIMULATION;

/// By what a scenario tells how well the player does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Measure {
    /// How many of his shots hit.
    #[default]
    Accuracy,
    /// How much of the damage that he could do he does.
    Damage,
    /// How often he kills in a second.
    Kills,
    /// By nothing, so that nothing changes.
    Nothing,
}

/// Whose time a scenario makes faster or slower.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Whose {
    /// That of its bots.
    #[default]
    Bots,
    /// That of everything.
    Everybody,
    /// That of nobody.
    Nobody,
}

/// Something of the bots that a scenario can change while it runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dial {
    /// Whether it does.
    pub is_active: bool,
    /// What it is at the start, also if nothing changes it later.
    pub base: f64,
    /// The least that it becomes.
    pub least: f64,
    /// The most that it becomes.
    pub most: f64,
}

impl Dial {
    /// Returns a number as this one may be. Below the least one, it becomes that, also if that is more than the most.
    fn bound(&self, value: f64) -> f64 {
        let value = value.max(SIMULATION.arena_adapting.least);
        if value < self.least {
            self.least
        } else {
            value.min(self.most)
        }
    }
}

impl Default for Dial {
    fn default() -> Self {
        Self {
            is_active: false,
            base: 1.0,
            least: 1.0,
            most: 1.0,
        }
    }
}

/// How a scenario changes its bots.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Adapting {
    /// Their size, compared to what is written for them.
    pub size: Dial,
    /// How fast time passes.
    pub pace: Dial,
    /// Whether their height stays as it is.
    pub keeps_height: bool,
    /// Whose time that is.
    pub whose: Whose,
    /// By what it tells how well the player does.
    pub measure: Measure,
    /// How well he should do.
    pub goal: f64,
    /// How far he has to be away from that until something changes.
    pub margin: f64,
    /// How much changes in a second.
    pub rate: f64,
    /// After how many seconds it changes again.
    pub interval: f64,
}

/// What the player has done since the last change.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Tally {
    /// How often he shot.
    shots: u32,
    /// How often he hit.
    hits: u32,
    /// How often he killed.
    kills: u32,
    /// The damage that he did.
    damage: f64,
    /// The damage that he could have done.
    possible: f64,
}

/// How a scenario has changed its bots until now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Adapted {
    /// How it does that.
    rules: Adapting,
    /// Their size at the last change and at the next one.
    size: [f64; 2],
    /// How fast their time passes then.
    pace: [f64; 2],
    /// How long the last change is over.
    passed: f64,
    /// Which part of the way to the next one that is.
    part: f64,
    /// 1 if it gets harder, -1 if it gets easier.
    way: f64,
    /// What the player has done since then.
    tally: Tally,
    /// All sizes and all speeds of the time at a change so far, added up.
    sums: [f64; 2],
    /// How many changes these are.
    changes: f64,
}

impl Adapted {
    /// Returns the bots of a run that starts (0x14136b350).
    pub fn new(rules: Adapting) -> Self {
        let mut it = Self {
            rules,
            size: [rules.size.base; 2],
            pace: [rules.pace.base; 2],
            passed: 0.0,
            part: 0.0,
            way: 0.0,
            tally: Tally::default(),
            sums: [0.0; 2],
            changes: 0.0,
        };
        it.go_on();
        it.sum_up();
        it
    }

    /// Tells whether anything changes.
    fn is_active(&self) -> bool {
        self.rules.size.is_active || self.rules.pace.is_active
    }

    /// Goes on from the end of the last change to the next one.
    fn go_on(&mut self) {
        let Adapting {
            size,
            pace,
            rate,
            interval,
            ..
        } = self.rules;
        let step = interval * rate;
        if size.is_active {
            let [_, now] = self.size;
            self.size = [now, size.bound(now - step * self.way * now)];
        }
        if pace.is_active {
            let [_, now] = self.pace;
            self.pace = [now, pace.bound(step / (now + 1.0) * self.way + now)];
        }
    }

    /// Adds what the last change came to (0x14136b350 and 0x14136bd00).
    fn sum_up(&mut self) {
        let [size, pace] = self.sums;
        self.sums = [size + self.size[0], pace + self.pace[0]];
        self.changes += 1.0;
    }

    /// Returns what the points of the player are multiplied by: the mean speed of the time, divided by the mean size, as far as these change
    /// (0x141297d80, 0x14136c260 and 0x14136c330).
    pub fn worth(&self) -> f64 {
        let [size, pace] = self.sums.map(|sum| sum / self.changes);
        let size = if self.rules.size.is_active { size } else { 1.0 };
        let pace = if self.rules.pace.is_active { pace } else { 1.0 };
        pace / size
    }

    /// Returns how well the player does, if he has shot (0x14136ca30).
    fn success(&self) -> Option<f64> {
        let Tally {
            shots,
            hits,
            kills,
            damage,
            possible,
        } = self.tally;
        if shots == 0 {
            return None;
        }
        match self.rules.measure {
            Measure::Accuracy => Some((f64::from(hits) / f64::from(shots)).clamp(0.0, 1.0)),
            Measure::Damage => (possible.trunc() != 0.0).then(|| damage.trunc() / possible.trunc()),
            Measure::Kills if self.rules.interval == 0.0 => Some(0.0),
            Measure::Kills => Some(f64::from(kills) / self.rules.interval),
            Measure::Nothing => None,
        }
    }

    /// Lets some time pass, after which everything may go into another direction (0x14136bd00).
    fn tick(&mut self, time: f64) {
        self.passed += time;
        self.part = (self.passed / self.rules.interval).clamp(0.0, 1.0);
        if self.passed >= self.rules.interval {
            (self.passed, self.part) = (0.0, 0.0);
            self.go_on();
            self.sum_up();
            self.tally = Tally::default();
        }
        self.way = self.success().map_or(0.0, |success| {
            let steps = ((success - self.rules.goal) / self.rules.margin).trunc();
            if steps == 0.0 {
                0.0
            } else if steps < 0.0 {
                -1.0
            } else {
                1.0
            }
        });
    }

    /// Returns something between the last change and the next one.
    fn between(&self, [last, next]: [f64; 2]) -> f64 {
        last + (next - last) * self.part
    }

    /// Returns how wide and how high bots are now, compared to what is written for them (0x14136c7a0).
    pub fn size(&self) -> [f64; 2] {
        let size = self.between(self.size);
        [size, if self.rules.keeps_height { 1.0 } else { size }]
    }

    /// Returns how fast the time of bots passes now, and that of everything (0x14136c960).
    pub fn paces(&self) -> [f64; 2] {
        let pace = self.between(self.pace);
        match self.rules.whose {
            Whose::Bots => [pace, 1.0],
            Whose::Everybody => [1.0, pace],
            Whose::Nobody => [1.0; 2],
        }
    }

    /// Counts a shot of the player, which could do some damage (0x14136a130).
    pub fn shoot(&mut self, possible: f64) {
        self.tally.shots += 1;
        self.tally.possible += possible;
    }

    /// Counts a hit of the player, which did some damage (0x14136a6c0).
    pub fn hit(&mut self, damage: f64) {
        self.tally.hits += 1;
        self.tally.damage += damage;
    }

    /// Counts that the player killed somebody (0x14136a680).
    pub fn kill(&mut self) {
        self.tally.kills += 1;
    }
}

impl Arena<'_> {
    /// Counts a shot of a character that could do some damage, if it is the player (0x14138abe0).
    pub(super) fn count_shot(&mut self, index: usize, possible: f64) {
        if self.player == Some(index) {
            self.adapted.shoot(possible);
        }
    }

    /// Counts a hit of a character, if it is the player and hits somebody who is not in his team. That is the damage before anything
    /// protects from it (0x14138ac90 and 0x14106e310).
    pub(super) fn count_hit(&mut self, index: usize, victim: usize, damage: f64) {
        if self.player == Some(index) && !self.seen[index].is_mate(&self.seen[victim]) {
            self.adapted.hit(damage);
        }
    }

    /// Tells whether the scenario changes a character while it runs: all that are not in the team of the player, and with him all if he
    /// has none (0x14136aa70 and 0x14106e310).
    fn adapts(&self, index: usize) -> bool {
        let team = self.all[index].slot.team;
        self.player
            .is_some_and(|player| team == 0 || team != self.all[player].slot.team)
    }

    /// Gives all bots the size and the time with which a scenario starts, and the player if he counts as one (0x14136b0b0 and 0x14136a060).
    pub(super) fn begin_to_adapt(&mut self) {
        let (size, [pace, _]) = (self.adapted.size(), self.adapted.paces());
        for index in 0..self.all.len() {
            if self.all[index].wits.is_some() || self.adapts(index) {
                self.all[index].adapt(size, pace, self.stage.beat);
            }
        }
    }

    /// Changes the characters after a frame. Objects and the balls of abilities notice at once that somebody has another size (0x142b9a570).
    pub(super) fn adapt(&mut self) {
        if !self.adapted.is_active() {
            return;
        }
        self.adapted.tick(self.stage.beat / self.speed());
        let (size, [pace, _]) = (self.adapted.size(), self.adapted.paces());
        for index in 0..self.all.len() {
            if self.adapts(index) && self.all[index].adapt(size, pace, self.stage.beat) {
                self.within(index, |arena| {
                    arena.refresh(index);
                    arena.touch(index);
                    arena.clash(index);
                });
            }
        }
    }

    /// Returns how many seconds of the game are in one of the player (0x1430d6520).
    pub fn speed(&self) -> f64 {
        let [_, pace] = self.adapted.paces();
        let [slowest, fastest] = SIMULATION.arena_adapting.speeds;
        (self.stage.limits.speed * pace).clamp(slowest, fastest)
    }

    /// Lets the time of the run pass by a frame, and ends it as soon as nothing is left of that (0x1411f6ba0).
    pub(super) fn run_out(&mut self) {
        self.left -= self.stage.beat / self.speed();
        if self.left + SIMULATION.arena.early <= 0.0 {
            self.end_run();
        }
    }

    /// Gives the player some more time (0x1411ea850).
    pub(super) fn refill(&mut self) {
        let more = self.stage.limits.refill;
        if more > 0.0 {
            self.left = (self.left.max(0.0) + more).max(0.0);
        }
    }

    /// Lets something happen in the time of a character, and returns what comes of it. The timers of each character run with its own time
    /// (0x14136c840 and 0x141075300).
    pub(super) fn within<T>(&mut self, index: usize, act: impl FnOnce(&mut Self) -> T) -> T {
        let own = self.time_of(index);
        let outer = std::mem::replace(&mut self.now, own);
        let outcome = act(self);
        self.now = outer;
        outcome
    }

    /// Returns the time of a character at the end of this frame.
    pub(super) fn time_of(&self, index: usize) -> f64 {
        let [_, ahead] = self.all[index].ahead;
        self.time + ahead
    }

    /// Returns the time of a character at the start of this frame.
    pub(super) fn start_of(&self, index: usize) -> f64 {
        let [ahead, _] = self.all[index].ahead;
        self.start + ahead
    }

    /// Returns how long a frame is for a character.
    pub(super) fn beat_of(&self, index: usize) -> f64 {
        self.stage.beat * self.all[index].pace
    }
}
