//! Builds the launch pads, the teleporters and the deadly blocks of a new map.

use crate::AIMBEAST;
use crate::common::blocks::{Block, Kind};
use crate::common::pads::TrackPad;
use crate::common::places::structs;
use crate::common::portals::{PORTAL, Portal, way_out};
use crate::file::parts::NamedValue;
use crate::zone::doors::{self, Exit, Gate};
use crate::zone::movers::Shuttle;
use crate::zone::things::{Leading, PAD, PAD_SIZE, PADS, PORTALS, Pad, portal};
use crate::zone::trapdoors::{self, CONTAINERS, Shaft, vanishing};
use crate::zone::users::{Users, Visitor};
use contracts::scenario::map::{Effect, Harm, Map, Zone};
use contracts::scenario::profiles::Character;
use geometry::space::Point;
use simulation::zones::{Fate, Thrown};

/// A box that kills the player.
const DEADLY: Kind = Kind::corner("Kill_Block", 100.0);

/// A box that ends the run.
const LAST: Kind = Kind::corner("End_Game_Block", 100.0);

/// Reason for blocks that end the run.
const SHOWN: &str = "what ends the run is visible in Aimbeast";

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
    /// Blocks that end the run.
    pub last: Vec<Block>,
    /// The launch pads.
    pads: Vec<Pad>,
    /// The ways into teleporters with their ways out.
    portals: Vec<[Block; 2]>,
    /// The teleporters in which bots appear, and those that lead a player along a way.
    rooms: Vec<Portal>,
    /// The trapdoors, each with the kills after which it vanishes.
    trapdoors: Vec<(Block, i32)>,
    /// The blocks that end the run and go back and forth.
    shuttles: Vec<Shuttle>,
    /// The doors that open after some kills.
    gates: Vec<Gate>,
    /// The ways out that do.
    exits: Vec<Exit>,
}

/// Tells whether a zone ends the run, because it takes away more health at once than anybody may lose in it.
pub(crate) fn ends_run(zone: &Zone, limit: Option<f64>) -> bool {
    limit.is_some_and(|limit| matches!(zone.effect, Effect::Hurt(harm) if harm.damage > limit))
}

/// Tells whether a zone takes the only life of the player, which ends the run.
fn takes_last_life(zone: &Zone, lives: Option<f64>) -> bool {
    let kills = |harm: &Harm| harm.damage.is_infinite() && !harm.spares_player;
    lives.is_some_and(|lives| lives <= 1.0)
        && matches!(&zone.effect, Effect::Hurt(harm) if kills(harm))
}

/// Returns a zone whose upper side goes through the middle of everybody whom a teleporter leads into it, because a block only notices who touches one of its sides. So it does as soon as they arrive.
fn through(mut zone: Zone, arrivals: &[Point]) -> Zone {
    let [.., up] = zone.rotation.axes();
    for place in arrivals {
        let way = zone.rotation.inverse().apply(*place - zone.position);
        let mut sides = way.axes().into_iter().zip(zone.size.axes());
        let is_inside = sides.all(|(way, size)| way.abs() < size / 2.0);
        if is_inside {
            let height = way.z + zone.size.z / 2.0;
            zone.position = zone.position - up * ((zone.size.z - height) / 2.0);
            zone.size.z = height;
        }
    }
    zone
}

