//! Writes rules as code (docs/logic.md, "Compiled rules"). Only the build of this crate does that.

use crate::expression::{Expression, Function, Two};
use crate::program::{Program, Rule, Step};

/// Returns the code of all files, each with its name.
pub(crate) fn code(files: &[(String, Program)]) -> String {
    let marks: Vec<_> = files.iter().map(|(_, program)| program.mark()).collect();
    let run = "rule: usize, memory: &mut Memory, roll: &mut Roll";
    let mut text = format!("pub(super) const MARKS: &[u64] = &{marks:?};\n");
    text += &format!("pub(super) fn run(file: usize, {run}) {{\nmatch file {{\n");
    for file in 0..files.len() {
        text += &format!("{file} => file_{file}::run(rule, memory, roll),\n");
    }
    text += "_ => unreachable!(),\n}\n}\n";
    for (file, (name, program)) in files.iter().enumerate() {
        text += &format!("/// {name}\nmod file_{file} {{\nuse super::*;\n");
        text += &format!("pub(super) fn run({run}) {{\n");
        text += "let mut places = std::mem::take(&mut memory.places);\n";
        text += "let all = (&mut *places).try_into().expect(\"it is a memory of these rules\");\n";
        text += "match rule {\n";
        for rule in 0..program.rules.len() {
            text += &format!("{rule} => rule_{rule}(all, memory, roll),\n");
        }
        text += "_ => unreachable!(),\n}\nmemory.places = places;\n}\n";
        for (rule, (name, steps)) in program.names.iter().zip(&program.rules).enumerate() {
            let count = program.places.len();
            text += &format!(
                "/// {name}\nfn rule_{rule}(all: &mut [f64; {count}], memory: &mut Memory, roll: &mut Roll) {{\n"
            );
            text += &program.list(steps);
            text += "}\n";
        }
        text += "}\n";
    }
    text
}

impl Program {
    /// Returns the code of a list of steps.
    fn list(&self, steps: &[Step]) -> String {
        steps.iter().map(|step| self.line(step)).collect()
    }

    /// Returns the code of a step.
    fn line(&self, step: &Step) -> String {
        match step {
            Step::Set(place, value) => format!("all[{place}] = {};\n", self.number(value)),
            Step::Go(Rule(rule)) => format!("rule_{rule}(all, memory, roll);\n"),
            Step::If {
                test,
                then,
                otherwise,
            } => {
                let [then, otherwise] = [then, otherwise].map(|steps| self.list(steps));
                let test = self.test(test);
                format!("if {test} {{\n{then}}} else {{\n{otherwise}}}\n")
            }
            Step::Wait(Rule(rule), time) => {
                let time = self.number(time);
                format!("let time = {time};\nmemory.wait(Rule({rule}), all[0], time);\n")
            }
            Step::Delay(Rule(rule), time) => {
                let time = self.number(time);
                format!("let time = {time};\nmemory.delay(Rule({rule}), all[0], time);\n")
            }
            Step::DelayAnew(Rule(rule), time) => {
                let time = self.number(time);
                format!("let time = {time};\nmemory.delay_anew(Rule({rule}), all[0], time);\n")
            }
            Step::Timer(Rule(rule), time) => self.begin(*rule, time, false),
            Step::Every(Rule(rule), time) => self.begin(*rule, time, true),
            Step::Stop(Rule(rule)) => {
                format!("memory.plan(Rule({rule}), f64::INFINITY, 0.0);\n")
            }
            Step::Left(Rule(rule), place) => {
                format!("all[{place}] = memory.left(Rule({rule}), all[0]);\n")
            }
            Step::Wake(rules) => self.waking(rules),
            Step::Tell(tell) => format!("memory.told |= 1 << {tell};\n"),
        }
    }

    /// Returns the code that lets a rule run after a time, or never if there is none.
    fn begin(&self, rule: usize, time: &Expression, repeats: bool) -> String {
        let time = self.number(time);
        format!("let time = {time};\nmemory.begin(Rule({rule}), all[0], time, {repeats});\n")
    }

    /// Returns the code that runs those rules whose time has come.
    fn waking(&self, rules: &[Rule]) -> String {
        let early = literal(self.early);
        let until = if self.is_late {
            format!("(all[0] + {early}).next_down()")
        } else {
            format!("all[0] + {early}")
        };
        let list: Vec<_> = rules
            .iter()
            .map(|Rule(rule)| format!("Rule({rule})"))
            .collect();
        let list = list.join(", ");
        let count = rules.len();
        let mut text = format!("for _ in 0..{count} {{\n");
        text += &format!("let due = memory.due(&[{list}], {until});\n");
        text += "let Some(Rule(rule)) = due else { break };\nmatch rule {\n";
        for Rule(rule) in rules {
            text += &format!("{rule} => rule_{rule}(all, memory, roll),\n");
        }
        text + "_ => unreachable!(),\n}\n}\n"
    }

