//! Rules that are ready to run, and what they remember.

use crate::beats::{Clock, Delay, Since};
use crate::expression::Expression;
use crate::ledger::Ledger;
use crate::maths::single;
use crate::script::{Script, find};
use serde::Deserialize;
#[cfg(feature = "compiled-rules")]
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;

/// The rules of a file.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "Script")]
pub struct Program {
    /// How many seconds before its time a rule may run.
    pub(crate) early: f64,
    /// Whether it only runs once its time has passed.
    pub(crate) is_late: bool,
    /// Whether it works everything out with numbers of 32 bits.
    pub(crate) is_single: bool,
    /// The names of all places in the memory.
    pub(crate) places: Vec<String>,
    /// The names of the rules.
    pub(crate) names: Vec<String>,
    /// The names of what the rules can tell.
    pub(crate) tells: Vec<String>,
    /// What the memory is at the start.
    pub(crate) start: Box<[f64]>,
    /// Where the numbers with names are in it. Nothing changes them.
    pub(crate) values: Range<usize>,
    /// The steps of the rules.
    pub(crate) rules: Box<[Box<[Step]>]>,
    /// The number of the compiled file with these rules. Only the small rules in the tests of this crate have none.
    #[cfg(feature = "compiled-rules")]
    pub(crate) compiled: Option<usize>,
}

/// One of the rules of a file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rule(pub(crate) usize);

impl Rule {
    /// Returns its number, which is that of its timer in a [`Ledger`].
    pub fn number(self) -> usize {
        self.0
    }
}

/// Something that a rule does.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Step {
    /// Changes a place of the memory.
    Set(usize, Expression),
    /// Runs another rule.
    Go(Rule),
    /// Runs one of two lists.
    If {
        /// Whether it is the first one.
        test: Expression,
        /// The first one.
        then: Box<[Self]>,
        /// The second one.
        otherwise: Box<[Self]>,
    },
    /// Runs a rule after a time.
    Wait(Rule, Expression),
    /// Runs a rule once enough frames have gone by, unless it waits for that already.
    Delay(Rule, Expression),
    /// Runs a rule once enough frames have gone by, which it waits for anew.
    DelayAnew(Rule, Expression),
    /// Runs a rule after a time, or never if there is none.
    Timer(Rule, Expression),
    /// Runs a rule after each time again, or never if there is none.
    Every(Rule, Expression),
    /// Lets a rule wait no more.
    Stop(Rule),
    /// Writes into a place how long a rule still waits.
    Left(Rule, usize),
    /// Runs those rules whose time has come, the earliest first.
    Wake(Box<[Rule]>),
    /// Tells the program something.
    Tell(usize),
}

/// What the rules remember of one bot.
#[derive(Debug, Clone)]
pub struct Memory {
    /// The time, the inputs, the values and the state.
    pub(crate) places: Box<[f64]>,
    /// When each rule runs that waits. It never comes for the others.
    pub(crate) waits: Box<[f64]>,
    /// After which time each rule runs again, or 0 if it only runs once.
    pub(crate) repeats: Box<[f64]>,
    /// The delay of each rule.
    pub(crate) left: Box<[Delay]>,
    /// With which time each rule waits that has a timer.
    pub(crate) times: Box<[f64]>,
    /// The clock of these timers, if the game has one that adds up its frames.
    pub(crate) clock: Option<Clock>,
    /// The rule whose timer has just ended, until all is done that came of that.
    pub(crate) running: Option<usize>,
    /// What the last run told, one bit for each.
    pub(crate) told: u64,
    /// Where the numbers with names are, which nothing changes.
    pub(crate) values: Range<usize>,
    /// Whether everything in it but the time has 32 bits.
    pub(crate) is_single: bool,
    /// Where it writes down which of its rules begin or stop to wait.
    pub(crate) ledger: Ledger,
}

impl Program {
    /// Returns a number that only programs with the same rules, numbers and names have.
    #[cfg(feature = "compiled-rules")]
    pub(crate) fn mark(&self) -> u64 {
        let Self {
            early,
            is_late,
            is_single,
            places,
            names,
            tells,
            start,
            values,
            rules,
            compiled: _,
        } = self;
        let all = (
            early, is_late, is_single, places, names, tells, start, values, rules,
        );
        let mut hasher = DefaultHasher::new();
        format!("{all:?}").hash(&mut hasher);
        hasher.finish()
    }

    /// Returns until which time those rules run now that wait.
    pub(crate) fn until(&self, now: f64) -> f64 {
        let until = now + self.early;
        if self.is_late {
            until.next_down()
        } else {
            until
        }
    }

    /// Returns where something with a name is in a memory.
    pub fn place(&self, name: &str) -> Result<usize, String> {
        find(&self.places, name).ok_or_else(|| format!("\"{name}\" is missing"))
    }

    /// Returns the rule with a name.
    pub fn rule(&self, name: &str) -> Result<Rule, String> {
        let rule = find(&self.names, name).map(Rule);
        rule.ok_or_else(|| format!("the rule \"{name}\" is missing"))
    }

