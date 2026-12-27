//! Reads values that are written as text, such as `floor.way < floor.range and not is_locked`.

use crate::expression::{Expression, Function, Two};
use std::iter::Peekable;
use std::vec::IntoIter;

/// A part of a text.
#[derive(Debug, Clone, PartialEq)]
enum Token {
    /// A number.
    Number(f64),
    /// A name or a word.
    Word(String),
    /// A sign, such as `<=`.
    Sign(&'static str),
}

/// All signs. Longer ones come first, because some begin with others.
const SIGNS: [&str; 14] = [
    "<=", ">=", "==", "!=", "<", ">", "+", "-", "*", "/", "(", ")", ",", "=",
];

/// What binds two sides, from the loosest to the tightest.
const LEVELS: [&[(&str, Two)]; 5] = [
    &[("or", Two::Or)],
    &[("and", Two::And)],
    &[
        ("<", Two::Less),
        ("<=", Two::AtMost),
        (">", Two::More),
        (">=", Two::AtLeast),
        ("==", Two::Same),
        ("!=", Two::Other),
    ],
    &[("+", Two::Add), ("-", Two::Subtract)],
    &[("*", Two::Multiply), ("/", Two::Divide)],
];

/// The level below which `not` stands.
const NOT: usize = 2;

/// Tells whether a letter can be in a name.
pub(crate) fn is_letter(letter: char) -> bool {
    letter.is_ascii_alphanumeric() || letter == '_' || letter == '.'
}

/// Splits a text into its parts.
fn tokens(text: &str) -> Result<Vec<Token>, String> {
    let mut found = Vec::new();
    let mut rest = text.trim_start();
    while !rest.is_empty() {
        let end = rest.find(|it| !is_letter(it)).unwrap_or(rest.len());
        let (token, length) = if end > 0 {
            (word(&rest[..end])?, end)
        } else {
            let sign = SIGNS.into_iter().find(|sign| rest.starts_with(sign));
            let sign = sign.ok_or_else(|| format!("nobody knows the sign at \"{rest}\""))?;
            (Token::Sign(sign), sign.len())
        };
        found.push(token);
        rest = rest[length..].trim_start();
    }
    Ok(found)
}

/// Reads a word, which is a number if it begins with a digit.
fn word(text: &str) -> Result<Token, String> {
    if text.starts_with(|it: char| it.is_ascii_digit()) {
        let number = text.parse();
        return number
            .map(Token::Number)
            .map_err(|_| format!("\"{text}\" is no number"));
    }
    Ok(Token::Word(text.to_owned()))
}

/// Reads a value. Something tells where each name is in the memory.
pub(crate) fn expression(
    text: &str,
    place: &impl Fn(&str) -> Option<usize>,
) -> Result<Expression, String> {
    let mut reader = Reader {
        rest: tokens(text)?.into_iter().peekable(),
        place,
    };
    let found = reader.level(0);
    let found = found.map_err(|error| format!("{error} in \"{text}\""))?;
    match reader.rest.next() {
        None => Ok(found),
        Some(_) => Err(format!("\"{text}\" goes on after its end")),
    }
}

/// Goes through the parts of a text.
struct Reader<'a, F> {
    /// Those that are left.
    rest: Peekable<IntoIter<Token>>,
    /// Tells where a name is in the memory.
    place: &'a F,
}

impl<F: Fn(&str) -> Option<usize>> Reader<'_, F> {
    /// Takes a sign or a word if it comes next.
    fn takes(&mut self, wanted: &str) -> bool {
        let is_wanted = |token: &Token| match token {
            Token::Sign(sign) => *sign == wanted,
            Token::Word(word) => word == wanted,
            Token::Number(_) => false,
        };
        self.rest.next_if(is_wanted).is_some()
    }

    /// Takes a sign that has to come next.
    fn needs(&mut self, wanted: &str) -> Result<(), String> {
        if self.takes(wanted) {
            Ok(())
        } else {
            Err(format!("a \"{wanted}\" is missing"))
        }
    }

    /// Reads what is bound at a level or tighter.
    fn level(&mut self, level: usize) -> Result<Expression, String> {
        if level == NOT && self.takes("not") {
            return Ok(Expression::Not(Box::new(self.level(level)?)));
        }
        let Some(binders) = LEVELS.get(level) else {
            return self.single();
        };
        let mut left = self.level(level + 1)?;
        while let Some((_, two)) = binders.iter().find(|(sign, _)| self.takes(sign)) {
            let right = self.level(level + 1)?;
            left = Expression::Two(*two, Box::new([left, right]));
        }
        Ok(left)
    }

    /// Reads one value: a number, a name, a function or something in brackets.
    fn single(&mut self) -> Result<Expression, String> {
        if self.takes("-") {
            return Ok(Expression::Minus(Box::new(self.single()?)));
        }
        if self.takes("(") {
            let inner = self.level(0)?;
            self.needs(")")?;
            return Ok(inner);
        }
        match self.rest.next() {
            Some(Token::Number(number)) => Ok(Expression::Number(number)),
            Some(Token::Word(name)) if self.takes("(") => self.call(&name),
            Some(Token::Word(name)) if name == "true" => Ok(Expression::Number(1.0)),
            Some(Token::Word(name)) if name == "false" => Ok(Expression::Number(0.0)),
            Some(Token::Word(name)) => (self.place)(&name)
                .map(Expression::Place)
                .ok_or_else(|| format!("nobody knows \"{name}\"")),
            _ => Err("a value is missing".to_owned()),
        }
    }

    /// Reads the values of a function after its first bracket.
    fn call(&mut self, name: &str) -> Result<Expression, String> {
        let known = Function::named(name);
        let (function, count) = known.ok_or_else(|| format!("nobody knows \"{name}\""))?;
        let mut values = Vec::with_capacity(count);
        for index in 0..count {
            if index > 0 {
                self.needs(",")?;
            }
            values.push(self.level(0)?);
        }
        self.needs(")")?;
        Ok(Expression::Call(function, values.into()))
    }
}
