//! Builds the launch pads, the teleporters and the deadly blocks of a new map.

use crate::AIMBEAST;
use crate::common::blocks::{Block, Kind};
use crate::common::pads::TrackPad;
use crate::common::places::structs;
use crate::file::parts::NamedValue;
use crate::zone::things::{EXIT, PAD, PAD_SIZE, PADS, PORTAL, PORTALS, Pad, SOCKET, portal};
use crate::zone::users::{Users, Visitor};
use contracts::scenario::map::{Effect, Map, Zone};
use contracts::scenario::profiles::Character;
use geometry::space::Point;
use simulation::zones::{Fate, Thrown};

/// A box that kills the player.
const DEADLY: Kind = Kind::corner("Kill_Block", 100.0);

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
    let most = AIMBEAST.zone_write.most_pads / throwing.count().max(1) as f64;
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
            Effect::Move(passage) if passage.delay > AIMBEAST.zone_write.short => {
                return vec![DELAYED];
            }
            Effect::Move(passage) => {
                let into = PORTAL.fill(position, rotation, size);
                let turn = passage.rotation.upright();
                let out = Block {
                    kind: into.kind,
                    position: users.exit(&passage)
                        - turn.apply(SOCKET * AIMBEAST.zone_write.out_scale + EXIT),
                    rotation: turn,
                    scale: Point::new(
                        AIMBEAST.zone_write.out_scale,
                        AIMBEAST.zone_write.out_scale,
                        AIMBEAST.zone_write.out_scale,
                    ),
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
                    speeds.fold(f64::INFINITY, f64::min)
                        > AIMBEAST.zone_users.same * thrown.speed.length()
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
            let middle = gate.rotation.apply(Point::new(
                0.0,
                0.0,
                AIMBEAST.zone_things.pad_middle * scale.z,
            ));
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
