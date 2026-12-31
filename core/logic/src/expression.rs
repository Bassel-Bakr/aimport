//! Values that rules work out from others.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::maths;

/// Something that has a value.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Expression {
    /// A number.
    Number(f64),
    /// What is at a place of the memory.
    Place(usize),
    /// Whether something is false.
    Not(Box<Expression>),
    /// The negative value of something.
    Minus(Box<Expression>),
    /// What comes from two values.
    Two(Two, Box<[Expression; 2]>),
    /// What a function makes of its values.
    Call(Function, Box<[Expression]>),
}

/// What makes one value of two.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Two {
    /// Their sum.
    Add,
    /// Their difference.
    Subtract,
    /// Their product.
    Multiply,
    /// Their quotient.
    Divide,
    /// Whether the first one is smaller.
    Less,
    /// Whether the first one is not larger.
    AtMost,
    /// Whether the first one is larger.
    More,
    /// Whether the first one is not smaller.
    AtLeast,
    /// Whether they are equal.
    Same,
    /// Whether they are not equal.
    Other,
    /// Whether both are true.
    And,
    /// Whether one of them is true.
    Or,
}

/// A function with a name.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Function {
    /// The smaller value.
    Min,
    /// The larger value.
    Max,
    /// The value without its sign.
    Abs,
    /// The square root.
    Sqrt,
    /// The next whole number below.
    Floor,
    /// The nearest number of 32 bits.
    Single,
    /// -1, 0 or 1.
    Sign,
    /// A value between two others.
    Clamp,
    /// A value that moves towards another one.
    Toward,
    /// One of two values, by a test.
    Either,
    /// A random number between two others.
    Random,
    /// The same with 32 bits after each step, which no file names.
    RandomSingle,
    /// The same in the order of the engine, which no file names either.
    RandomScaled,
    /// Whether something with a chance happens.
    Chance,
    /// Whether something with a chance happens, also if the random number is the chance itself.
    Weighted,
}

impl Function {
    /// Returns the function with a name, and how many values it takes.
    pub(crate) fn named(name: &str) -> Option<(Self, usize)> {
        Some(match name {
            "min" => (Self::Min, 2),
            "max" => (Self::Max, 2),
            "abs" => (Self::Abs, 1),
            "sqrt" => (Self::Sqrt, 1),
            "floor" => (Self::Floor, 1),
            "single" => (Self::Single, 1),
            "sign" => (Self::Sign, 1),
            "clamp" => (Self::Clamp, 3),
            "toward" => (Self::Toward, 3),
            "either" => (Self::Either, 3),
            "random" => (Self::Random, 2),
            "chance" => (Self::Chance, 1),
            "weighted" => (Self::Weighted, 1),
            _ => return None,
        })
    }
}

/// Tells whether a value counts as true.
pub(crate) fn is_true(value: f64) -> bool {
    value != 0.0
}

impl Expression {
    /// Works out the value with a memory and random numbers from 0 to 1.
    pub(crate) fn value(&self, memory: &[f64], roll: &mut impl FnMut() -> f64) -> f64 {
        match self {
            Self::Number(number) => *number,
            Self::Place(place) => memory[*place],
            Self::Not(one) => f64::from(!is_true(one.value(memory, roll))),
            Self::Minus(one) => -one.value(memory, roll),
            Self::Two(two, sides) => two.value(sides, memory, roll),
            Self::Call(function, values) => function.value(values, memory, roll),
        }
    }
}

impl Two {
    /// Works out the value of two sides. The second one is left out where it does not matter.
    fn value(
        self,
        [first, second]: &[Expression; 2],
        memory: &[f64],
        roll: &mut impl FnMut() -> f64,
    ) -> f64 {
        let first = first.value(memory, roll);
        match (self, is_true(first)) {
            (Self::And, false) => return 0.0,
            (Self::Or, true) => return 1.0,
            _ => {}
        }
        let second = second.value(memory, roll);
        match self {
            Self::Add => first + second,
            Self::Subtract => first - second,
            Self::Multiply => first * second,
            Self::Divide => first / second,
            Self::Less => f64::from(first < second),
            Self::AtMost => f64::from(first <= second),
            Self::More => f64::from(first > second),
            Self::AtLeast => f64::from(first >= second),
            Self::Same => f64::from(first == second),
            Self::Other => f64::from(first != second),
            Self::And | Self::Or => f64::from(is_true(second)),
        }
    }
}

impl Function {
    /// Works out its value. Reading a file has made sure that it has as many values as it takes.
    fn value(self, values: &[Expression], memory: &[f64], roll: &mut impl FnMut() -> f64) -> f64 {
        if self == Self::Either {
            let is_first = is_true(values[0].value(memory, roll));
            return values[if is_first { 1 } else { 2 }].value(memory, roll);
        }
        let mut all = [0.0; 3];
        for (place, value) in all.iter_mut().zip(values) {
            *place = value.value(memory, roll);
        }
        let [first, second, third] = all;
        match self {
            Self::Min => maths::smaller(first, second),
            Self::Max => maths::larger(first, second),
            Self::Abs => first.abs(),
            Self::Sqrt => first.sqrt(),
            Self::Floor => first.floor(),
            Self::Single => maths::single(first),
            Self::Sign => maths::sign(first),
            Self::Clamp => maths::clamp(first, second, third),
            Self::Toward => maths::toward(first, second, third),
            Self::Random => maths::random(first, second, roll),
            Self::RandomSingle => maths::random_single(first, second, roll),
            Self::RandomScaled => maths::random_scaled(first, second, roll),
            Self::Weighted => f64::from(maths::weighted(first, roll)),
            Self::Chance => f64::from(maths::chance(first, roll)),
            Self::Either => first,
        }
    }
}
