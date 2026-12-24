//! Reads when a bot turns around at walls.

use crate::file::files::Profile;
use crate::wall::looking::DELAY;
use crate::wall::looking::ENDS;
use crate::wall::looking::SHARE;
use crate::wall::looking::SIDES;
use contracts::model::profiles::Range;
use contracts::model::profiles::WallTurn;

/// The ranges of a bot that says nothing about them.
pub(crate) const USUAL_RANGE: f64 = 300.0;

/// Its share.
pub(crate) const USUAL_SHARE: f64 = 0.2;

/// Reason for bots that look for walls.
pub(crate) const WALLS: &str = "it turns around shortly before a wall in Aimbeast, not at the wall";

/// Returns how close a wall has to be until a bot turns away from it: at its sides, and ahead and back.
pub(crate) fn ranges(bot: &Profile) -> [f64; 2] {
    let get = |key: &str, usual: f64| bot.value(key).map_or(usual, |_| bot.number(key));
    let share = if bot.flag("DisableWallDetection?") {
        0.0
    } else {
        get(SHARE, USUAL_SHARE).min(1.0)
    };
    [SIDES, ENDS].map(|keys| {
        let ranges = keys.map(|key| get(key, USUAL_RANGE));
        ranges[0].max(ranges[1]) * share
    })
}

/// Returns when a bot turns around at walls, if it does.
pub(crate) fn read(bot: &Profile) -> Option<WallTurn> {
    let [sides, ends] = ranges(bot);
    (sides.max(ends) > 0.0).then(|| WallTurn {
        delay: Range::new(DELAY, DELAY),
        speed: None,
        gap: sides.max(ends),
        ahead: ends > 0.0,
    })
}
