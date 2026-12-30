//! The distance that bots keep from the player.
//!
//! A bot of Aimbeast that has left its distance once crosses all of it before it turns around, whatever
//! its own times are. One of the source may rest at an end, or turn around before it. Other ends and
//! pauses let the new bot move about like that. No formula gives them, so they are searched for
//! (docs/porting-followup.md, C-038).

pub(crate) mod mates;
pub(crate) mod read;
pub(crate) mod search;
pub(crate) mod sliding;
#[cfg(test)]
mod tests;
pub(crate) mod tight;
pub(crate) mod write;
