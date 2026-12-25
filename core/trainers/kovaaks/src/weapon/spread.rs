//! Reads how the angle of a spread changes with each shot (docs/porting-followup.md, C-003).

#[cfg(test)]
mod tests;

use support::settings::parse_signed;

/// Time in seconds of one frame in the game. Players decide about it, and many who train to aim have
/// a screen for 240 frames in a second.
pub(crate) const PLAYED_FRAME: f64 = 1.0 / 240.0;

/// How the angle of a spread changes, in degrees (docs/porting-followup.md, C-003).
#[derive(Default, Clone, Copy)]
pub(crate) struct Growth {
    /// What each shot adds, after it has used the angle.
    per_shot: f64,
    /// What each second takes away.
    recovery: f64,
    /// Smallest angle. A negative one counts as 0.
    min: f64,
    /// Largest angle. If it is not above 0, the angle is always the smallest one.
    max: f64,
}

impl Growth {
    /// Reads the four numbers. There is no spread if one is missing or not usable.
    pub(crate) fn read(spread: &str) -> Self {
        let numbers = spread.split(',').take(4).map(parse_signed);
        match numbers.collect::<Option<Vec<_>>>().as_deref() {
            Some(&[per_shot, recovery, min, max]) => Self {
                per_shot,
                recovery,
                min,
                max,
            },
            _ => Self::default(),
        }
    }

    /// Returns the spread of a player who moves, which is that of one who stands if its own largest angle
    /// is below 0.
    pub(crate) fn or_standing(self, standing: Self) -> Self {
        if self.max < 0.0 { standing } else { self }
    }

    /// Returns the angle of the first shot.
    pub(crate) fn first(&self) -> f64 {
        self.min.max(0.0)
    }

    /// Returns the angle after many shots with this time between them. The first frame after a shot
    /// is cut off at the largest angle, so the recovery does not count in it.
    pub(crate) fn last(&self, pause: f64, frame: f64) -> f64 {
        let lost = self.recovery * (pause - frame).max(0.0);
        if self.max > 0.0 && self.per_shot > self.recovery * pause {
            (self.max - lost).min(self.max).max(self.first())
        } else {
            self.first()
        }
    }
}
