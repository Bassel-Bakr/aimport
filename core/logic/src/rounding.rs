//! Turns values into the same ones worked out with numbers of 32 bits, while a file of rules is read (docs/logic.md).

use crate::expression::{Expression, Function, Two};
use crate::maths;

impl Expression {
    /// Returns the same value worked out with numbers of 32 bits: each number and each result on the way there is rounded to one, like in the code of a game that only has such
    /// numbers. Comparing, choosing and taking a sign away needs no rounding.
    pub(crate) fn rounded(self) -> Self {
        let round = |value: Self| Self::Call(Function::Single, Box::new([value]));
        match self {
            Self::Number(number) => Self::Number(maths::single(number)),
            Self::Place(place) => Self::Place(place),
            Self::Not(one) => Self::Not(Box::new(one.rounded())),
            Self::Minus(one) => Self::Minus(Box::new(one.rounded())),
            Self::Two(two, sides) => {
                let value = Self::Two(two, Box::new(sides.map(Self::rounded)));
                let is_sum = [Two::Add, Two::Subtract, Two::Multiply, Two::Divide].contains(&two);
                if is_sum { round(value) } else { value }
            }
            Self::Call(function, values) => {
                let values = values.into_iter().map(Self::rounded).collect();
                let function = match function {
                    Function::Random => Function::RandomSingle,
                    other => other,
                };
                let value = Self::Call(function, values);
                let is_exact = ![Function::Sqrt, Function::Toward].contains(&function);
                if is_exact { value } else { round(value) }
            }
        }
    }
}
