//! The dash of a bot, which is a blink in the game.
//!
//! A blink moves the bot evenly to a place, and walls stop it. The bot does not walk meanwhile. A
//! timer starts when the bot appears, and each time that it ends, the bot blinks and the timer starts
//! again. If the bot does not move at that moment, a blink along its movement is left out. A bot that
//! blinks when it is hit has no timer, and blinks at once after each hit that leaves it alive, unless it
//! still blinks (docs/porting-followup.md, C-046).

pub(crate) mod read;
pub(crate) mod rockets;
pub(crate) mod write;
