//! Writes how a bot turns around at walls, and says what is different.

use crate::AIMBEAST;
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number};
use crate::wall::looking::{ENDS, SHARE, SIDES};

use crate::wall::search::Settings;
use contracts::scenario::profiles::{First, Pattern, Range, Start, Swing, WallTurn};

/// Reason for a bot that looks for walls.
const CLOSE: &str = "it turns around when a wall is close to its side in Aimbeast, not when the wall has stopped it";

/// Reason for a bot that does not.
const BLIND: &str =
    "walls do not turn it around in Aimbeast, because it moves about more like before without that";

/// Reason for a movement profile with which a wall only stops the bot of the source.
const ALSO: &str =
    "it also turns around when a wall is close, like with the other movement profiles of the bot";

/// Reason for a bot with other times.
const REAL_TIMES: &str = "it turns around by itself while it is slow, or at walls, so its times to the left and right are those that it really has then";

/// Reason for a bot that walls throw back in the source.
const STOPPED: &str = "walls only stop it in the air, where they throw it back in the source, so it turns around there";

/// Reason for a bot that others push to the side in the source.
const NOT_PUSHED: &str = "no other bot pushes it to the side in Aimbeast, so how close it gets to walls is chosen so that it moves about like with the pushes";

/// Reason for a bot that gains its speed faster because of that.
const STRONGER: &str = "its control in the air is stronger, so that it leaves walls about as fast as if they threw it back";

/// Reason for a bot that is faster because of that.
const FASTER: &str = "it is faster, because those pushes often give it a higher speed than its own one in the source";

/// Returns the record with which a bot turns around as soon as something is in its range. With any other share, it waits for 0.05 s first (`AB_M_BOT.txt` L2850).
pub(crate) fn at_once() -> NamedValue {
    (SHARE, number(AIMBEAST.wall_write.whole))
}

/// How a bot turns around.
#[derive(Debug, Clone)]
pub(crate) struct Turns {
    /// When the one of the source does that at walls.
    pub walls: Option<WallTurn>,
    /// Whether walls throw that one back.
    pub is_thrown: bool,
    /// Whether other bots push that one to the side.
    pub is_pushed: bool,
    /// Whether an event turns the new bot around when it touches a wall.
    pub touches: bool,
    /// Whether that one soon is on the other side than it begins, for each movement profile.
    pub begins_opposite: Vec<bool>,
    /// The settings for one that does it at the wall.
    pub settings: Settings,
}

impl Turns {
    /// Tells whether the bot looks for walls at its sides, ahead or back.
    pub fn looks(&self) -> bool {
        let gap = self.walls.map_or(0.0, |walls| walls.gap);
        let [range, ahead] = self.settings.ranges;
        gap.max(range).max(ahead) > 0.0
    }

    /// Returns the records of the bot. One that keeps a distance has to look for walls for that, but
    /// maybe finds none at its sides. One that flies up and down has to look for floors and ceilings,
    /// because nothing else stops it there (docs/porting-followup.md, C-076).
    pub fn records(&self, has_to_look: bool) -> Vec<NamedValue> {
        let ([range, ahead], share) = match self.walls {
            Some(WallTurn {
                gap, ahead, delay, ..
            }) if gap > 0.0 => {
                let share = if delay.max > 0.0 {
                    AIMBEAST.wall_read.usual_share
                } else {
                    AIMBEAST.wall_write.whole
                };
                let range = gap / share;
                ([range, if ahead { range } else { 0.0 }], share)
            }
            _ => (self.settings.ranges, AIMBEAST.wall_write.whole),
        };
        let looks = has_to_look || range.max(ahead) > 0.0;
        let mut records = vec![("DisableWallDetection?", Value::Bool(!looks))];
        if looks
            && (range, ahead)
                != (
                    AIMBEAST.wall_read.usual_range,
                    AIMBEAST.wall_read.usual_range,
                )
        {
            records.extend(SIDES.map(|key| (key, number(range))));
            records.extend(ENDS.map(|key| (key, number(ahead))));
            records.push((SHARE, number(share)));
        }
        records
    }

    /// Returns what is different for the whole bot because walls do not throw it back, and others do not
    /// push it.
    pub fn losses_of_speed(&self) -> impl Iterator<Item = &'static str> {
        let is_stronger = self.settings.strength > 1.0;
        let found = [
            (self.is_thrown, STOPPED),
            (is_stronger, STRONGER),
            (self.is_pushed, NOT_PUSHED),
            (self.settings.speed > 1.0, FASTER),
        ];
        let found = found.into_iter();
        found.filter_map(|(is_lost, reason)| is_lost.then_some(reason))
    }

    /// Lets the bot turn around only when it touches a wall, and else by its own times. An event does that.
    pub fn touch(&mut self) {
        (self.is_thrown, self.touches) = (false, true);
        self.settings.ranges[0] = 0.0;
        self.settings.sideways = Default::default();
    }

    /// Returns how many times stronger the control of the bot in the air is.
    pub fn strength(&self) -> f64 {
        self.settings.strength
    }

    /// Returns how many times faster the bot is.
    pub fn speed(&self) -> f64 {
        self.settings.speed
    }

    /// Returns the own movement of a movement profile to the sides.
    pub fn sideways(&self, index: usize, pattern: &Pattern) -> Option<Swing> {
        self.settings.sideways[index].or(pattern.sideways)
    }

    /// Returns how long the bot goes to the other side first with a movement profile, if it does.
    pub fn detour(&self, index: usize, pattern: &Pattern) -> Option<Range> {
        let walls = pattern.walls.filter(|_| self.begins_opposite[index]);
        walls.map(|walls| walls.delay)
    }

    /// Returns the first directions of a movement profile that lead the bot to the same side.
    pub fn first(&self, index: usize, first: First) -> First {
        let is_opposite = self.begins_opposite[index];
        let turned = |start: Start| Start {
            half: start.half.opposite(),
            ..start
        };
        First {
            sideways: match first.sideways {
                Some(start) if is_opposite => Some(turned(start)),
                sideways => sideways,
            },
            ..first
        }
    }

    /// Returns what is different for a movement profile.
    pub fn losses(&self, index: usize, pattern: &Pattern) -> Vec<&'static str> {
        let is_early = self.walls.is_some_and(|walls| walls.gap > 0.0);
        let looks = is_early || self.touches || self.settings.ranges[0] > 0.0;
        let at_walls = match pattern.walls {
            None => looks.then_some(ALSO),
            Some(walls) if walls.gap > 0.0 || self.touches => None,
            Some(_) => Some(if looks { CLOSE } else { BLIND }),
        };
        let times = self.settings.sideways[index].map(|_| REAL_TIMES);
        at_walls.into_iter().chain(times).collect()
    }
}
