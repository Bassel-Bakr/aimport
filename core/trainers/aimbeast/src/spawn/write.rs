//! Decides where the player and the bots of a new map appear.
//!
//! A character appears with its middle where its spawn point is, and falls from
//! there if something pulls it down, even if it cannot walk. The player is always
//! 170 cm high.

#[cfg(test)]
pub(crate) mod tests;

use std::collections::BTreeSet;

use crate::body::write as characters;
use crate::body::write::PLAYER_RADIUS;
use crate::common::blocks::Block;
use crate::common::blocks::INVISIBLE;
use crate::common::blocks::build;
use crate::common::blocks::cut;
use crate::map::write::box_solid;
use contracts::model::BotKind;
use contracts::model::map::Area;
use contracts::model::map::Effect;
use contracts::model::map::Map;
use contracts::model::map::Spawn;
use contracts::model::profiles::ClearView;
use contracts::model::profiles::Hitbox;
use contracts::model::profiles::Player;
use contracts::model::profiles::Range;
use geometry::solid::Solid;
use geometry::solid::Surface;
use geometry::space::Point;
use geometry::space::bounds;
use physics::obstacles::Obstacles;
use physics::walking::Body;
use physics::walking::Walls;
use simulation::zones::Fate;

/// Reason for a player who bounces off walls between zones.
const SLOWED: &str =
    "walls do not throw an Aimbeast player back, so zones move the player a bit slower along them";

/// Why a player starts at another place, seen from above.
const ASIDE_OF_WALLS: &str = "the player starts beside a wall that the smaller body was in, because every player is 52 cm wide";

/// Half the height of the player in centimetres.
pub(crate) const HALF_PLAYER: f64 = 85.0;

/// How far the player's eyes are above the middle of the body.
pub(crate) const EYE_HEIGHT: f64 = 75.0;

/// Gap in centimetres between a character and what is above or below.
const GAP: f64 = 2.0;

/// How deep in centimetres a character may be in the ground and is still raised
/// out of it.
const DEEPEST: f64 = 200.0;

/// Room in centimetres to each side of the way on which zones throw the player. The new body is wider, so it
/// turns around a bit elsewhere than the old one.
const ASIDE: f64 = 100.0;

/// Steps in centimetres from a point that can be just inside the side of a wall.
const BESIDE: [[f64; 2]; 5] = [[0.0, 0.0], [0.1, 0.0], [-0.1, 0.0], [0.0, 0.1], [0.0, -0.1]];

/// Most spawn points for bots. The largest known map has 1,887.
const MOST_POINTS: usize = 2000;

/// Most spawn points for bots if each place is a single point, which no grid divides.
const MOST_SINGLE: usize = 5000;

/// Points that an area gets at least if there are not too many then.
const FEWEST: usize = 8;

/// Smallest distance in centimetres between the points that stand for an area.
const CLOSEST: f64 = 25.0;

/// Distance in centimetres between the player and the bots in a map that has no
/// place for them.
const IN_FRONT: f64 = 1000.0;

/// Size of the invisible block below a player.
const GROUND_BLOCK: Point = Point::new(100.0, 100.0, 20.0);

/// Distance in centimetres that a player may fall who cannot walk.
const HIGHEST_FALL: f64 = 5.0;

/// Points in their order along one axis, so that those near each other are close together.
struct Row {
    /// Number of the axis along which they are farthest apart.
    axis: usize,
    /// The points.
    points: Vec<Point>,
}

impl Row {
    /// Sorts some points.
    fn new(mut points: Vec<Point>) -> Self {
        let (low, high) = bounds(&points);
        let lengths = (high - low).axes();
        let axis = (1..3).fold(0, |best, axis| {
            if lengths[axis] > lengths[best] {
                axis
            } else {
                best
            }
        });
        points.sort_by(|a, b| a.axes()[axis].total_cmp(&b.axes()[axis]));
        Self { axis, points }
    }

    /// Tells whether more than a number of them are within a radius around a center.
    fn has_more(&self, number: usize, center: Point, radius: f64) -> bool {
        let reach = radius * (1.0 + 1e-9);
        let step = |point: &Point| point.axes()[self.axis] - center.axes()[self.axis];
        let start = self.points.partition_point(|point| step(point) < -reach);
        let near = self.points[start..].iter();
        let near = near.take_while(|point| step(point) <= reach);
        let mut blocked = near.filter(|point| (**point - center).length() <= radius);
        blocked.nth(number).is_some()
    }
}

