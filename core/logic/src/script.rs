//! What a file with rules looks like, before its words are looked up.

use crate::check::has_circle;
use crate::expression::Expression;
use crate::parse::{expression, is_letter};
use crate::program::{Program, Rule, Step};
use serde::Deserialize;
use std::collections::BTreeMap;

/// The name of the time, which every file knows.
pub(crate) const NOW: &str = "now";

/// A file with rules.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Script {
    /// How many seconds before its time a rule may run, so that rounding never delays it by a frame.
    #[serde(default)]
    early: f64,
    /// The names of what the program sets.
    inputs: Vec<String>,
    /// The numbers with names.
    #[serde(default)]
    values: BTreeMap<String, f64>,
    /// What the rules remember, and what it is at the start.
    #[serde(default)]
    state: BTreeMap<String, f64>,
    /// The names of what the rules can tell the program.
    #[serde(default)]
    tells: Vec<String>,
    /// The rules.
    rules: BTreeMap<String, Vec<Line>>,
}

/// A step of a rule.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Line {
    /// One in a few words.
    Words(String),
    /// One of two lists.
    If(If),
    /// A rule for later.
    Wait(Wait),
    /// A rule for later, after a time that each frame takes something from, unless it waits already.
    Delay(Delay),
    /// The same, but it waits anew.
    DelayAnew(DelayAnew),
    /// A rule for later, if there is a time until then.
    Timer(Timer),
    /// A rule that comes again and again.
    Every(Every),
    /// How long a rule still waits.
    Left(Left),
}

/// Steps that depend on a test.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct If {
    /// The test.
    #[serde(rename = "if")]
    test: String,
    /// The steps if it is true.
    then: Vec<Line>,
    /// The steps if it is false.
    #[serde(default, rename = "else")]
    otherwise: Vec<Line>,
}

/// A rule that runs later.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Wait {
    /// How many seconds later.
    wait: String,
    /// The name of the rule.
    then: String,
}

/// A rule that runs once enough frames have gone by, which take their lengths from the time one by one, rounded like in a game.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Delay {
    /// How many seconds are left at first.
    delay: String,
    /// The name of the rule.
    then: String,
}

/// A rule that does the same, but waits anew if it does so already.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DelayAnew {
    /// How many seconds are left at first.
    delay_anew: String,
    /// The name of the rule.
    then: String,
}

/// A rule that runs later, or never if there is no time until then.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Timer {
    /// How many seconds later.
    timer: String,
    /// The name of the rule.
    then: String,
}

/// A rule that runs again and again, or never if there is no time between.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Every {
    /// How many seconds are between.
    every: String,
    /// The name of the rule.
    then: String,
}

/// How long a rule still waits for its timer.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Left {
    /// The name of the rule.
    left: String,
    /// The part of the state into which that is written.
    #[serde(rename = "in")]
    place: String,
}

/// All names of a file, by which its steps are read.
struct Names<'a> {
    /// Those of places in the memory, with that of the first one that rules can change.
    places: &'a [String],
    /// Where the state begins in them.
    state: usize,
    /// Those of the rules.
    rules: &'a [String],
    /// Those of what the program can be told.
    tells: &'a [String],
}

/// Returns where a name is in a list.
pub(crate) fn find(all: &[String], name: &str) -> Option<usize> {
    all.iter().position(|it| it == name)
}

impl TryFrom<Script> for Program {
    type Error = String;

