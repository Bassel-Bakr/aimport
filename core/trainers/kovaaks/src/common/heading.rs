//! What a direction means for an ability that leads there.

use contracts::scenario::profiles::Heading;

/// Tells whether a dash always leads to the same side.
pub(crate) fn is_side(heading: Heading) -> bool {
    matches!(heading, Heading::Left | Heading::Right)
}

/// Tells whether a dash follows the keys of the bot and not its view.
pub(crate) fn is_along(heading: Heading) -> bool {
    heading == Heading::Moving || is_side(heading)
}