/// Where bots appear.
#[derive(Debug, Default)]
pub(crate) struct Points {
    /// The points.
    pub all: Vec<Spawn>,
    /// Number of the bots that use each point.
    pub groups: Vec<i32>,
    /// Half the height of the tallest body that appears at each point.
    pub halves: Vec<f64>,
}

impl Points {
    /// Tells whether there is always a free point in every group, even if all
    /// other bots block as many as they can within a radius.
    pub fn last(&self, bots: i32, radius: f64) -> bool {
        let others = usize::try_from(bots).unwrap_or_default().saturating_sub(1);
        let numbers: BTreeSet<_> = self.groups.iter().copied().collect();
        let lasts = |number| {
            let points = self.all.iter().zip(&self.groups);
            let group = points.filter(|(_, group)| **group == number);
            let group = Row::new(group.map(|(point, _)| point.position).collect());
            let most = (group.points.len() - 1) / others;
            let mut centers = self.all.iter();
            centers.all(|center| !group.has_more(most, center.position, radius))
        };
        others == 0 || numbers.into_iter().all(lasts)
    }

    /// Returns how far what the player sees in a part of the view reaches to each side of a point,
    /// on average for the points within its reach. It is 0 if there are none.
    pub fn seen_radius(&self, view: ClearView, eyes: Point) -> f64 {
        let distances = self
            .all
            .iter()
            .map(|spawn| (spawn.position - eyes).length());
        let seen: Vec<_> = distances.filter(|it| *it <= view.reach).collect();
        if seen.is_empty() {
            return 0.0;
        }
        let distance = seen.iter().sum::<f64>() / seen.len() as f64;
        let is_whole = view.angle >= 90.0;
        distance
            * if is_whole {
                f64::INFINITY
            } else {
                view.angle.to_radians().tan()
            }
    }
}

/// The free heights around a character.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Room {
    /// Top of what is below.
    pub ground: Option<f64>,
    /// Bottom of what is above.
    pub ceiling: Option<f64>,
}

impl Room {
    /// Finds the room for a body whose middle is at a point, with half its height to each side. A
    /// point at the side of a wall is beside it, even if it is a bit inside because of rounding.
    pub fn around(obstacles: &Obstacles, Point { x, y, z }: Point, half: f64) -> Option<Self> {
        let mut steps = BESIDE.iter();
        steps.find_map(|[dx, dy]| Self::find(&obstacles.column(x + dx, y + dy), z, half))
    }

    /// Finds the room between some solids for a body whose middle is at `z`, with
    /// half its height to each side. One that is partly in a solid is on top of
    /// it, but one that is deep inside has no room.
    pub fn find(column: &[Range], z: f64, half: f64) -> Option<Self> {
        let below = column.partition_point(|solid| solid.min <= z);
        let reaches_first = column.first().is_some_and(|solid| solid.min < z + half);
        let below = below.max(usize::from(reaches_first));
        let ground = below.checked_sub(1).map(|index| column[index].max);
        let is_deep = ground.is_some_and(|ground| ground - z > DEEPEST.max(2.0 * half));
        (!is_deep).then(|| Self {
            ground,
            ceiling: column.get(below).map(|solid| solid.min),
        })
    }

    /// Returns the height nearest to `z` for the middle of a body with half its
    /// height to each side, and whether the whole body fits there.
    pub fn fit(self, z: f64, half: f64) -> (f64, bool) {
        let step = half + GAP;
        let lowest = self
            .ground
            .map_or(f64::NEG_INFINITY, |ground| ground + step);
        let highest = self.ceiling.map_or(f64::INFINITY, |ceiling| ceiling - step);
        (z.max(lowest).min(highest), lowest <= highest)
    }
}

/// The space that invisible blocks have to leave free for the player.
#[derive(Debug, Clone)]
pub(crate) struct Hole {
    /// The space.
    space: Solid,
    /// The heights that the body of the source had on its way, if zones throw it about. What is between these
    /// guides the player, so it stays.
    guided: Option<Range>,
}

