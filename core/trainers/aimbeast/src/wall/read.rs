//! Reads when a bot turns around at walls.

use crate::AIMBEAST;
use crate::file::files::Profile;
use crate::wall::looking::{ENDS, SHARE, SIDES};
use contracts::scenario::profiles::{Range, WallTurn};

/// Reason for bots that look for walls.
pub(crate) const WALLS: &str = "it turns around shortly before a wall in Aimbeast, not at the wall";

/// Returns how close a wall has to be until a bot turns away from it: at its sides, and ahead and back.
pub(crate) fn ranges(bot: &Profile) -> [f64; 2] {
    let get = |key: &str, usual: f64| bot.value(key).map_or(usual, |_| bot.number(key));
    let share = if bot.flag("DisableWallDetection?") {
        0.0
    } else {
        get(SHARE, AIMBEAST.wall_read.usual_share).min(1.0)
    };
    [SIDES, ENDS].map(|keys| {
        let ranges = keys.map(|key| get(key, AIMBEAST.wall_read.usual_range));
        ranges[0].max(ranges[1]) * share
    })
}

/// Returns the seconds from the moment in which a wall or an end of its distance is close until a bot turns away from it.
pub(crate) fn delay(bot: &Profile) -> f64 {
    if bot.value(SHARE).is_some() && bot.number(SHARE) == AIMBEAST.wall_write.whole {
        0.0
    } else {
        AIMBEAST.wall_looking.before_turn
    }
}

/// Returns when a bot turns around at walls, if it does.
pub(crate) fn read(bot: &Profile) -> Option<WallTurn> {
    let [sides, ends] = ranges(bot);
    let delay = delay(bot);
    (sides.max(ends) > 0.0).then(|| WallTurn {
        delay: Range::new(delay, delay),
        speed: None,
        gap: sides.max(ends),
        ahead: ends > 0.0,
    })
}
