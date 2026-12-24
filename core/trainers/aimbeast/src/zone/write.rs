//! Builds what does something to characters in a new map: launch pads, teleporters, and blocks that kill
//! the player.
//!
//! Nothing in the game hurts bots or only hurts the player, and no teleporter waits. A launch pad gives
//! everybody the same speed, so that is the mean speed that the characters got in the source. Where these
//! differ, several launch pads share the place. Zones that nobody gets into are left out.
//!
//! The player is as big as every other one in Aimbeast. So a zone that only the player gets into moves
//! until the new body touches it at the same moment as the old one.

#[cfg(test)]
pub(crate) mod samples;

use crate::common::blocks::Block;
use crate::common::blocks::Kind;
use crate::common::bodies::HALF_PLAYER;
use crate::common::bodies::PLAYER_RADIUS;
use crate::common::pads::TrackPad;
use crate::common::places::structs;
use crate::file::format::Tag;
use crate::file::parts::NamedValue;
use crate::zone::things::EXIT;
use crate::zone::things::PAD;
use crate::zone::things::PAD_MIDDLE;
use crate::zone::things::PAD_SIZE;
use crate::zone::things::PADS;
use crate::zone::things::PORTAL;
use crate::zone::things::PORTALS;
use crate::zone::things::SOCKET;
use crate::zone::things::pad;
use crate::zone::things::portal;
use contracts::model::map::Effect;
use contracts::model::map::Map;
use contracts::model::map::Passage;
use contracts::model::map::Zone;
use contracts::model::map::reach;
use contracts::model::profiles::Character;
use geometry::space::Point;
use simulation::zones::Fate;
use simulation::zones::Thrown;

/// A box that kills the player.
const DEADLY: Kind = Kind::corner("Kill_Block", 100.0);

/// Scale of a teleporter that is only a way out.
const OUT_SCALE: f64 = 0.01;

/// Longest delay in seconds of a teleporter that nobody notices.
const SHORT: f64 = 0.1;

/// Share of a speed by which those of different characters may differ from it.
const SAME: f64 = 0.1;

/// Most launch pads that stand for others of the source.
const MOST_PADS: f64 = 96.0;

/// How fast the parts of a zone grow until there are not too many.
const GROWTH: f64 = 1.05;

/// Share of the radius of a body by which the parts of a zone end before their neighbours begin. Then a
/// body always touches one of them, and seldom another one.
const APART: f64 = 0.7;

/// Reason for blocks that kill the player.
const VISIBLE: &str = "what kills the player is visible in Aimbeast";

/// Reason for zones that only take away health of the player.
const UNHURT: &str = "some zones take away health of the player, which nothing in Aimbeast does";

/// Reason for teleporters with a delay.
const DELAYED: &str = "teleporters that wait before they move somebody are left out";

/// Reason for launch pads that would give characters different speeds.
const SPEEDS: &str =
    "a launch pad gives everybody the same speed in Aimbeast, so it is the mean one";

/// Reason for several launch pads instead of one.
const SHARED: &str =
    "a launch pad cannot throw to a point in Aimbeast, so smaller ones share the place";

/// Reason for zones that the player and bots get into.
const FOR_BOTS: &str = "bots and the player share zones, which fit the bodies of the bots";

/// The player of the source with what zones do to it.
pub(crate) struct Visitor<'a> {
    /// The character of the source.
    pub character: &'a Character,
    /// What happens to it if nobody touches a key.
    pub fate: &'a Fate,
    /// Whether the player can walk.
    pub walks: bool,
    /// How far the middle of the new body is above that of the old one.
    pub rise: f64,
}

impl Visitor<'_> {
    /// Moves a zone so that the new body touches it from a side when the old one does.
    fn fitted(&self, zone: &Zone, side: Point) -> Zone {
        let body = &self.character.hitbox;
        let wider =
            reach(side, PLAYER_RADIUS, HALF_PLAYER) - reach(side, body.radius, body.height / 2.0);
        Zone {
            position: zone.position + side * wider + Point::new(0.0, 0.0, self.rise),
            ..zone.clone()
        }
    }
}

/// A launch pad.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pad {
    /// Where it is.
    block: Block,
    /// The speed that it gives.
    speed: Point,
}