impl Hole {
    /// Returns what is left of some invisible blocks.
    pub fn cut(&self, blocks: &[Block]) -> Vec<Block> {
        let parts = blocks.iter().flat_map(|block| {
            if self.keeps(&INVISIBLE.solid(block)) {
                vec![*block]
            } else {
                cut(block, &self.space)
            }
        });
        parts.collect()
    }

    /// Tells whether something stays because it guides the player.
    fn keeps(&self, solid: &Solid) -> bool {
        let (low, high) = bounds(&solid.bodies().concat());
        let guides = |heights: Range| low.z < heights.max - GAP && high.z > heights.min + GAP;
        self.guided.is_some_and(guides)
    }

    /// Tells whether something would have to be cut that everybody sees.
    fn is_closed(&self, map: &Map) -> bool {
        let corners = self.space.bodies().concat();
        let mut walls = map.solids.iter();
        walls.any(|solid| {
            solid.surface == Surface::Wall
                && !self.keeps(solid)
                && !Obstacles::new([solid]).is_behind(&corners)
        })
    }
}

/// Where the player starts, and what the map needs for it.
#[derive(Debug)]
pub(crate) struct Start {
    /// Where the player appears.
    pub spawn: Spawn,
    /// An invisible block to stand on.
    pub ground: Option<Block>,
    /// The space that invisible blocks have to leave free.
    pub hole: Option<Hole>,
    /// What the zones of the map do to the player.
    pub fate: Option<Fate>,
    /// How far the middle of the body is above that in the source.
    pub rise: f64,
}

/// A place for the player.
#[derive(Debug, Clone)]
struct Place {
    /// Where the player appears.
    spawn: Spawn,
    /// How far up or down that is from where the source has the player.
    step: f64,
    /// Top of what is below.
    ground: Option<f64>,
    /// Whether the body is in nothing solid.
    has_room: bool,
    /// The hole in what is invisible without which that is not true.
    hole: Option<Hole>,
    /// What the zones of the map do to the player.
    fate: Option<Fate>,
    /// Whether one of them does something before the player lands.
    is_caught: bool,
    /// How far the middle of the body is above that in the source.
    rise: f64,
}

impl Place {
    /// Finds the place at a spawn point. Only the eyes or the feet can be where
    /// the source has them. These are the feet of a player who walks and falls. The
    /// eyes of any other are where they come to rest in the source, or where they start if a zone
    /// catches the player. Then the new body needs room above the ground at its lowest point, too. One
    /// who starts deep in something falls out of it.
    fn new(spawn: &Spawn, player: Option<&Player>, map: &Map, obstacles: &Obstacles) -> Self {
        let Point { x, y, z } = spawn.position;
        let character = player.map(|player| &player.character);
        let floats = character.is_some_and(|character| character.movement.floats());
        let half = match character {
            _ if floats => 0.0,
            Some(character) => character.hitbox.height / 2.0,
            None => HALF_PLAYER,
        };
        let lift = character.map_or(0.0, |character| character.hitbox.lift());
        let room = Room::find(&obstacles.column(x, y), z + lift, half + lift);
        let ground = room.map_or_else(
            || fallen(Point::new(x, y, z + lift), obstacles),
            |room| room.ground,
        );
        let fate = character.and_then(|it| Fate::of_player(it, spawn, map, obstacles));
        let catch = fate.as_ref().filter(|fate| !floats && is_caught(fate, map));
        let is_caught = catch.is_some();
        let feet = ground.map_or(z - half, |ground| ground.max(z - half));
        let rest = ground.filter(|_| !floats && !is_caught);
        let rest = rest.map_or(z, |ground| ground + half);
        let watcher = player.filter(|player| floats || characters::is_still(player));
        let rise = watcher.map_or(HALF_PLAYER - half, |player| {
            player.character.eye_height - EYE_HEIGHT
        });
        let wanted = if watcher.is_some() {
            rest + rise
        } else {
            feet + HALF_PLAYER
        };
        let lowest = catch.zip(ground).map_or(wanted, |(fate, ground)| {
            wanted.max(ground + HALF_PLAYER + fate.drop)
        });
        let (height, has_room) = room.map_or((lowest, false), |room| room.fit(lowest, HALF_PLAYER));
        Self {
            rise: rise + height - wanted,
            is_caught,
            fate,
            spawn: Spawn {
                position: Point::new(x, y, height),
                ..*spawn
            },
            step: height - wanted,
            ground,
            has_room,
            hole: None,
        }
    }