/// Builds everything for the bots and the player that get into the zones of a map, if nobody may lose more health than a limit in a run and the player has so many lives. Launch pads throw the player to each side with up to some speed besides.
pub(crate) fn build(
    (map, limit, lives): (&Map, Option<f64>, Option<f64>),
    bots: &[(&Character, &Fate)],
    (player, spread): (Option<&Visitor>, f64),
    reasons: &mut Vec<&'static str>,
) -> Things {
    let mut things = Things::default();
    let throwing = map.zones.iter();
    let throwing = throwing.filter(|zone| matches!(zone.effect, Effect::Throw(_)));
    let most = AIMBEAST.zone_write.most_pads / throwing.count().max(1) as f64;
    let users_of = |index: usize| {
        let bots = bots.iter().copied();
        let bots = bots.filter(|(_, fate)| fate.touched.contains_key(&index));
        let users = Users {
            index,
            bots: bots.collect(),
            player: player.filter(|it| it.walks || it.fate.touched.contains_key(&index)),
        };
        (!users.bots.is_empty() || users.player.is_some()).then_some(users)
    };
    let passages = map.zones.iter().enumerate();
    let arrivals = passages.filter_map(|(index, zone)| match &zone.effect {
        Effect::Move(passage) => Some(users_of(index)?.exit(passage)),
        _ => None,
    });
    let arrivals: Vec<_> = arrivals.collect();
    for (index, zone) in map.zones.iter().enumerate() {
        let Some(users) = users_of(index) else {
            continue;
        };
        let is_last = users.bots.is_empty() && takes_last_life(zone, lives);
        if ends_run(zone, limit) || is_last {
            let zone = through(users.fitted(zone), &arrivals);
            things
                .last
                .push(LAST.fill(zone.position, zone.rotation, zone.size));
            reasons.push(SHOWN);
        } else {
            reasons.extend(things.add(zone, &users, (most, spread)));
        }
    }
    reasons.dedup();
    let shuttles = map.movers.iter().flat_map(|it| Shuttle::all(it, &LAST));
    things.shuttles = shuttles.collect();
    let shut = map.doors.iter().filter(|door| door.kills > 0);
    things.gates = shut.map(doors::door).collect();
    let rise = AIMBEAST.common_bodies.half_player;
    things.exits = map.ways.iter().map(|way| doors::exit(way, rise)).collect();
    things
}