    /// Returns the number of something that the rules can tell.
    pub fn tell(&self, name: &str) -> Result<usize, String> {
        find(&self.tells, name).ok_or_else(|| format!("\"{name}\" is missing in \"tells\""))
    }

    /// Returns a new memory.
    pub fn memory(&self) -> Memory {
        Memory {
            places: self.start.clone(),
            waits: vec![f64::INFINITY; self.rules.len()].into(),
            repeats: vec![0.0; self.rules.len()].into(),
            left: vec![Delay::default(); self.rules.len()].into(),
            times: vec![0.0; self.rules.len()].into(),
            clock: None,
            running: None,
            told: 0,
            values: self.values.clone(),
            is_single: self.is_single,
            ledger: Ledger::default(),
        }
    }
}

impl Memory {
    /// Writes down from now on which of its rules begin or stop to wait. The number of each rule is that of its timer.
    pub fn write_to(&mut self, ledger: Ledger) {
        self.ledger = ledger;
    }

    /// Lets its timers end like those of a game with frames of some seconds, which adds these up in numbers of 32 bits (docs/logic.md, "The clock of the timers of Aimbeast").
    pub fn keep_time(&mut self, frame: f64) {
        self.clock = Some(Clock::new(frame));
    }

    /// Notices that a frame begins that ends at a moment. All timers that begin in it count from there.
    pub fn begin_frame(&mut self, end: f64) {
        self.clock
            .iter_mut()
            .for_each(|clock| clock.begin_frame(end));
    }

    /// Notices that the timers of the frame begin to run, before the first of them ends.
    pub fn move_clock(&mut self) {
        self.clock.iter_mut().for_each(Clock::go_on);
    }

    /// Lets no rule wait any more, except for one.
    pub fn rest(&mut self, kept: Option<Rule>) {
        for rule in 0..self.waits.len() {
            if self.waits[rule] < f64::INFINITY && kept != Some(Rule(rule)) {
                self.plan(Rule(rule), f64::INFINITY, 0.0);
            }
        }
    }

    /// Lets a rule not wait any more, and returns when it would have run.
    pub fn give_up(&mut self, Rule(rule): Rule) -> f64 {
        let due = self.waits[rule];
        self.plan(Rule(rule), f64::INFINITY, 0.0);
        due
    }

    /// Returns what is at a place.
    pub fn get(&self, place: usize) -> f64 {
        self.places[place]
    }

    /// Changes what is at a place. Numbers with names never change, because compiled rules do not read them here.
    pub fn set(&mut self, place: usize, value: f64) {
        assert!(!self.values.contains(&place), "nothing sets a value");
        self.places[place] = if self.is_single { single(value) } else { value };
    }

    /// Lets a time pass at once, so that every waiting rule runs that much sooner. What delays have left stays as it is, because only frames take something off that.
    pub fn pass(&mut self, time: f64) {
        self.clock.iter_mut().for_each(|clock| clock.shift(time));
        self.waits.iter_mut().for_each(|wait| *wait -= time);
    }

    /// Lets a frame pass for the delays of some rules, and tells which of them are over. These wait no more, but do not run yet.
    pub fn count_down<const COUNT: usize>(
        &mut self,
        rules: &[Rule; COUNT],
        frame: f64,
    ) -> [bool; COUNT] {
        rules.map(|Rule(rule)| {
            let is_over = self.left[rule].pass(frame);
            if is_over {
                self.waits[rule] = f64::INFINITY;
            }
            is_over
        })
    }

    /// Forgets the delays of some of these rules, as if they had never begun.
    pub fn halt<const COUNT: usize>(&mut self, rules: &[Rule; COUNT], which: [bool; COUNT]) {
        for (Rule(rule), _) in rules.iter().zip(which).filter(|it| it.1) {
            self.left[*rule] = Delay::default();
            self.waits[*rule] = f64::INFINITY;
        }
    }

    /// Lets a rule run after a delay, unless it waits for one already (0x142a14cf0 in Aimbeast).
    pub(crate) fn delay(&mut self, rule: Rule, now: f64, time: f64) {
        if !self.left[rule.0].waits() {
            self.delay_anew(rule, now, time);
        }
    }

    /// Lets a rule run after a delay, which takes the place of one for which it waits already. The moment of its end is only used while nobody counts the
    /// frames.
    pub(crate) fn delay_anew(&mut self, rule: Rule, now: f64, time: f64) {
        self.plan(rule, now + time, 0.0);
        self.left[rule.0].begin_anew(time);
    }

    /// Takes one value and the time of one waiting rule from another memory of the same rules.
    pub fn take(&mut self, other: &Self, place: usize, Rule(rule): Rule) {
        self.set(place, other.places[place]);
        self.waits[rule] = other.waits[rule];
        self.left[rule] = other.left[rule];
        self.repeats[rule] = other.repeats[rule];
        self.times[rule] = other.times[rule];
    }

