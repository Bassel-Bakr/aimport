//! How a hit of a bot turns the view of the player up (`AB_C_Trainer` `Aimpunch_TL`, docs/app.md).

use crate::zones::reels::Reel;

/// What the last hit does to the view.
#[derive(Debug, Clone)]
pub(super) struct Flinch {
    /// The time line for that.
    reel: Reel,
    /// How far it turns the view up in a frame at its end, in degrees.
    most: f64,
    /// How far the view still has to turn in the next frame.
    turn: f64,
}

impl Flinch {
    /// Begins without a hit.
    pub(super) fn new() -> Self {
        Self {
            reel: Reel::new(1.0),
            most: 0.0,
            turn: 0.0,
        }
    }

    /// Hears about a hit that turns the view so far and for so long, which begins anew with each one (28690, 28849). The time line is as long as that, and goes on by a second in each
    /// second (`Aimpunch_TL_Template`).
    pub(super) fn hear(&mut self, [most, time]: [f64; 2]) {
        self.most = most;
        self.reel = Reel::new(time);
        self.reel.play_from_start();
    }

    /// Goes on for a frame, and tells whether it did (28769).
    pub(super) fn step(&mut self, frame: f64) -> bool {
        let shown = self.reel.step(frame);
        self.turn += shown.map_or(0.0, |shown| self.most * shown.share);
        shown.is_some()
    }

    /// Returns how far the view turns up now.
    pub(super) fn turn(&mut self) -> f64 {
        std::mem::take(&mut self.turn)
    }
}

#[cfg(test)]
mod tests;
