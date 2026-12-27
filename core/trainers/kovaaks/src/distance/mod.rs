//! The distance that bots keep from the player.
//!
//! A bot of KovaaKs turns around ahead and back by its times. One of the source may move from one end of its distance to
//! the other instead, whatever its times are. Other ends and times let the new bot move about like that. No formula
//! gives them, so they are searched for (docs/porting-followup.md, C-038).

pub(crate) mod search;
pub(crate) mod walls;
pub(crate) mod write;
