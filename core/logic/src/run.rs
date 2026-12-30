//! Runs rules.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::expression::is_true;
use crate::program::{Memory, Program, Rule, Step};

impl Program {
    /// Runs a rule at a moment, with random numbers from 0 to 1. What it tells is known until the next run.
    pub fn run(&self, rule: Rule, memory: &mut Memory, now: f64, roll: &mut impl FnMut() -> f64) {
        memory.places[0] = now;
        memory.told = 0;
        #[cfg(feature = "compiled-rules")]
        if let Some(file) = self.compiled {
            return crate::compiled::run(file, rule, memory, roll);
        }
        self.go(rule, memory, roll);
    }

    /// Runs only that one of all waiting rules whose time came first, and tells whether its time has come. So several memories can
    /// share the timers of one game, which run in the order of their times.
    pub fn wake_first(
        &self,
        memory: &mut Memory,
        now: f64,
        roll: &mut impl FnMut() -> f64,
    ) -> bool {
        let waits = memory.waits.iter().enumerate();
        let first = waits.min_by(|(_, one), (_, other)| one.total_cmp(other));
        let Some((rule, _)) = first.filter(|(_, time)| now + self.early >= **time) else {
            return false;
        };
        memory.wakes(Rule(rule));
        self.run(Rule(rule), memory, now, roll);
        true
    }

    /// Runs the waiting rule with a number, because its time has come. One that repeats waits for its next time before it runs.
    pub fn wake_up(
        &self,
        timer: usize,
        memory: &mut Memory,
        now: f64,
        roll: &mut impl FnMut() -> f64,
    ) {
        memory.wakes(Rule(timer));
        self.run(Rule(timer), memory, now, roll);
    }

    /// Runs a rule as a part of a run.
    fn go(&self, Rule(rule): Rule, memory: &mut Memory, roll: &mut impl FnMut() -> f64) {
        self.steps(&self.rules[rule], memory, roll);
    }

    /// Does some steps.
    fn steps(&self, steps: &[Step], memory: &mut Memory, roll: &mut impl FnMut() -> f64) {
        for step in steps {
            self.step(step, memory, roll);
        }
    }

    /// Does a step.
    fn step(&self, step: &Step, memory: &mut Memory, roll: &mut impl FnMut() -> f64) {
        match step {
            Step::Set(place, value) => {
                memory.places[*place] = value.value(&memory.places, roll);
            }
            Step::Go(rule) => self.go(*rule, memory, roll),
            Step::If {
                test,
                then,
                otherwise,
            } => {
                let is_first = is_true(test.value(&memory.places, roll));
                self.steps(if is_first { then } else { otherwise }, memory, roll);
            }
            Step::Wait(rule, time) => {
                let time = time.value(&memory.places, roll);
                memory.wait(*rule, memory.places[0], time);
            }
            Step::Delay(rule, time) => {
                let time = time.value(&memory.places, roll);
                memory.delay(*rule, memory.places[0], time);
            }
            Step::DelayAnew(rule, time) => {
                let time = time.value(&memory.places, roll);
                memory.delay_anew(*rule, memory.places[0], time);
            }
            Step::Timer(rule, time) => {
                let time = time.value(&memory.places, roll);
                memory.begin(*rule, memory.places[0], time, false);
            }
            Step::Every(rule, time) => {
                let time = time.value(&memory.places, roll);
                memory.begin(*rule, memory.places[0], time, true);
            }
            Step::Stop(rule) => memory.plan(*rule, f64::INFINITY, 0.0),
            Step::Left(rule, place) => {
                memory.places[*place] = memory.left(*rule, memory.places[0]);
            }
            Step::Wake(rules) => self.wake(rules, memory, roll),
            Step::Tell(tell) => memory.told |= 1 << tell,
        }
    }

    /// Runs those rules whose time has come, the one that has waited for the earliest moment first.
    fn wake(&self, rules: &[Rule], memory: &mut Memory, roll: &mut impl FnMut() -> f64) {
        for _ in rules {
            let Some(rule) = memory.due(rules, memory.places[0] + self.early) else {
                return;
            };
            self.go(rule, memory, roll);
        }
    }
}