    /// Returns the place where the eyes are as high as in the source, if only invisible blocks are
    /// in the way there. These have to get a hole, and what is left of them is the ground.
    fn with_hole(&self, map: &Map, obstacles: &Obstacles) -> Option<Self> {
        let Point { x, y, z } = self.spawn.position;
        let wanted = z - self.step;
        let walls = map.solids.iter();
        let walls = walls.filter(|solid| solid.surface == Surface::Wall);
        let room = Room::find(&Obstacles::new(walls).column(x, y), wanted, HALF_PLAYER)?;
        let bottom = wanted - HALF_PLAYER - GAP;
        let column = obstacles.column(x, y);
        let below = column.iter().rfind(|solid| solid.min < bottom);
        let spawn = Spawn {
            position: Point::new(x, y, wanted),
            ..self.spawn
        };
        (room.fit(wanted, HALF_PLAYER) == (wanted, true)).then(|| Self {
            spawn,
            step: 0.0,
            ground: below.map(|solid| solid.max.min(bottom)),
            has_room: true,
            hole: Some(Hole {
                space: body(spawn.position),
                guided: None,
            }),
            rise: self.rise - self.step,
            ..self.clone()
        })
    }

    /// Tells whether the player starts elsewhere than at all of some spawn points, seen from above.
    fn is_aside(&self, spawns: &[Spawn]) -> bool {
        spawns.iter().all(|spawn| {
            let step = self.spawn.position - spawn.position;
            step.x.hypot(step.y) > 2.0 * GAP
        })
    }

    /// Returns the place of a player whom zones throw about, with a tunnel along the whole way in which the
    /// eyes get as low and as high as in the source. There is none if something visible is in the way.
    fn with_tunnel(&self, player: &Player, map: &Map, obstacles: &Obstacles) -> Option<Self> {
        let fate = self.fate.as_ref()?;
        let [low, high] = fate.way?;
        let rise = self.rise - self.step;
        let half = player.character.hitbox.height / 2.0;
        let guided = Range::new(low.z - half, high.z + half);
        let reach = Point::new(
            PLAYER_RADIUS + ASIDE,
            PLAYER_RADIUS + ASIDE,
            HALF_PLAYER + GAP,
        );
        let up = Point::new(0.0, 0.0, rise);
        let [from, to] = [low + up - reach, high + up + reach];
        let hole = Hole {
            space: box_solid((from + to) * 0.5, to - from, Surface::CharacterClip),
            guided: Some(guided),
        };
        let start = Point {
            z: low.z + fate.drop + rise,
            ..self.spawn.position
        };
        (!hole.is_closed(map)).then(|| Self {
            spawn: Spawn {
                position: beside(start, guided, obstacles),
                ..self.spawn
            },
            step: 0.0,
            has_room: true,
            hole: Some(hole),
            rise,
            ..self.clone()
        })
    }
}

/// Returns the space of the player's body at a point with a gap around it.
fn body(middle: Point) -> Solid {
    let width = 2.0 * (PLAYER_RADIUS + GAP);
    let size = Point::new(width, width, 2.0 * (HALF_PLAYER + GAP));
    box_solid(middle, size, Surface::CharacterClip)
}

/// Returns the place nearest to a point where the player's body is beside everything that reaches between
/// some heights.
fn beside(point: Point, heights: Range, obstacles: &Obstacles) -> Point {
    let near = obstacles.outlines([heights.min + GAP, heights.max - GAP], point.z);
    let mut body = Body::new([point.x, point.y]);
    body.slide(Walls {
        near: &near,
        radius: PLAYER_RADIUS + GAP,
        reach: 0.0,
    });
    let [x, y] = body.place;
    Point { x, y, ..point }
}

/// Tells whether a zone moves, throws or kills the player at once.
fn is_caught(fate: &Fate, map: &Map) -> bool {
    let mut effects = fate.touched.keys().map(|index| map.zones[*index].effect);
    effects.any(|effect| match effect {
        Effect::Throw(_) | Effect::Launch(_) => true,
        Effect::Move(passage) => passage.delay == 0.0,
        Effect::Hurt(harm) => harm.damage.is_infinite() && !harm.spares_player,
    })
}

/// Returns the height of the first thing below a point that is not around it.
fn fallen(from: Point, obstacles: &Obstacles) -> Option<f64> {
    let way = obstacles.way(from, Point::new(0.0, 0.0, -1.0))?;
    Some(from.z - way)
}