impl Things {
    /// Adds what does the same as a zone with at most some launch pads, which throw the player to each side with up to some speed besides, and returns what differs.
    fn add(&mut self, zone: &Zone, users: &Users, (most, spread): (f64, f64)) -> Vec<&'static str> {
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
                let is_deadly = harm.damage >= player.character.health.max(f64::MIN_POSITIVE);
                if is_deadly && !player.character.invincible || harm.damage.is_infinite() {
                    self.deadly.push(DEADLY.fill(position, rotation, size));
                    reasons.push(VISIBLE);
                } else if !player.character.invincible {
                    reasons.push(UNHURT);
                }
                return reasons;
            }
            Effect::Pad(_) | Effect::Gate(_) => return reasons,
            Effect::Move(passage) if passage.delay > AIMBEAST.zone_write.short => {
                return vec![DELAYED];
            }
            Effect::Move(passage) => {
                let into = PORTAL.fill(position, rotation, size);
                let out = way_out(users.exit(&passage), passage.rotation.upright());
                if !self.portals.contains(&[into, out]) {
                    self.portals.push([into, out]);
                }
            }
            Effect::Throw(_) | Effect::Launch(_) => {
                let throws = users.throws(&zone);
                let spread = users.player.map_or(0.0, |_| spread);
                let pads = users.pads(&zone, &throws, (most, spread));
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
                range: 0.0,
                spreads: [0.0; 2],
                is_straight: false,
            }
        });
        self.pads.extend(pads);
    }

    /// Adds launch pads that move the player instead of bots.
    pub fn add_pads(&mut self, pads: &[Pad]) {
        self.pads.extend_from_slice(pads);
    }

    /// Adds teleporters that belong together, which count from the first one of them.
    pub fn add_rooms(&mut self, rooms: &[Portal]) {
        let before = self.rooms.len();
        self.rooms.extend(rooms.iter().map(|room| Portal {
            outs: room.outs.iter().map(|out| before + out).collect(),
            ..room.clone()
        }));
    }

    /// Adds a trapdoor and the teleporter below it, which leads the player to where another zone of the map does.
    pub fn add_trapdoor(&mut self, shaft: &Shaft, map: &Map, player: Option<&Visitor>) {
        let Some(Effect::Move(passage)) = map.zones.get(shaft.above).map(|zone| zone.effect) else {
            return;
        };
        let users = Users {
            index: shaft.above,
            bots: Vec::new(),
            player,
        };
        let hatch = &shaft.hatch;
        let into = PORTAL.fill(hatch.position, hatch.rotation, hatch.size);
        let out = way_out(users.exit(&passage), passage.rotation.upright());
        self.portals.push([into, out]);
        self.trapdoors.push((shaft.slab, shaft.kills));
    }

    /// Moves everything up.
    pub fn raise(&mut self, step: f64) {
        let pads = self.pads.iter_mut().map(|pad| &mut pad.block);
        let rooms = self.rooms.iter_mut().map(|room| &mut room.block);
        let portals = self.portals.iter_mut().flatten().chain(rooms);
        let blocks = self.deadly.iter_mut().chain(&mut self.last);
        let blocks = blocks.chain(self.trapdoors.iter_mut().map(|(block, _)| block));
        let shuttles = self.shuttles.iter_mut().flat_map(Shuttle::blocks);
        let gates = self.gates.iter_mut().map(|gate| &mut gate.block);
        let exits = self.exits.iter_mut();
        let exits = exits.flat_map(|exit| exit.portals.iter_mut().chain([&mut exit.gate.block]));
        let blocks = blocks.chain(shuttles).chain(gates).chain(exits);
        for block in blocks.chain(pads).chain(portals) {
            block.position.z += step;
        }
    }

    /// Says what there is for the report.
    pub fn summary(&self) -> String {
        let counts = [
            (self.pads.len(), "launch pads"),
            (self.portals.len(), "teleporters"),
            (self.rooms.len(), "hidden teleporters"),
            (self.deadly.len(), "blocks that kill the player"),
            (self.last.len(), "blocks that end the run"),
            (self.trapdoors.len(), "trapdoors that vanish at a kill"),
            (self.shuttles.len(), "moving blocks that end the run"),
            (self.gates.len(), "doors that open after some kills"),
            (self.exits.len(), "teleporters that open after some kills"),
        ];
        let counts = counts.iter().filter(|(count, _)| *count > 0);
        counts
            .map(|(count, name)| format!(", {count} {name}"))
            .collect()
    }

    /// Returns the lists of launch pads, teleporters and containers.
    pub fn records(&self) -> [NamedValue; 3] {
        let pads = self.pads.iter().map(Pad::fields).collect();
        let portals = self.portals.iter().zip(0..);
        let portals = portals.flat_map(|([into, out], index)| {
            let id = 2 * index + 1;
            let leading = Leading {
                stops: true,
                is_random: false,
                is_seen: false,
            };
            [
                portal(into, id, &[id + 1], leading),
                portal(out, id + 1, &[], leading),
            ]
        });
        let first = 2 * self.portals.len() + 1;
        let number = |index: usize| (first + index) as i32;
        let rooms = self.rooms.iter().enumerate().map(|(index, room)| {
            let outs: Vec<_> = room.outs.iter().map(|out| number(*out)).collect();
            portal(
                &room.block,
                number(index),
                &outs,
                Leading {
                    stops: false,
                    is_random: room.is_random,
                    is_seen: false,
                },
            )
        });
        let trapdoors = self.trapdoors.iter();
        let trapdoors = trapdoors.map(|(block, kills)| vanishing(block, *kills));
        let shuttles = self.shuttles.iter().map(Shuttle::fields);
        let gates = self
            .gates
            .iter()
            .chain(self.exits.iter().map(|exit| &exit.gate));
        let gates = gates.filter(|gate| gate.kills > 0);
        let gates = gates.map(|gate| match gate.is_seen {
            true => trapdoors::door(&gate.block, gate.kills),
            false => vanishing(&gate.block, gate.kills),
        });
        let after = first + self.rooms.len();
        let exits = self.exits.iter().enumerate().flat_map(|(index, exit)| {
            let id = (after + 2 * index) as i32;
            let leading = |is_seen| Leading {
                stops: true,
                is_random: false,
                is_seen,
            };
            let [into, out] = &exit.portals;
            [
                portal(into, id, &[id + 1], leading(true)),
                portal(out, id + 1, &[], leading(false)),
            ]
        });
        [
            structs(&PADS, pads),
            structs(&PORTALS, portals.chain(rooms).chain(exits).collect()),
            structs(
                &CONTAINERS,
                trapdoors.chain(shuttles).chain(gates).collect(),
            ),
        ]
    }
}
