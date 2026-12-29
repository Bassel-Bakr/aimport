//! Who leads a character, as somebody makes it. That is once before a run, so it may allocate, unlike all that these do in each frame.

use super::figure::Mind;
use super::figure::hands::Hands;
use super::pilot::Pilot;

impl Mind {
    /// Returns the controller of a bot as who leads a character.
    pub(crate) fn of_bot(pilot: Pilot) -> Self {
        Self::Pilot(Box::new(pilot))
    }

    /// Returns a player as who leads a character.
    pub(crate) fn of_player(hands: Hands) -> Self {
        Self::Player(Box::new(hands))
    }
}
