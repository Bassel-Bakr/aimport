//! Builds what does something to characters in a new map: launch pads, teleporters, and blocks that kill
//! the player.
//!
//! Nothing in the game hurts bots or only hurts the player, and no teleporter waits. A launch pad gives
//! everybody the same speed, so that is the mean speed that the characters got in the source. Where these
//! differ, several launch pads share the place. Zones that nobody gets into are left out.
//!
//! The player is as big as every other one in Aimbeast. So a zone that only the player gets into moves
//! until the new body touches it at the same moment as the old one.

use crate::body::write::PLAYER_RADIUS;
use crate::common::blocks::Block;
use crate::common::blocks::Kind;
use crate::file::format::Tag;
use crate::file::format::TagValue;
use crate::file::parts::NamedValue;
use crate::map::write::PADS;
use crate::map::write::PORTALS;
use crate::map::write::field;
use crate::map::write::structs;
use crate::map::write::transform;
use crate::path::write::TrackPad;
use crate::spawn::write::HALF_PLAYER;
use contracts::model::map::Effect;
use contracts::model::map::Map;
use contracts::model::map::Passage;
use contracts::model::map::Zone;
use contracts::model::map::reach;
use contracts::model::profiles::Character;
use geometry::space::Point;
use simulation::zones::Fate;
use simulation::zones::Thrown;

/// The box of a launch pad that characters touch.
pub(crate) const PAD: Kind = Kind::new("LaunchPad", [-48.0, -48.0, 3.4], [48.0, 48.0, 16.6]);

/// Size of the box of a launch pad at scale 1.
const PAD_SIZE: Point = Point::new(96.0, 96.0, 13.2);

/// Height of the middle of the box of a launch pad above its place, at scale 1.
const PAD_MIDDLE: f64 = 10.0;

/// The box of a teleporter that characters touch.
pub(crate) const PORTAL: Kind = Kind::new("Teleporter", [-7.5, -50.0, 0.0], [7.5, 50.0, 200.0]);

/// A box that kills the player.
const DEADLY: Kind = Kind::corner("Kill_Block", 100.0);

/// Fields of a launch pad: its place, whether everybody sees it, its lowest and highest speed, the ends of
/// two random angles, and the roll, pitch and yaw that turn its direction.
pub(crate) const PAD_FIELDS: [&str; 11] = [
    "Transform_2_838FEC674885AD481EF67B97882E9264",
    "ShowinGame?_5_1E1F38194B7E264B843CEBAFC53C12F6",
    "MinHeight_8_57EF6FCC471720C46A6AD5966C553CBC",
    "MaxHeight_10_DF79E01744D1CB3544A8F0BC0B3E8BBE",
    "MinAngleX_12_BA7EC7DE41A39D764FF647AA168E6D5C",
    "MaxAngleX_14_F2F176A848A5E25766001BAF23DA8AE2",
    "MinAngleY_16_8F58FBDB44FE869629132EB2E6967E0D",
    "MaxAngleY_18_3042FA36495CD7864E821ABCD0654EE1",
    "DirectionX_20_AAC3136F4D232D1CC991B1A44535EE29",
    "DirectionY_22_4C26269C45CC53876BF5EC8E162F9C5A",
    "DirectionZ_24_CA3C664B4563D457F6C840B718BBD81C",
];

/// Fields of a teleporter: its place, whether everybody sees it, whether it stops whoever gets out, whether
/// it takes a random way out, whether whoever gets out looks ahead, its number, the numbers of the
/// ways out, and how often it takes each of them.
pub(crate) const PORTAL_FIELDS: [&str; 8] = [
    "Transform_41_EA3AD2F14D8AFBF66B3664B69AAE6BF8",
    "ShowInGame_22_AC115820445E2329647E11A272F8D8CF",
    "ResetVelocity_24_A44393394D41DB6073DB688997FDDA24",
    "RandomizeOutIds_26_75E7E1704AEA0063732C8988B6AE57BD",
    "ResetRotation_43_C1E7CBCF4796FF810993B9A871B5A30B",
    "ID_29_35E044484BDD8813063BB0BE3A80E944",
    "OutIDs_35_FFF1EA614422E69651C6E59F1ACBE2E2",
    "OutWeights_38_0E51E19D4488CABBDEEC5D9D4E254B56",
];