/// What a new map has for the zones of the source.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Things {
    /// Blocks that kill the player.
    pub deadly: Vec<Block>,
    /// The launch pads.
    pads: Vec<Pad>,
    /// The ways into teleporters with their ways out.
    portals: Vec<[Block; 2]>,
}

/// Builds everything for the bots and the player that get into the zones of a map.
pub(crate) fn build(
    map: &Map,
    bots: &[(&Character, &Fate)],
    player: Option<&Visitor>,
    reasons: &mut Vec<&'static str>,
) -> Things {
    let mut things = Things::default();
    let throwing = map.zones.iter();
    let throwing = throwing.filter(|zone| matches!(zone.effect, Effect::Throw(_)));
    let most = MOST_PADS / throwing.count().max(1) as f64;
    for (index, zone) in map.zones.iter().enumerate() {
        let bots = bots.iter().copied();
        let users = Users {
            index,
            bots: bots
                .filter(|(_, fate)| fate.touched.contains_key(&index))
                .collect(),
            player: player.filter(|it| it.walks || it.fate.touched.contains_key(&index)),
        };
        if !users.bots.is_empty() || users.player.is_some() {
            reasons.extend(things.add(zone, &users, most));
        }
    }
    reasons.dedup();
    things
}

/// The characters that get into a zone.
struct Users<'a> {
    /// Number of the zone.
    index: usize,
    /// The bots with what happens to them.
    bots: Vec<(&'a Character, &'a Fate)>,
    /// The player.
    player: Option<&'a Visitor<'a>>,
}

impl Users<'_> {
    /// Returns the zone as the new player needs it if no bot gets into it. One that the player only gets
    /// into after a walk stays where it is, because the floor does, too.
    fn fitted(&self, zone: &Zone) -> Zone {
        let side = self
            .player
            .and_then(|it| Some((it, *it.fate.touched.get(&self.index)?)));
        match side {
            Some((player, side)) if self.bots.is_empty() => player.fitted(zone, side),
            _ => zone.clone(),
        }
    }

    /// Returns each time that the zone threw one of them. If it never did, it throws a player who stands
    /// in it.
    fn throws(&self, zone: &Zone) -> Vec<Thrown> {
        let fates = self.bots.iter().map(|(_, fate)| *fate);
        let fates = fates.chain(self.player.map(|it| it.fate));
        let throws = fates.flat_map(|fate| &fate.throws);
        let throws = throws.filter(|thrown| thrown.zone == self.index);
        let throws: Vec<_> = throws.copied().collect();
        match self.player {
            Some(player) if throws.is_empty() => {
                let half = player.character.hitbox.height / 2.0;
                let place = zone.position + Point::new(0.0, 0.0, half - zone.height() / 2.0);
                let speed = zone.effect.speed(place, player.character.movement.gravity);
                let thrown = speed.map(|speed| Thrown {
                    zone: self.index,
                    place,
                    speed,
                });
                thrown.into_iter().collect()
            }
            _ => throws,
        }
    }

    /// Returns the launch pads that throw like a zone, of which there are at most some. One is enough
    /// if all get about the same speed. Others throw from their middle as the zone does, or from as far
    /// outside as the bodies are that touch it.
    fn pads(&self, zone: &Zone, throws: &[Thrown], most: f64) -> Vec<Pad> {
        let Some(speed) = mean(throws.iter().map(|thrown| thrown.speed)) else {
            return Vec::new();
        };
        let pad = |zone: &Zone, speed: Point| Pad {
            block: PAD.fill(zone.position, zone.rotation, zone.size),
            speed,
        };
        let differs = |thrown: &Thrown| (thrown.speed - speed).length() > SAME * speed.length();
        if !throws.iter().any(differs) {
            return vec![pad(zone, speed)];
        }
        let bodies = self.bots.iter().map(|(bot, _)| *bot);
        let gravity = bodies.clone().chain(self.player.map(|it| it.character));
        let gravity = gravity.map(|body| body.movement.gravity).next();
        let radius = bodies.map(|body| body.hitbox.radius).reduce(f64::min);
        let step = throws.iter().map(|it| it.place - nearest(zone, it.place));
        let step = mean(step).unwrap_or_default();
        let height = mean(throws.iter().map(|thrown| thrown.place))
            .unwrap_or_default()
            .z;
        let parts = divided(zone, radius.unwrap_or(PLAYER_RADIUS), most);
        let parts = parts.iter().map(|part| {
            let place = part.position + step;
            let place = Point::new(place.x, place.y, height);
            let own = zone.effect.speed(place, gravity.unwrap_or_default());
            pad(part, own.unwrap_or(speed))
        });
        parts.collect()
    }

    /// Returns where the middle of the body gets that somebody moves through a passage.
    fn exit(&self, passage: &Passage) -> Point {
        let heights = self.bots.iter().map(|(bot, _)| bot.hitbox.height);
        let height = heights.reduce(f64::max);
        let up = height.map_or_else(
            || {
                self.player.map_or(0.0, |player| {
                    passage.rise * player.character.hitbox.height + player.rise
                })
            },
            |height| passage.rise * height,
        );
        passage.place + Point::new(0.0, 0.0, up)
    }
}