    /// Returns the code of a value.
    fn number(&self, value: &Expression) -> String {
        match value {
            Expression::Number(number) => literal(*number),
            Expression::Place(place) if self.values.contains(place) => literal(self.start[*place]),
            Expression::Place(place) => format!("all[{place}]"),
            Expression::Minus(one) => format!("(-{})", self.number(one)),
            Expression::Two(two, sides) => match sign(*two) {
                Some(sign) => self.pair(sign, sides),
                None => format!("f64::from({})", self.test(value)),
            },
            Expression::Not(_) => format!("f64::from({})", self.test(value)),
            Expression::Call(function, values) => self.call(*function, values),
        }
    }

    /// Returns the code of two values with a sign between them.
    fn pair(&self, sign: &str, [first, second]: &[Expression; 2]) -> String {
        format!("({} {sign} {})", self.number(first), self.number(second))
    }

    /// Returns the code of a function.
    fn call(&self, function: Function, values: &[Expression]) -> String {
        if let (Function::Either, [test, first, second]) = (function, values) {
            let [first, second] = [first, second].map(|value| self.number(value));
            return format!("(if {} {{ {first} }} else {{ {second} }})", self.test(test));
        }
        let all: Vec<_> = values.iter().map(|value| self.number(value)).collect();
        let all = all.join(", ");
        match function {
            Function::Min => format!("maths::smaller({all})"),
            Function::Max => format!("maths::larger({all})"),
            Function::Abs => format!("f64::abs({all})"),
            Function::Sqrt => format!("f64::sqrt({all})"),
            Function::Floor => format!("f64::floor({all})"),
            Function::Single => format!("maths::single({all})"),
            Function::Sign => format!("maths::sign({all})"),
            Function::Clamp => format!("maths::clamp({all})"),
            Function::Toward => format!("maths::toward({all})"),
            Function::Random => format!("maths::random({all}, roll)"),
            Function::RandomSingle => format!("maths::random_single({all}, roll)"),
            Function::RandomScaled => format!("maths::random_scaled({all}, roll)"),
            Function::Chance => format!("f64::from(maths::chance({all}, roll))"),
            Function::Weighted => format!("f64::from(maths::weighted({all}, roll))"),
            Function::Either => all,
        }
    }

    /// Returns the code of a test, which is true for everything but 0.
    fn test(&self, value: &Expression) -> String {
        match value {
            Expression::Not(one) => format!("(!{})", self.test(one)),
            Expression::Two(two, sides) => match (compared(*two), joined(*two)) {
                (Some(sign), _) => self.pair(sign, sides),
                (None, Some(sign)) => {
                    let [first, second] = &**sides;
                    format!("({} {sign} {})", self.test(first), self.test(second))
                }
                (None, None) => format!("({} != 0.0)", self.number(value)),
            },
            Expression::Call(Function::Chance, one) => {
                format!("maths::chance({}, roll)", self.number(&one[0]))
            }
            Expression::Call(Function::Weighted, one) => {
                format!("maths::weighted({}, roll)", self.number(&one[0]))
            }
            Expression::Call(Function::Either, all) => {
                let [test, first, second] = [0, 1, 2].map(|at| self.test(&all[at]));
                format!("(if {test} {{ {first} }} else {{ {second} }})")
            }
            _ => format!("({} != 0.0)", self.number(value)),
        }
    }
}

/// Returns the code of a number, which stands for exactly that one.
fn literal(number: f64) -> String {
    if number.is_finite() {
        format!("({number:?}_f64)")
    } else {
        format!("f64::from_bits({})", number.to_bits())
    }
}

/// Returns the sign of a calculation.
fn sign(two: Two) -> Option<&'static str> {
    match two {
        Two::Add => Some("+"),
        Two::Subtract => Some("-"),
        Two::Multiply => Some("*"),
        Two::Divide => Some("/"),
        _ => None,
    }
}

/// Returns the sign of a comparison.
fn compared(two: Two) -> Option<&'static str> {
    match two {
        Two::Less => Some("<"),
        Two::AtMost => Some("<="),
        Two::More => Some(">"),
        Two::AtLeast => Some(">="),
        Two::Same => Some("=="),
        Two::Other => Some("!="),
        _ => None,
    }
}

/// Returns the sign that joins two tests.
fn joined(two: Two) -> Option<&'static str> {
    match two {
        Two::And => Some("&&"),
        Two::Or => Some("||"),
        _ => None,
    }
}
