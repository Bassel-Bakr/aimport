//! Tests that compiled rules do the same as those that are run step by step.

use crate::expression::Expression;
use crate::program::Step;
use crate::{Entry, Ledger, Memory, Program, Rule, When};
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;

/// The folder with all rules.
const FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../constants");

/// How many memories each rule is tried with.
const TRIES: usize = 3000;

/// How many rules run one after another with the same memory.
const ROW: usize = 40;

/// The largest number that `rand` returns in both games.
const LAST: u64 = 32_767;

/// Numbers that are often a special case.
const SPECIAL: [f64; 9] = [0.0, -0.0, 1.0, -1.0, 0.5, 2.0, 1e-6, 1e9, f64::INFINITY];

/// Random numbers that are the same in each run.
#[derive(Debug, Clone, PartialEq)]
struct Dice {
    /// What makes them differ from others.
    seed: u64,
    /// How many have been drawn.
    count: u64,
}

impl Dice {
    /// Returns some with a seed.
    fn new(seed: impl Hash) -> Self {
        let mut hasher = DefaultHasher::new();
        seed.hash(&mut hasher);
        Self {
            seed: hasher.finish(),
            count: 0,
        }
    }

    /// Returns a whole number below another one.
    fn below(&mut self, end: usize) -> usize {
        let mut hasher = DefaultHasher::new();
        (self.seed, self.count).hash(&mut hasher);
        self.count += 1;
        (hasher.finish() % end as u64) as usize
    }

    /// Returns a number from 0 to 1 like those of the games.
    fn roll(&mut self) -> f64 {
        self.below(LAST as usize + 1) as f64 / LAST as f64
    }

    /// Returns one of some numbers.
    fn one(&mut self, all: &[f64]) -> f64 {
        all[self.below(all.len())]
    }
}

/// Returns the rules of each file, with its name.
fn files(folder: &Path) -> Vec<(String, Program)> {
    let entries = fs::read_dir(folder).expect("the folder is there");
    let mut found = Vec::new();
    for entry in entries {
        let path = entry.expect("it can be read").path();
        if path.is_dir() {
            found.extend(files(&path));
            continue;
        }
        let text = fs::read_to_string(&path).expect("it can be read");
        let content: serde_json::Value = serde_json::from_str(&text).expect("it is JSON");
        if content.get("rules").is_some() {
            let program = serde_json::from_str(&text).expect("its rules are right");
            found.push((path.display().to_string(), program));
        }
    }
    found
}

/// Adds the numbers in a value to a list.
fn add_numbers(value: &Expression, all: &mut Vec<f64>) {
    match value {
        Expression::Number(number) => all.push(*number),
        Expression::Place(_) => {}
        Expression::Not(one) | Expression::Minus(one) => add_numbers(one, all),
        Expression::Two(_, sides) => sides.iter().for_each(|it| add_numbers(it, all)),
        Expression::Call(_, values) => values.iter().for_each(|it| add_numbers(it, all)),
    }
}

/// Adds the numbers in some steps to a list.
fn add_steps(steps: &[Step], all: &mut Vec<f64>) {
    for step in steps {
        match step {
            Step::Set(_, value)
            | Step::Wait(_, value)
            | Step::Delay(_, value)
            | Step::DelayAnew(_, value)
            | Step::Timer(_, value)
            | Step::Every(_, value) => add_numbers(value, all),
            Step::If {
                test,
                then,
                otherwise,
            } => {
                add_numbers(test, all);
                add_steps(then, all);
                add_steps(otherwise, all);
            }
            Step::Go(_) | Step::Stop(_) | Step::Left(..) | Step::Wake(_) | Step::Tell(_) => {}
        }
    }
}

/// Returns numbers that matter to the rules of a file: its own ones, those around them, and special ones.
fn numbers(program: &Program) -> Vec<f64> {
    let mut own = program.start.to_vec();
    program.rules.iter().for_each(|it| add_steps(it, &mut own));
    own.sort_by(f64::total_cmp);
    own.dedup();
    let around = own.iter().flat_map(|it| [*it, -it, it + 0.5, it.next_up()]);
    around.chain(SPECIAL).collect()
}

/// Returns a memory that is as different from others as the program and the rules could make it.
fn memory(program: &Program, numbers: &[f64], dice: &mut Dice) -> Memory {
    let mut memory = program.memory();
    let is_state = dice.below(2) == 0;
    let (usual, often) = (dice.below(4), dice.below(4) + 2);
    for place in 1..program.start.len() {
        let is_input = place < program.values.start;
        if is_input || (is_state && place >= program.values.end) {
            let kind = if dice.below(4) == 0 {
                dice.below(4)
            } else {
                usual
            };
            memory.places[place] = match kind {
                0 => f64::from(u8::from(dice.below(often) > 0)),
                1 => (dice.roll() - 0.5) * 1000.0,
                2 => dice.roll(),
                _ => dice.one(numbers),
            };
        }
    }
    let now = dice.roll() * 9.0;
    memory.places[0] = now;
    for rule in 0..program.rules.len() {
        if dice.below(3) == 0 {
            let time = (dice.below(5) as f64 - 2.0) / 60.0;
            memory.waits[rule] = now + time;
            match dice.below(3) {
                0 => memory.repeats[rule] = time.abs(),
                1 => memory.left[rule].begin_anew(time),
                _ => memory.times[rule] = time.abs(),
            }
        }
    }
    if dice.below(2) == 0 {
        memory.keep_time(1.0 / 60.0);
        memory.begin_frame(now + (dice.below(3) as f64 - 1.0) / 60.0);
    }
    if dice.below(2) == 0 {
        memory.move_clock();
    }
    if dice.below(4) == 0 {
        memory.running = Some(dice.below(program.rules.len()));
    }
    memory
}