/// Tells whether the player has enough room at any spawn point, if there are some.
pub(crate) fn is_free(player: Option<&Player>, map: &Map, obstacles: &Obstacles) -> bool {
    let mut places = map
        .player_spawns
        .iter()
        .map(|spawn| Place::new(spawn, player, map, obstacles));
    map.player_spawns.is_empty() || places.any(|place| place.has_room)
}

/// Finds where the player appears: at the first point with ground below and
/// enough room. One who cannot walk gets a hole in invisible blocks if these move the eyes, and a
/// tunnel if there is no room on the way that zones lead. A player who falls gets an invisible block
/// to stand on if there is no ground, or if it is too low for the eyes of one who cannot walk.
pub(crate) fn place_player(
    player: Option<&Player>,
    map: &Map,
    obstacles: &Obstacles,
    reasons: &mut Vec<&'static str>,
) -> Start {
    let top = obstacles.column(0.0, 0.0).last().map_or(0.0, |top| top.max);
    let default = [Spawn {
        position: Point::new(0.0, 0.0, top + HALF_PLAYER),
        ..Spawn::default()
    }];
    let spawns = match map.player_spawns.as_slice() {
        [] => {
            reasons.push("the map has no spawn point for the player, so it gets one");
            &default
        }
        [spawn] => std::slice::from_ref(spawn),
        spawns => {
            reasons.push("only one of the spawn points of the player is used");
            spawns
        }
    };
    let places = spawns
        .iter()
        .map(|spawn| Place::new(spawn, player, map, obstacles));
    let rank = |place: &Place| (!place.has_room, place.ground.is_none());
    let best = places.min_by_key(rank);
    let place = best.unwrap_or_else(|| Place::new(&default[0], player, map, obstacles));
    let is_still = player.is_some_and(characters::is_still);
    let is_moved = !place.has_room || place.step.abs() > 2.0 * GAP;
    let better = match player.filter(|_| is_still && is_moved) {
        Some(player) if place.is_caught && !place.has_room => {
            place.with_tunnel(player, map, obstacles)
        }
        Some(_) if !place.is_caught => place.with_hole(map, obstacles),
        _ => None,
    };
    let place = better.unwrap_or(place);
    let is_guided = place.hole.as_ref().is_some_and(|it| it.guided.is_some());
    if is_guided && player.is_some_and(|it| it.character.movement.bounces) {
        reasons.push(SLOWED);
    }
    if is_guided && place.is_aside(spawns) {
        reasons.push(ASIDE_OF_WALLS);
    }
    if !place.has_room {
        reasons.push("there is not enough room for the player, who may be stuck");
    }
    let falls = player.is_none_or(|player| player.character.movement.gravity > 0.0);
    let gets_away = falls && !place.has_room;
    if gets_away || place.step.abs() > 2.0 * GAP {
        reasons.push("the player's eyes are higher or lower, because every player is 170 cm high");
    }
    let feet = place.spawn.position.z - HALF_PLAYER;
    let is_too_high = |ground: f64| is_still && feet - ground > HIGHEST_FALL;
    let needs_block = falls && !place.is_caught && place.ground.is_none_or(is_too_high);
    let mut start = Start {
        spawn: place.spawn,
        ground: None,
        hole: place.hole,
        rise: place.rise,
        fate: place.fate,
    };
    if !needs_block || !place.has_room {
        return start;
    }
    reasons.push("the player would fall, so there is an invisible block to stand on");
    let below = Point::new(0.0, 0.0, HALF_PLAYER + GAP + GROUND_BLOCK.z / 2.0);
    let block = box_solid(
        place.spawn.position - below,
        GROUND_BLOCK,
        Surface::CharacterClip,
    );
    start.ground = build(&block).pop();
    start
}

/// Bots that share spawn points.
struct Crowd<'a> {
    /// Where they appear.
    areas: &'a [Area],
    /// Whether nothing pulls them down.
    floats: bool,
    /// Half the height of the tallest body that moves.
    half: f64,
    /// How far the middle with the head is above the middle of such a body at most.
    lift: f64,
}

