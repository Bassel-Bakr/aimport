//! How bots jump: with their movement profiles, by events, as leaps, or with a jetpack.
//!
//! A bot in the neutral scenario holds its jump key for whole intervals of the mean length m. In the game,
//! it tries to jump after each time by a chance. These lead to as many jumps:
//!
//! | The key is held | Time | Chance |
//! |---|---|---|
//! | by a chance p, and must be released before the next jump | 3m | 3p(1 - p) |
//! | by a chance p, and the bot jumps at each landing meanwhile | m(1 - p) | p |
//! | in turns with another key | 2m, with two pauses | 1 |
//!
//! That is for a bot that keeps its movement profile. If it changes it, the neutral scenario decides about the
//! key at once, or after the running interval if the profiles come in order. In the game, the bot
//! first waits for the whole time after a change, and never jumps if the next one comes before. So
//! [`tries`] fits the time into that of the profile, and does the opposite for a bot of the game.
//!
//! If the jumps also stand for pushes up, [`boosts`] says when they come.

pub(crate) mod air;
pub(crate) mod boosts;
pub(crate) mod bounces;
pub(crate) mod counts;
pub(crate) mod fuel;
pub(crate) mod hops;
pub(crate) mod jetpack;
pub(crate) mod leaps;
pub(crate) mod read;
#[cfg(test)]
mod tests;
pub(crate) mod tries;
pub(crate) mod write;
