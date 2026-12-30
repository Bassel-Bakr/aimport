//! Invisible blocks that carry a bot along a way (docs/porting-followup.md, C-051).

use crate::common::blocks::Block;
use geometry::space::Point;

/// A block that moves to its next place in each step, and rests for the longest frame before the next one.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Ride {
    /// Where the bot appears.
    pub start: Point,
    /// Where it is at first.
    pub first: Block,
    /// Where it goes from there.
    pub places: Vec<Block>,
    /// Seconds of the game from the begin of the run to its first way.
    pub begins: f64,
    /// Seconds of the game from one way to the next.
    pub step: f64,
    /// Seconds of the game from one end of its timer to the next one. Nothing happens at an end while the block moves, so a way that comes too late only costs the time to the next end.
    pub beat: f64,
    /// Seconds of the game that a way takes. A block whose way ends in a frame does not move once more in it, so the next way only begins in time if this one is over a frame before
    /// that.
    pub way: f64,
    /// The power of the curve on which each way begins and ends softly. It is 1 if the block is equally fast all the time.
    pub power: f64,
    /// Whether it goes to its first place there again after the last one, and so on.
    pub goes_round: bool,
    /// A block that stays below the start, for bots that come back while the other one is somewhere else.
    pub waits: Option<Block>,
}

impl Ride {
    /// Returns the block at all of its places, and the one that stays.
    pub fn blocks(&mut self) -> impl Iterator<Item = &mut Block> {
        let moving = [&mut self.first].into_iter().chain(&mut self.places);
        moving.chain(&mut self.waits)
    }
}