impl Crowd<'_> {
    /// Returns how many points the areas need.
    fn need(&self) -> usize {
        let grids = self
            .areas
            .iter()
            .map(|area| grid(area, self.floats, MOST_POINTS));
        grids.map(|grid| grid.iter().product::<usize>()).sum()
    }
}

/// Divides the bots by what their spawn points must be like, and returns the
/// number of each kind's crowd. Bots for the same areas only share points if all
/// or none of them float.
fn crowds<'a>(kinds: &[&BotKind], default: &'a [Area], map: &'a Map) -> (Vec<Crowd<'a>>, Vec<i32>) {
    let mut keys: Vec<(usize, bool)> = Vec::new();
    let mut crowds: Vec<Crowd> = Vec::new();
    let mut numbers = Vec::new();
    for kind in kinds {
        let mut groups = map.spawn_groups.iter();
        let group = groups.position(|group| group.bots.contains(&kind.name));
        let group = group.unwrap_or_default();
        let character = kind.profile.as_ref().map(|bot| &bot.value.character);
        let floats = character.is_none_or(|character| character.movement.floats());
        let [half, lift] = character.map_or([0.0; 2], |character| {
            [half_body(&character.hitbox), character.hitbox.lift()]
        });
        let known = keys.iter().position(|key| *key == (group, floats));
        let index = known.unwrap_or_else(|| {
            keys.push((group, floats));
            let areas = map.spawn_groups.get(group);
            crowds.push(Crowd {
                areas: areas.map_or(default, |group| group.areas.as_slice()),
                floats,
                half,
                lift,
            });
            crowds.len() - 1
        });
        crowds[index].half = crowds[index].half.max(half);
        crowds[index].lift = crowds[index].lift.max(lift);
        numbers.push(index as i32 + 1);
    }
    (crowds, numbers)
}

/// Returns half the height of the body that moves for a bot with this target. Such
/// a body is a capsule, which is at least as high as it is wide.
pub(crate) fn half_body(target: &Hitbox) -> f64 {
    target.radius.max(target.height / 2.0)
}

/// Builds the spawn points of the bots, and returns the number of those that
/// each kind uses.
pub(crate) fn place_bots(
    map: &Map,
    kinds: &[&BotKind],
    obstacles: &Obstacles,
    player: Spawn,
    reasons: &mut Vec<&'static str>,
) -> (Points, Vec<i32>) {
    if map.spawn_groups.is_empty() {
        reasons.push("the map has no spawn point for bots, so they appear in front of the player");
    }
    let default = [default_area(player)];
    let (crowds, numbers) = crowds(kinds, &default, map);
    let shares = shares(&crowds, most_points(map));
    let mut points = Points::default();
    for (number, (crowd, share)) in (1..).zip(crowds.iter().zip(shares)) {
        let mut found = spread(crowd.areas, crowd.floats, share, reasons);
        if !crowd.floats {
            for spawn in &mut found {
                raise(spawn, crowd, obstacles, reasons);
            }
        }
        points.groups.extend(vec![number; found.len()]);
        points.halves.extend(vec![crowd.half; found.len()]);
        points.all.extend(found);
    }
    (points, numbers)
}

/// Returns a place in front of the player.
fn default_area(player: Spawn) -> Area {
    let [front, ..] = player.rotation.axes();
    Area {
        position: player.position + front * IN_FRONT,
        rotation: player.rotation,
        ..Area::default()
    }
}

/// Returns how many points each crowd may have if there are so many for all. Each of its areas has some at
/// least, unless that makes too many.
fn shares(crowds: &[Crowd], most: usize) -> Vec<usize> {
    let needs: Vec<_> = crowds.iter().map(Crowd::need).collect();
    let shares = share(&needs, most);
    let least = needs.iter().zip(crowds);
    let least = least.map(|(need, crowd)| (crowd.areas.len() * FEWEST).min(*need));
    let raised = shares
        .iter()
        .zip(least)
        .map(|(share, least)| least.max(*share));
    let raised: Vec<_> = raised.collect();
    if raised.iter().sum::<usize>() <= MOST_SINGLE {
        raised
    } else {
        shares
    }
}

/// Divides a number of points by what each group needs, so that small groups get
/// all of theirs.
fn share(needs: &[usize], most: usize) -> Vec<usize> {
    let mut order: Vec<_> = (0..needs.len()).collect();
    order.sort_by_key(|index| needs[*index]);
    let mut shares = vec![0; needs.len()];
    let mut left = most;
    for (done, index) in order.into_iter().enumerate() {
        let even = left / (needs.len() - done);
        shares[index] = needs[index].min(even.max(1));
        left = left.saturating_sub(shares[index]);
    }
    shares
}