    /// Goes on with those delays of some rules that wait in another memory of the same rules.
    pub fn take_delays<const COUNT: usize>(&mut self, other: &Self, rules: &[Rule; COUNT]) {
        for Rule(rule) in *rules {
            if other.left[rule].waits() {
                (self.waits[rule], self.left[rule]) = (other.waits[rule], other.left[rule]);
            }
        }
    }

    /// Takes one value and one waiting rule over from another memory of the same rules, which does not wait for that any more.
    pub fn take_over(&mut self, other: &mut Self, place: usize, rule: Rule) {
        self.take(other, place, rule);
        other.ledger.pass(rule.0, &self.ledger);
        other.waits[rule.0] = f64::INFINITY;
        other.left[rule.0] = Delay::default();
        other.repeats[rule.0] = 0.0;
    }

    /// Lets a rule run at a moment, and then after each time again if that is more than 0.
    pub(crate) fn plan(&mut self, Rule(rule): Rule, moment: f64, time: f64) {
        self.waits[rule] = moment;
        self.left[rule] = Delay::default();
        self.repeats[rule] = time;
        self.running.take_if(|running| *running == rule);
        self.ledger.set(rule, moment);
    }

    /// Lets a rule run after a time.
    pub(crate) fn wait(&mut self, rule: Rule, now: f64, time: f64) {
        self.set_timer(rule, now, time, false);
    }

    /// Lets a rule run after a time, and then after each such time again if it repeats. Both games keep that time with 32 bits (0x1430496d0 in KovaaKs).
    fn set_timer(&mut self, rule: Rule, now: f64, time: f64, repeats: bool) {
        let (begins, lasts) = self.clock.map_or((now, f64::from(time as f32)), |clock| {
            (clock.begins(now), clock.lasts(time))
        });
        self.plan(rule, begins + lasts, if repeats { lasts } else { 0.0 });
        self.times[rule.0] = time;
    }

    /// Lets a rule run after a time and then again if it repeats, or never if there is no time.
    pub(crate) fn begin(&mut self, rule: Rule, now: f64, time: f64, repeats: bool) {
        if time > 0.0 {
            self.set_timer(rule, now, time, repeats);
        } else {
            self.plan(rule, f64::INFINITY, 0.0);
        }
    }

    /// Notices that a rule runs now, which waits for the next time if it repeats.
    pub(crate) fn wakes(&mut self, Rule(rule): Rule) {
        let time = self.repeats[rule];
        self.left[rule] = Delay::default();
        self.waits[rule] += if time > 0.0 { time } else { f64::INFINITY };
        if time > 0.0 {
            self.ledger.again(rule, self.waits[rule]);
        }
    }

    /// Returns the one of some rules that has waited for the earliest moment, if its time has come until a moment. It does not
    /// wait for that time any more.
    pub(crate) fn due(&mut self, rules: &[Rule], until: f64) -> Option<Rule> {
        let earlier = |a: &&Rule, b: &&Rule| self.waits[a.0].total_cmp(&self.waits[b.0]);
        let rule = *rules.iter().min_by(earlier)?;
        if until < self.waits[rule.0] {
            return None;
        }
        self.wakes(rule);
        Some(rule)
    }

    /// Returns when the first of its waiting rules runs. That time never comes if none waits.
    pub fn next(&self) -> f64 {
        self.waits.iter().copied().fold(f64::INFINITY, f64::min)
    }

    /// Returns when each of some rules runs. That time never comes for those that do not wait.
    pub fn ends<const COUNT: usize>(&self, rules: &[Rule; COUNT]) -> [f64; COUNT] {
        rules.map(|Rule(rule)| self.waits[rule])
    }

    /// Tells which of some rules wait for a delay, and since when.
    pub fn delayed<const COUNT: usize>(&self, rules: &[Rule; COUNT]) -> [Since; COUNT] {
        rules.map(|Rule(rule)| self.left[rule].since())
    }

    /// Notes that the time of a rule has come before that runs. One that repeats waits for its next time.
    pub fn end(&mut self, rule: Rule) {
        self.wakes(rule);
        self.running = Some(rule.0);
    }

    /// Notes that all is done that came of the end of the last timer, and tells whether that waits no more.
    pub fn finish(&mut self, Rule(rule): Rule) -> bool {
        self.running.take_if(|running| *running == rule);
        self.waits[rule] == f64::INFINITY
    }

    /// Returns how long a rule still waits for its timer at a moment: nothing while that runs, and -1 if it does not wait (`K2_GetTimerRemainingTimeHandle`, 0x142a17e40 and
    /// 0x1430715e0 in Aimbeast).
    pub(crate) fn left(&self, Rule(rule): Rule, now: f64) -> f64 {
        let (end, time) = (self.waits[rule], self.times[rule]);
        if self.running == Some(rule) {
            0.0
        } else if end == f64::INFINITY {
            -1.0
        } else {
            self.clock
                .map_or(end - now, |clock| clock.left(now, time, end))
        }
    }

    /// Tells whether the last run told something.
    pub fn has_told(&self, tell: usize) -> bool {
        self.told & (1 << tell) != 0
    }
}
