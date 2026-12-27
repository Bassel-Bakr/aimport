//! Runs rules.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::expression::is_true;
use crate::program::{Memory, Program, Rule, Step};

impl Program {
    /// Runs a rule at a moment, with random numbers from 0 to 1. What it tells is known until the next run.
    pub fn run(&self, rule: Rule, memory: &mut Memory, now: f64, roll: &mut impl FnMut() -> f64) {
        memory.places[0] = now;
        memory.told = 0;
        self.go(rule, memory, roll);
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
            Step::Wait(Rule(rule), time) => {
                memory.waits[*rule] = memory.places[0] + time.value(&memory.places, roll);
            }
            Step::Stop(Rule(rule)) => memory.waits[*rule] = f64::INFINITY,
            Step::Wake(rules) => self.wake(rules, memory, roll),
            Step::Tell(tell) => memory.told |= 1 << tell,
        }
    }

    /// Runs those rules whose time has come, the one that has waited for the earliest moment first.
    fn wake(&self, rules: &[Rule], memory: &mut Memory, roll: &mut impl FnMut() -> f64) {
        for _ in rules {
            let waits = &memory.waits;
            let earlier = |a: &&Rule, b: &&Rule| waits[a.0].total_cmp(&waits[b.0]);
            let Some(rule) = rules.iter().min_by(earlier) else {
                return;
            };
            if memory.places[0] + self.early < waits[rule.0] {
                return;
            }
            memory.waits[rule.0] = f64::INFINITY;
            self.go(*rule, memory, roll);
        }
    }
}
