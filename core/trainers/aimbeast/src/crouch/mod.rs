//! How bots crouch (docs/porting-followup.md, C-022).
//!
//! In the game, a bot tries to crouch each time that a timer T ends, by a chance c. A success
//! makes it crouch for a time d, or starts that time anew. With P as the chance that no try
//! within d succeeds, and r as the rest of d after the last of these tries, it crouches for
//! T(1/P - 1)/c + r at once on average, and stands for T/c - r.
//!
//! A bot in the neutral scenario crouches in intervals of the mean length a by a chance p each, so it crouches
//! for a/(1 - p) at once and stands for a/p. The timer starts anew with each movement profile, and
//! some bots change that quickly. So the new one is as short as it can be.

pub(crate) mod always;
pub(crate) mod player;
pub(crate) mod read;
#[cfg(test)]
mod tests;
pub(crate) mod tries;
pub(crate) mod write;
