//! A JSON value that borrows its texts, so that reading a map copies almost nothing.

#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::fmt;
use std::ops::Index;

use serde::Deserialize;
use serde::de::{Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::Number;

/// Any JSON value.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Value<'a> {
    /// Nothing, which also stands for what is missing.
    Null,
    /// True or false.
    Flag(bool),
    /// A number.
    Number(Number),
    /// A text.
    Text(Cow<'a, str>),
    /// A list of values.
    List(Vec<Value<'a>>),
    /// Fields with their names, in the order of the file.
    Object(Vec<(Cow<'a, str>, Value<'a>)>),
}

impl<'a> Value<'a> {
    /// Returns the flag, if it is one.
    pub(crate) fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Flag(flag) => Some(*flag),
            _ => None,
        }
    }

    /// Returns the number, if it is one.
    pub(crate) fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Number(number) => number.as_f64(),
            _ => None,
        }
    }

    /// Returns the number, if it is a whole one that is not negative.
    pub(crate) fn as_u64(&self) -> Option<u64> {
        match self {
            Self::Number(number) => number.as_u64(),
            _ => None,
        }
    }

    /// Returns the text, if it is one.
    pub(crate) fn as_str(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }

    /// Returns the items of a list, or none if it is something else.
    pub(crate) fn items(&self) -> &[Value<'a>] {
        match self {
            Self::List(items) => items,
            _ => &[],
        }
    }

    /// Returns the last field with a name, if this is an object that has one.
    pub(crate) fn field_mut(&mut self, name: &str) -> Option<&mut Value<'a>> {
        let Self::Object(fields) = self else {
            return None;
        };
        let field = fields.iter_mut().rfind(|(known, _)| known == name);
        field.map(|(_, value)| value)
    }

    /// Replaces the last field of an object that has a name, or adds it.
    pub(crate) fn set(&mut self, name: &'static str, value: Value<'a>) {
        if let Some(field) = self.field_mut(name) {
            *field = value;
        } else if let Self::Object(fields) = self {
            fields.push((name.into(), value));
        }
    }

    /// Returns the fields of an object with their names, or none if it is something else.
    pub(crate) fn entries(&self) -> &[(Cow<'a, str>, Value<'a>)] {
        match self {
            Self::Object(entries) => entries,
            _ => &[],
        }
    }
}

impl Index<&str> for Value<'_> {
    type Output = Self;

    /// Returns the last field with a name, or null if there is none.
    fn index(&self, name: &str) -> &Self {
        let fields = match self {
            Self::Object(fields) => fields.as_slice(),
            _ => &[],
        };
        let field = fields.iter().rev().find(|(known, _)| known == name);
        field.map_or(&Value::Null, |(_, value)| value)
    }
}

impl<'de: 'a, 'a> Deserialize<'de> for Value<'a> {
    /// Reads any value.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(Builder)
    }
}

/// The name of a field.
#[derive(Deserialize)]
#[serde(transparent)]
struct Name<'a>(#[serde(borrow)] Cow<'a, str>);

/// Builds a value from what the file has.
struct Builder;

impl<'de> Visitor<'de> for Builder {
    type Value = Value<'de>;

    /// Says what is expected.
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any JSON value")
    }

    /// Builds nothing.
    fn visit_unit<E>(self) -> Result<Value<'de>, E> {
        Ok(Value::Null)
    }

    /// Builds a flag.
    fn visit_bool<E>(self, flag: bool) -> Result<Value<'de>, E> {
        Ok(Value::Flag(flag))
    }

    /// Builds a whole number that is not negative.
    fn visit_u64<E>(self, number: u64) -> Result<Value<'de>, E> {
        Ok(Value::Number(number.into()))
    }

    /// Builds a negative whole number.
    fn visit_i64<E>(self, number: i64) -> Result<Value<'de>, E> {
        Ok(Value::Number(number.into()))
    }

    /// Builds any other number.
    fn visit_f64<E>(self, number: f64) -> Result<Value<'de>, E> {
        Ok(Number::from_f64(number).map_or(Value::Null, Value::Number))
    }

    /// Borrows a text that is in the file as it is.
    fn visit_borrowed_str<E>(self, text: &'de str) -> Result<Value<'de>, E> {
        Ok(Value::Text(Cow::Borrowed(text)))
    }

    /// Copies a text that the file has in another form.
    fn visit_str<E: Error>(self, text: &str) -> Result<Value<'de>, E> {
        Ok(Value::Text(Cow::Owned(text.to_owned())))
    }

    /// Builds a list.
    fn visit_seq<A: SeqAccess<'de>>(self, mut list: A) -> Result<Value<'de>, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = list.next_element()? {
            items.push(item);
        }
        Ok(Value::List(items))
    }

    /// Builds an object.
    fn visit_map<A: MapAccess<'de>>(self, mut object: A) -> Result<Value<'de>, A::Error> {
        let mut fields = Vec::new();
        while let Some((Name(name), value)) = object.next_entry()? {
            fields.push((name, value));
        }
        Ok(Value::Object(fields))
    }
}