/// Returns the point of a zone that is nearest to a place.
fn nearest(zone: &Zone, place: Point) -> Point {
    let way = place - zone.position;
    let axes = zone.rotation.axes().into_iter().zip(zone.size.axes());
    axes.fold(zone.position, |point, (axis, length)| {
        point + axis * axis.dot(way).clamp(-length / 2.0, length / 2.0)
    })
}

/// Divides a zone, seen from above, into at most so many parts that are as small as possible, but not
/// smaller than bodies with a radius.
fn divided(zone: &Zone, radius: f64, most: f64) -> Vec<Zone> {
    let axes = zone.rotation.axes();
    let sizes = zone.size.axes();
    let counts = |side: f64| {
        let axes = axes.iter().zip(sizes);
        let counts = axes.map(|(axis, size)| axis.x.hypot(axis.y) * size / side);
        counts
            .map(|count| count.floor().max(1.0))
            .collect::<Vec<_>>()
    };
    let mut side = 2.0 * radius.max(1.0);
    while counts(side).iter().product::<f64>() > most {
        side *= GROWTH;
    }
    let mut parts = vec![(zone.position, Vec::new())];
    for ((axis, size), count) in axes.iter().zip(sizes).zip(counts(side)) {
        let spans = spans(size, count as usize, radius * APART);
        let longer = parts.iter().flat_map(|(place, lengths)| {
            spans.iter().map(|[middle, length]| {
                let lengths = lengths.iter().copied().chain([*length]).collect();
                (*place + *axis * *middle, lengths)
            })
        });
        parts = longer.collect();
    }
    let parts = parts.into_iter().map(|(position, lengths)| Zone {
        position,
        size: Point::new(lengths[0], lengths[1], lengths[2]),
        ..zone.clone()
    });
    parts.collect()
}

/// Divides a length around 0 into parts with a gap to each side of where they meet, and returns the
/// middle and the length of each.
fn spans(length: f64, count: usize, gap: f64) -> Vec<[f64; 2]> {
    let step = length / count as f64;
    let spans = (0..count).map(|index| {
        let begin = index as f64 * step + if index > 0 { gap } else { 0.0 };
        let end = (index + 1) as f64 * step - if index + 1 < count { gap } else { 0.0 };
        [(begin + end - length) / 2.0, end - begin]
    });
    spans.collect()
}