/// Returns a number that is the same for the same digits. All that are no numbers count as one, because nobody can tell them apart.
fn digits(value: f64) -> u64 {
    if value.is_nan() { f64::NAN } else { value }.to_bits()
}

/// Everything that a run changes.
#[derive(Debug, PartialEq)]
struct State {
    /// The digits of all numbers in the memory.
    places: Vec<u64>,
    /// Those of the times at which rules run.
    waits: Vec<u64>,
    /// Those of the times after which rules run again.
    repeats: Vec<u64>,
    /// Those of the times with which rules wait.
    times: Vec<u64>,
    /// The rule whose timer has just ended.
    running: Option<usize>,
    /// The delays as text, in which all that are no numbers are the same.
    left: String,
    /// What the rules told.
    told: u64,
    /// What they wrote down about their timers.
    entries: Vec<([usize; 2], String, u64)>,
    /// The random numbers that are left.
    dice: Dice,
}

/// Returns the state after a run.
fn state(memory: &Memory, dice: &Dice) -> State {
    let all = |values: &[f64]| values.iter().copied().map(digits).collect();
    let mut entries = Vec::new();
    memory.ledger.take(|Entry { name, when }| {
        let time = match when {
            When::At(time) | When::Again(time) => digits(time),
            When::Soon | When::Passed(_) => 0,
        };
        entries.push((name, format!("{when:?}"), time));
    });
    State {
        places: all(&memory.places),
        waits: all(&memory.waits),
        repeats: all(&memory.repeats),
        times: all(&memory.times),
        running: memory.running,
        left: format!("{:?}", memory.left),
        told: memory.told,
        entries,
        dice: dice.clone(),
    }
}

/// Runs something with the same memory in both ways, and returns it after the compiled one. Both have to leave the same behind.
fn both(
    [slow, fast]: [&Program; 2],
    before: &Memory,
    dice: &Dice,
    name: &str,
    run: impl Fn(&Program, &mut Memory, &mut dyn FnMut() -> f64),
) -> (Memory, Dice) {
    let fast_program = fast;
    let [(_, _, slow), (memory, dice, fast)] = [slow, fast].map(|program| {
        let (mut memory, mut dice) = (before.clone(), dice.clone());
        memory.write_to(Ledger::new());
        run(program, &mut memory, &mut || dice.roll());
        let state = state(&memory, &dice);
        (memory, dice, state)
    });
    let places = slow.places.iter().zip(&fast.places).enumerate();
    let other: Vec<_> = places
        .filter(|(_, (one, other))| one != other)
        .map(|(place, (one, other))| {
            (
                &fast_program.places[place],
                f64::from_bits(*one),
                f64::from_bits(*other),
                before.places[place],
            )
        })
        .collect();
    assert!(other.is_empty(), "{name}: {other:?}");
    assert_eq!(slow, fast, "{name}");
    (memory, dice)
}

/// Each file with rules has been compiled, as it is now.
#[test]
fn all_files_are_compiled() {
    let files = files(Path::new(FOLDER));
    assert_eq!(files.len(), super::written::MARKS.len());
    for (name, program) in files {
        assert!(program.compiled.is_some(), "{name} is not compiled");
    }
}

/// Each rule of each file does the same in both ways, whatever is in the memory, and so do many of them one after another.
#[test]
fn compiled_rules_do_the_same() {
    for (name, fast) in files(Path::new(FOLDER)) {
        let slow = Program {
            compiled: None,
            ..fast.clone()
        };
        let pair = [&slow, &fast];
        let numbers = numbers(&fast);
        for (rule, title) in fast.names.iter().enumerate() {
            for number in 0..TRIES {
                let mut dice = Dice::new((&name, rule, number));
                let memory = memory(&fast, &numbers, &mut dice);
                let now = memory.places[0];
                both(pair, &memory, &dice, title, |program, memory, mut roll| {
                    program.run(Rule(rule), memory, now, &mut roll);
                });
            }
        }
        for number in 0..TRIES {
            let mut dice = Dice::new((&name, number));
            let mut memory = memory(&fast, &numbers, &mut dice);
            let mut now = memory.places[0];
            for _ in 0..ROW {
                now += dice.roll() / 60.0;
                let rule = dice.below(fast.rules.len());
                let kind = dice.below(3);
                let title = &fast.names[rule];
                (memory, dice) =
                    both(
                        pair,
                        &memory,
                        &dice,
                        title,
                        |program, memory, mut roll| match kind {
                            0 => program.run(Rule(rule), memory, now, &mut roll),
                            1 => program.wake_up(rule, memory, now, &mut roll),
                            _ => drop(program.wake_first(memory, now, &mut roll)),
                        },
                    );
            }
        }
    }
}
