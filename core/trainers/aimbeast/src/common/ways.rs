//! The directions in which a bot can go by itself, as dashes and leaps have them.

use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::number;
use contracts::model::profiles::Heading;

/// Names of the records for where a bot blinks or leaps.
pub(crate) struct Ways {
    /// Whether it takes the direction in which the bot moves.
    pub moving: &'static str,
    /// How often it takes each other one: ahead, back, left, right, and all others.
    pub weights: [&'static str; 8],
}

/// Returns the records for where a bot blinks or leaps.
pub(crate) fn way_records(ways: &Ways, heading: Heading) -> Vec<NamedValue> {
    let only = match heading {
        Heading::Moving => return vec![(ways.moving, Value::Bool(true))],
        Heading::Ahead => ways.weights[0],
        Heading::Back => ways.weights[1],
        Heading::Left => ways.weights[2],
        Heading::Right => ways.weights[3],
    };
    let weights = ways.weights.iter();
    let weights = weights.map(|name| (*name, number(f64::from(*name == only))));
    weights.collect()
}