    fn try_from(script: Script) -> Result<Self, String> {
        let Script {
            early,
            inputs,
            values,
            state,
            tells,
            rules,
        } = script;
        let count = 1 + inputs.len();
        let mut start = vec![0.0; count];
        start.extend(values.values().chain(state.values()));
        let first = count + values.len();
        let mut places = vec![NOW.to_owned()];
        places.extend(inputs.into_iter().chain(values.into_keys()));
        places.extend(state.into_keys());
        let twice = places.iter().enumerate();
        let twice = twice
            .into_iter()
            .find(|(at, it)| find(&places, it) != Some(*at));
        if let Some((_, name)) = twice {
            return Err(format!("\"{name}\" is there twice"));
        }
        let (names, lines): (Vec<_>, Vec<_>) = rules.into_iter().unzip();
        let known = Names {
            places: &places,
            state: first,
            rules: &names,
            tells: &tells,
        };
        let steps = names.iter().zip(&lines).map(|(name, lines)| {
            let steps = known.steps(lines);
            steps.map_err(|error| format!("rule \"{name}\": {error}"))
        });
        let rules: Box<[_]> = steps.collect::<Result<_, _>>()?;
        if let Some(rule) = has_circle(&rules) {
            let name = &names[rule];
            return Err(format!("rule \"{name}\" runs itself without waiting"));
        }
        let program = Self {
            early,
            places,
            names,
            tells,
            start: start.into(),
            values: count..first,
            rules,
            #[cfg(feature = "compiled-rules")]
            compiled: None,
        };
        #[cfg(feature = "compiled-rules")]
        let program = Self {
            compiled: crate::compiled::find(program.mark())?,
            ..program
        };
        Ok(program)
    }
}

impl Names<'_> {
    /// Reads a list of steps.
    fn steps(&self, lines: &[Line]) -> Result<Box<[Step]>, String> {
        lines.iter().map(|line| self.step(line)).collect()
    }

    /// Reads a step.
    fn step(&self, line: &Line) -> Result<Step, String> {
        Ok(match line {
            Line::Words(words) => self.words(words.trim())?,
            Line::If(If {
                test,
                then,
                otherwise,
            }) => Step::If {
                test: self.value(test)?,
                then: self.steps(then)?,
                otherwise: self.steps(otherwise)?,
            },
            Line::Wait(Wait { wait, then }) => Step::Wait(self.rule(then)?, self.value(wait)?),
            Line::Delay(Delay { delay, then }) => Step::Delay(self.rule(then)?, self.value(delay)?),
            Line::DelayAnew(DelayAnew { delay_anew, then }) => {
                Step::DelayAnew(self.rule(then)?, self.value(delay_anew)?)
            }
            Line::Timer(Timer { timer, then }) => Step::Timer(self.rule(then)?, self.value(timer)?),
            Line::Every(Every { every, then }) => Step::Every(self.rule(then)?, self.value(every)?),
            Line::Left(Left { left, place }) => Step::Left(self.rule(left)?, self.changed(place)?),
        })
    }

    /// Reads a step in a few words.
    fn words(&self, words: &str) -> Result<Step, String> {
        let end = words.find(|it| !is_letter(it)).unwrap_or(words.len());
        let (first, rest) = words.split_at(end);
        let rest = rest.trim();
        if let Some(value) = rest.strip_prefix('=').filter(|it| !it.starts_with('=')) {
            return Ok(Step::Set(self.changed(first)?, self.value(value)?));
        }
        match first {
            "go" => self.rule(rest).map(Step::Go),
            "stop" => self.rule(rest).map(Step::Stop),
            "wake" => {
                let rules = rest.split_whitespace().map(|name| self.rule(name));
                rules.collect::<Result<_, _>>().map(Step::Wake)
            }
            "tell" => {
                let tell = find(self.tells, rest);
                let tell = tell.ok_or_else(|| format!("\"{rest}\" is not in \"tells\""))?;
                Ok(Step::Tell(tell))
            }
            _ => Err(format!("\"{words}\" is no step")),
        }
    }

    /// Reads a value.
    fn value(&self, text: &str) -> Result<Expression, String> {
        expression(text.trim(), &|name| find(self.places, name))
    }

    /// Returns the place of a part of the state.
    fn changed(&self, name: &str) -> Result<usize, String> {
        let place = find(self.places, name);
        let place = place.filter(|place| *place >= self.state);
        place.ok_or_else(|| format!("\"{name}\" is not in \"state\", so nothing can change it"))
    }

    /// Returns a rule.
    fn rule(&self, name: &str) -> Result<Rule, String> {
        let rule = find(self.rules, name).map(Rule);
        rule.ok_or_else(|| format!("there is no rule \"{name}\""))
    }
}
