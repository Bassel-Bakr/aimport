//! How the game writes numbers, vectors and names.

use geometry::space::Point;
use support::settings::parse_signed;

/// Shortest time in seconds before something happens that is written.
pub(crate) const SHORTEST_DELAY: f64 = 0.001;

/// Writes a number like the game, with up to six decimals and at least one.
pub(crate) fn format_number(number: f64) -> String {
    let text = format!("{number:.6}");
    let text = text.trim_end_matches('0');
    let zero = if text.ends_with('.') { "0" } else { "" };
    format!("{text}{zero}")
}

/// Replaces characters that would end a line.
pub(crate) fn clean(name: &str) -> String {
    name.replace(char::is_control, "_")
}

/// Reads a vector such as `X=3000.000 Y=0.000 Z=0.000`. Numbers that are missing
/// or not usable are 0.
pub(crate) fn parse_vector(text: &str) -> Point {
    let axes = text.split_whitespace();
    let axes = axes.map(|axis| parse_signed(axis.split_once('=')?.1));
    let mut axes = axes.map(Option::unwrap_or_default);
    Point::from([(); 3].map(|()| axes.next().unwrap_or_default()))
}

/// Writes three distances.
pub(crate) fn format_vector([x, y, z]: [f64; 3]) -> String {
    format!("X={x:.3} Y={y:.3} Z={z:.3}")
}
