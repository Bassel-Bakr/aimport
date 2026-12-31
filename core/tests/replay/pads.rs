//! Bots of an Aimbeast map that launch pads send at the player from where they appear (docs/porting-followup.md, C-044).

use std::collections::BTreeSet;

use super::aimbeast::{Records, Transform};
use super::growth::is_in_time;
use super::space::{Turn, Vector, dot, length, sub, times};
use super::world::{Dash, Place};
use aimbeast::file::format::{Tag, TagValue};

/// The corners of the box of a launch pad that notices bodies, before its scale (`LaunchPad`).
const BOX: [Vector; 2] = [[-48.0, -48.0, 3.4], [48.0, 48.0, 16.6]];

/// A launch pad: where it is, and the speed that it gives.
struct Pad {
    /// Where it is.
    at: Transform,
    /// The speed (`LaunchPad` 1963 to 2147): up, turned by its direction and then like the pad, times its height.
    speed: Vector,
}

impl Pad {
    /// Reads one from its fields.
    fn read(tags: &[Tag]) -> Option<Self> {
        let field = |start: &str| {
            let mut tags = tags.iter();
            tags.find(|tag| tag.name.to_string().starts_with(start))
                .map(|tag| &tag.value)
        };
        let Some(TagValue::Transform(place)) = field("Transform") else {
            return None;
        };
        let number = |start: &str| match field(start) {
            Some(TagValue::Float(number)) => f64::from(*number),
            _ => 0.0,
        };
        let at = Transform::read(place);
        let turn = Turn::rotator(["DirectionX", "DirectionY", "DirectionZ"].map(number));
        let up = at.turn.apply(turn.apply([0.0, 0.0, 1.0]));
        Some(Self {
            speed: times(up, number("MinHeight")),
            at,
        })
    }

    /// Tells whether a ball touches it.
    fn is_touched(&self, middle: Vector, radius: f64) -> bool {
        let own = self.at.turn.undo(sub(middle, self.at.place));
        let gap = [0, 1, 2].map(|axis| {
            let [low, high] = BOX.map(|corner| corner[axis] * self.at.scale[axis]);
            own[axis] - own[axis].clamp(low, high)
        });
        length(gap) <= radius
    }
}

/// All launch pads of a map.
pub(super) struct Pads(Vec<Pad>);

impl Pads {
    /// Reads those of a map.
    pub(super) fn read(map: &Records) -> Self {
        let elements = map.elements("JumpPads").iter();
        Self(elements.filter_map(|tags| Pad::read(tags)).collect())
    }

    /// Returns how many there are.
    pub(super) fn count(&self) -> usize {
        self.0.len()
    }

    /// Returns how a body flies past the player that lives for a time, and the pads for that. At each of its places, the ball around its middle has to touch one, and nothing in its whole reach another one.
    pub(super) fn throw(
        &self,
        places: &[Place],
        [radius, reach]: [f64; 2],
        player: Vector,
        life: f64,
    ) -> Option<(Thrown, BTreeSet<usize>)> {
        let mut used = BTreeSet::new();
        let mut thrown: Option<Thrown> = None;
        for place in places {
            let pads = self.0.iter().enumerate();
            let mut near = pads.filter(|(_, pad)| pad.is_touched(place.middle, reach));
            let (Some((index, pad)), None) = (near.next(), near.next()) else {
                return None;
            };
            if !pad.is_touched(place.middle, radius) {
                return None;
            }
            used.insert(index);
            let miss = miss(sub(player, place.middle), pad.speed);
            let speed = length(pad.speed);
            let before = thrown.unwrap_or(Thrown {
                slowest: speed,
                fastest: speed,
                miss,
                life,
            });
            thrown = Some(Thrown {
                slowest: before.slowest.min(speed),
                fastest: before.fastest.max(speed),
                miss: before.miss.max(miss),
                life,
            });
        }
        thrown.map(|thrown| (thrown, used))
    }
}

/// Returns how close a body with a speed gets to a place that is somewhere from it.
fn miss(way: Vector, speed: Vector) -> f64 {
    let time = (dot(way, speed) / dot(speed, speed)).max(0.0);
    length(sub(way, times(speed, time)))
}

/// How a bot flies that launch pads send at the player.
#[derive(Debug, Clone, Copy)]
pub struct Thrown {
    /// Its lowest speed from any of its places.
    slowest: f64,
    /// Its highest one.
    fastest: f64,
    /// How far its middle passes that of the player at most.
    miss: f64,
    /// How long it lives.
    life: f64,
}

impl Thrown {
    /// Tells whether the bot touches the player, and gets there from the first of two distances to the second one in its life, like one with a dash. It may be slower than that and use the time before the first try for its way too.
    pub fn is_like(&self, dash: &Dash, ends: [f64; 2]) -> bool {
        let speeds = [dash.way / dash.time, self.slowest, self.fastest];
        let [_, contact] = ends;
        self.miss <= contact
            && speeds
                .iter()
                .all(|speed| is_in_time(self.life, *speed, ends))
    }
}