/// Scale of a teleporter that is only a way out.
const OUT_SCALE: f64 = 0.01;

/// Where the arrow of a teleporter is, seen from its place. It moves with the size of the teleporter.
pub(crate) const SOCKET: Point = Point::new(10.0, 0.0, 100.0);

/// Where the middle of a character gets out of a teleporter, seen from its arrow.
pub(crate) const EXIT: Point = Point::new(40.0, 0.0, -30.0);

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

/// Returns the fields of a launch pad, with its speed and the roll, pitch and yaw of its direction.
fn pad(block: &Block, speed: f64, [roll, pitch, yaw]: [f64; 3]) -> Vec<Tag> {
    let number = |value: f64| TagValue::Float(value as f32);
    let values = [
        TagValue::Transform(transform(block)),
        TagValue::Bool(false),
        number(speed),
        number(speed),
        number(0.0),
        number(0.0),
        number(0.0),
        number(0.0),
        number(roll),
        number(pitch),
        number(yaw),
    ];
    tags(PAD_FIELDS, values)
}

/// Returns the fields of a teleporter with a number, which leads to the one with another number.
/// Whoever gets out looks ahead and stands nearly still.
fn portal(block: &Block, id: i32, to: Option<i32>) -> Vec<Tag> {
    let count = to.iter().len() as u32;
    let list = |kind: &str, value: Option<[u8; 4]>| {
        let mut header = (kind.len() as u32 + 1).to_le_bytes().to_vec();
        header.extend(kind.bytes().chain([0]));
        let mut body = count.to_le_bytes().to_vec();
        body.extend(value.into_iter().flatten());
        TagValue::Opaque {
            type_name: "ArrayProperty".into(),
            type_header: header,
            body,
        }
    };
    let values = [
        TagValue::Transform(transform(block)),
        TagValue::Bool(false),
        TagValue::Bool(true),
        TagValue::Bool(false),
        TagValue::Bool(true),
        TagValue::Int(id),
        list("IntProperty", to.map(i32::to_le_bytes)),
        list("FloatProperty", to.map(|_| 1.0_f32.to_le_bytes())),
    ];
    tags(PORTAL_FIELDS, values)
}

/// Gives names to values.
fn tags<const N: usize>(names: [&'static str; N], values: [TagValue; N]) -> Vec<Tag> {
    let named = names.into_iter().zip(values);
    named.map(|(name, value)| field(name, value)).collect()
}

/// Lists of things for tests.
#[cfg(test)]
pub(crate) mod samples {
    use super::*;
    use geometry::space::Rotation;

    /// Returns a list with one launch pad that has this speed and direction.
    pub fn pads(rotation: Rotation, speed: f64, directions: [f64; 3]) -> NamedValue {
        let size = Point::new(1.0, 1.0, 1.0);
        let block = PAD.fill(Point::default(), rotation, size);
        structs(&PADS, vec![pad(&block, speed, directions)])
    }

    /// Returns a list with two teleporters. The first one leads to the second one, which has this place,
    /// turn and scale.
    pub fn portals(position: Point, rotation: Rotation, scale: f64) -> NamedValue {
        let size = Point::new(1.0, 1.0, 1.0);
        let into = PORTAL.fill(Point::new(5000.0, 0.0, 0.0), Rotation::default(), size);
        let out = Block {
            position,
            rotation,
            scale: size * scale,
            ..into
        };
        structs(
            &PORTALS,
            vec![portal(&into, 1, Some(2)), portal(&out, 2, None)],
        )
    }
}
