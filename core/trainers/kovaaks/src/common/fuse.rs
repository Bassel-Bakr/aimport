//! How a bot kills itself, whatever it does that with.

/// Reason for a bot that hurts itself more than once while the player can hit it.
pub(crate) const AT_ONCE: &str =
    "it keeps its health until it dies, instead of losing some of it in steps";

/// How a bot kills itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Fuse {
    /// Time from its spawn to its death.
    pub(crate) life: f64,
    /// Its health once the player can hit it.
    pub(crate) health: f64,
    /// Damage that its explosions have done to the player by then.
    pub(crate) blast: f64,
}