/// Returns how many points stand for an area in each direction. Bots that do not
/// float only need one layer.
fn grid(area: &Area, floats: bool, most: usize) -> [usize; 3] {
    let mut size = area.size;
    if !floats {
        size.z = 0.0;
    }
    let mut distance = CLOSEST;
    loop {
        let counts = size
            .axes()
            .map(|length| (length / distance).ceil().max(1.0));
        if counts.iter().product::<f64>() <= most.max(1) as f64 {
            return counts.map(|count| count as usize);
        }
        distance *= 1.1;
    }
}

/// Returns how many spawn points for bots a map may have: more if all its places are single points, or if
/// they are so many that some would get none.
fn most_points(map: &Map) -> usize {
    let mut areas = map.spawn_groups.iter().flat_map(|group| &group.areas);
    let places = areas.clone().count();
    if areas.all(|area| area.size == Point::default()) {
        MOST_SINGLE
    } else {
        places.clamp(MOST_POINTS, MOST_SINGLE)
    }
}

/// Builds at most `most` points in some areas. Those of small areas are there
/// several times, because bots are equally likely to appear in each area.
fn spread(
    areas: &[Area],
    floats: bool,
    most: usize,
    reasons: &mut Vec<&'static str>,
) -> Vec<Spawn> {
    if areas.iter().any(|area| area.size != Point::default()) {
        let reason = "bots appear at the points of a grid, not anywhere in an area";
        add_once(reasons, reason);
    }
    let grids = areas
        .iter()
        .map(|area| grid(area, floats, most / areas.len()));
    let grids: Vec<_> = grids.collect();
    let count = |grid: &[usize; 3]| grid.iter().product::<usize>();
    let largest = grids.iter().map(count).max().unwrap_or_default();
    let points = areas.iter().zip(&grids).flat_map(|(area, grid)| {
        let points = fill(area, *grid);
        let times = largest / points.len();
        points.repeat(times)
    });
    let points: Vec<_> = points.collect();
    if points.len() <= most {
        return points;
    }
    let reason = "there are too many spawn points for bots, so some are left out";
    add_once(reasons, reason);
    let kept = (0..most).map(|index| points[index * points.len() / most]);
    kept.collect()
}

/// Divides an area into equal boxes, and returns the middle of each that bots get to. If there is
/// none, it is the middle of the area.
fn fill(area: &Area, counts: [usize; 3]) -> Vec<Spawn> {
    let steps = (0..counts.iter().product()).map(|index| {
        let steps = [
            index % counts[0],
            index / counts[0] % counts[1],
            index / counts[0] / counts[1],
        ];
        let share = |axis: usize| (steps[axis] as f64 + 0.5) / counts[axis] as f64 - 0.5;
        let step = area.size.scaled(Point::from([0, 1, 2].map(share)));
        area.turn.apply(step)
    });
    let reach = area.reach();
    let mut steps: Vec<_> = steps.filter(|step| reach.contains(*step)).collect();
    if steps.is_empty() {
        steps.push(Point::default());
    }
    let points = steps.into_iter().map(|step| Spawn {
        position: area.position + step,
        rotation: area.rotation,
    });
    points.collect()
}

/// Adds a reason that may be there already.
fn add_once(reasons: &mut Vec<&'static str>, reason: &'static str) {
    if !reasons.contains(&reason) {
        reasons.push(reason);
    }
}

/// Moves a spawn point of some bots out of the ground. The head only decides in which room they
/// are.
fn raise(spawn: &mut Spawn, crowd: &Crowd, obstacles: &Obstacles, reasons: &mut Vec<&'static str>) {
    let Point { x, y, z } = spawn.position;
    let Crowd { half, lift, .. } = *crowd;
    let room = Room::find(&obstacles.column(x, y), z + lift, half + lift);
    let reason = match room {
        None => "some spawn points of bots are deep in a wall",
        Some(Room { ground: None, .. }) => "there is no ground below some spawn points of bots",
        Some(room) => {
            spawn.position.z = room.fit(z, half).0;
            return;
        }
    };
    add_once(reasons, reason);
}
