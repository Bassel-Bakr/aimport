//! How bots turn around at walls.
//!
//! A bot of Aimbeast looks for walls in four directions. While one is close, the bot turns away from it
//! again and again, and does not turn to it by its own times. One of the source may wait until the wall
//! has made it slow, or turn around because it is slow without a wall. A range to look for walls and
//! other times between its turns let the new bot move about like that. Some of them are tried, and the
//! best ones are taken (docs/porting-followup.md, C-039).
//!
//! Walls of the source may also throw back a bot in the air. The new one has to gain its speed again
//! there, which a stronger control in the air makes faster (C-042). Other bots of the source may push it
//! away from a wall, so the new one turns around farther from that wall. Pushes also make it faster than
//! it gets by itself, which a higher speed can stand in for (C-045).

pub(crate) mod looking;
pub(crate) mod read;
pub(crate) mod rebounds;
pub(crate) mod search;
pub(crate) mod slopes;
#[cfg(test)]
mod tests;
pub(crate) mod turns;
pub(crate) mod write;