impl Things {
    /// Adds what does the same as a zone with at most some launch pads, and returns what differs.
    fn add(&mut self, zone: &Zone, users: &Users, most: f64) -> Vec<&'static str> {
        let zone = users.fitted(zone);
        let Zone {
            position,
            rotation,
            size,
            effect,
        } = zone;
        let mut reasons = Vec::new();
        match effect {
            Effect::Hurt(harm) => {
                let Some(player) = users.player.filter(|_| !harm.spares_player) else {
                    return reasons;
                };
                if harm.damage.is_infinite() {
                    self.deadly.push(DEADLY.fill(position, rotation, size));
                    reasons.push(VISIBLE);
                } else if !player.character.invincible {
                    reasons.push(UNHURT);
                }
                return reasons;
            }
            Effect::Move(passage) if passage.delay > SHORT => return vec![DELAYED],
            Effect::Move(passage) => {
                let into = PORTAL.fill(position, rotation, size);
                let turn = passage.rotation.upright();
                let out = Block {
                    kind: into.kind,
                    position: users.exit(&passage) - turn.apply(SOCKET * OUT_SCALE + EXIT),
                    rotation: turn,
                    scale: Point::new(OUT_SCALE, OUT_SCALE, OUT_SCALE),
                };
                if !self.portals.contains(&[into, out]) {
                    self.portals.push([into, out]);
                }
            }
            Effect::Throw(_) | Effect::Launch(_) => {
                let throws = users.throws(&zone);
                let pads = users.pads(&zone, &throws, most);
                let differs = |thrown: &Thrown| {
                    let pads = pads.iter();
                    let speeds = pads.map(|pad| (pad.speed - thrown.speed).length());
                    speeds.fold(f64::INFINITY, f64::min) > SAME * thrown.speed.length()
                };
                reasons.extend((pads.len() > 1).then_some(SHARED));
                reasons.extend(throws.iter().any(differs).then_some(SPEEDS));
                for pad in pads {
                    if !self.pads.contains(&pad) {
                        self.pads.push(pad);
                    }
                }
            }
        }
        let is_shared = !users.bots.is_empty() && users.player.is_some_and(|it| !it.walks);
        reasons.extend(is_shared.then_some(FOR_BOTS));
        reasons
    }

    /// Adds the launch pads of tracks that bots follow.
    pub fn add_tracks(&mut self, gates: &[TrackPad]) {
        let pads = gates.iter().map(|gate| {
            let scale = Point::new(
                gate.size.x / PAD_SIZE.x,
                gate.size.y / PAD_SIZE.y,
                gate.size.z / PAD_SIZE.z,
            );
            let middle = gate
                .rotation
                .apply(Point::new(0.0, 0.0, PAD_MIDDLE * scale.z));
            Pad {
                block: Block {
                    kind: PAD.name,
                    position: gate.middle - middle,
                    rotation: gate.rotation,
                    scale,
                },
                speed: gate.speed,
            }
        });
        self.pads.extend(pads);
    }

    /// Moves everything up.
    pub fn raise(&mut self, step: f64) {
        let pads = self.pads.iter_mut().map(|pad| &mut pad.block);
        let portals = self.portals.iter_mut().flatten();
        for block in self.deadly.iter_mut().chain(pads).chain(portals) {
            block.position.z += step;
        }
    }

    /// Says what there is for the report.
    pub fn summary(&self) -> String {
        let counts = [
            (self.pads.len(), "launch pads"),
            (self.portals.len(), "teleporters"),
            (self.deadly.len(), "blocks that kill the player"),
        ];
        let counts = counts.iter().filter(|(count, _)| *count > 0);
        counts
            .map(|(count, name)| format!(", {count} {name}"))
            .collect()
    }

    /// Returns the lists of launch pads and teleporters.
    pub fn records(&self) -> [NamedValue; 2] {
        let pads = self.pads.iter().map(Pad::fields).collect();
        let portals = self.portals.iter().zip(0..);
        let portals = portals.flat_map(|([into, out], index)| {
            let id = 2 * index + 1;
            [portal(into, id, Some(id + 1)), portal(out, id + 1, None)]
        });
        [structs(&PADS, pads), structs(&PORTALS, portals.collect())]
    }
}

/// Returns the mean of some points or speeds.
fn mean(points: impl Iterator<Item = Point>) -> Option<Point> {
    let (count, sum) = points.fold((0, Point::default()), |(count, sum), point| {
        (count + 1, sum + point)
    });
    (count > 0).then(|| sum * (1.0 / f64::from(count)))
}

impl Pad {
    /// Returns its fields. The game turns the direction up by a pitch and a yaw, and then like the pad.
    fn fields(&self) -> Vec<Tag> {
        let way = self.block.rotation.inverse().apply(self.speed);
        let level = way.x.hypot(way.y);
        let yaw = way.y.atan2(way.x).to_degrees();
        let pitch = -level.atan2(way.z).to_degrees();
        pad(&self.block, self.speed.length(), [0.0, pitch, yaw])
    }
}
