//! What a search gets from above to play a new bot by the rules of the game. No feature can write and play all files of
//! a bot by itself.

use std::fmt;

/// Runs of a new bot in the files that it gets with some settings.
pub(crate) struct Trial<S, T> {
    /// Everything that they depend on besides these settings.
    pub key: String,
    /// Returns what they show, if the bot can be played.
    pub play: Box<dyn Fn(S) -> Option<T> + Send + Sync>,
}

impl<S, T> fmt::Debug for Trial<S, T> {
    /// Writes everything that they depend on.
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(&self.key)
    }
}
