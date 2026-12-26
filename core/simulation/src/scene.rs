//! Shows a scenario to somebody who watches it for a while, or who plays it (docs/app.md).
//!
//! The map, the eyes of the player and the places of all bots are written down as plain numbers. Lengths are
//! in centimetres, x leads ahead, y to the right and z up. All chance comes from a seed.

use crate::score::score;
use crate::session::{self, Fire};
use crate::stage::{Stage, numbers};
use crate::zones::above_floor;
use crate::zones::actor::Manner;
use crate::zones::hero::{Hero, Keys, Stand};
use crate::zones::role::Role;
use contracts::scenario::map::{Effect, GRAVITY, Map, Patch, Spawn};
use contracts::scenario::profiles::{Bot, Pattern, Player, Shape};
use contracts::scenario::{BotKind, Scenario};
use contracts::scene::{Arms, Bullet, Cast, Press, Scene, Show, Thing, Wish};
use geometry::solid::Surface;
use geometry::space::{Point, hull};
use physics::distances::FRAME;
use physics::obstacles::Obstacles;
use physics::walls::Rule;

/// Real seconds after which a bot that waits for the first hit gets it if nobody plays.
const WAKE: f64 = 1.0;

/// Number of frames from one moment that is written down to the next.
pub const EVERY: usize = 2;

/// Shortest way in centimetres, to the side or up, that counts as a movement of the player.
const MOVED: f64 = 1.0;

/// Slowest speed of a game that is played.
const SLOWEST: f64 = 0.01;

/// Most bodies of a map whose sides are written down.
const MOST_BODIES: usize = 20_000;

/// Shows a scenario whose game treats bots in its own way with each pattern.
pub async fn perform<R: Rule>(
    scenario: &Scenario,
    show: Show<'_>,
    manner: impl Fn(&Bot, Option<&Pattern>) -> Manner<R>,
) -> Scene {
    let empty = Map::default();
    let map = scenario.geometry.as_ref().map_or(&empty, |map| &map.value);
    let obstacles = Obstacles::of(map);
    let bots = &scenario.bots.value;
    let player = scenario.player.as_ref().map(|player| &player.value);
    let speed = scenario.time_scale.value.max(SLOWEST);
    let roles = bots.kinds.iter();
    let roles = roles.map(|kind| Role::new(kind, &bots.kinds, map, &obstacles));
    let roles: Vec<_> = roles.collect();
    let spawn = first_spawn(scenario, map, &obstacles);
    let stand = player.zip(spawn.as_ref());
    let seed = match &show {
        Show::Watch(wish) => wish.seed,
        Show::Play { seed, .. } => *seed,
    };
    let stand = stand.map(|(player, spawn)| {
        let possession = player.possession.as_ref().map(|it| &it.value);
        Stand::new(&player.character, spawn, map, &obstacles).led_by(possession, seed)
    });
    let screens = Obstacles::screens(map);
    let Film {
        tracks,
        player: player_track,
        keys,
    } = match show {
        Show::Watch(wish) => {
            let stage = Stage::new(bots, &roles, &manner, wish.seed, wish.life.is_none());
            let guest = stand.as_ref().map(|stand| Guest::new(stand, spawn));
            watch(stage, guest, &screens, &wish, speed)
        }
        Show::Play { seed, talk } => {
            let stage = Stage::new(bots, &roles, &manner, seed, true);
            session::host(stage, stand.as_ref(), &screens, speed, talk).await;
            Default::default()
        }
    };
    let [eyes, ahead] = view(scenario, map, &obstacles);
    let is_endless = scenario.infinite_time.value || scenario.time_limit.value <= 0.0;
    Scene {
        solids: solids(map),
        zones: zones(map),
        eyes: numbers(eyes),
        ahead: [ahead.x, ahead.y, ahead.z].map(|part| part as f32),
        bots: bots.kinds.iter().map(cast).collect(),
        arms: player.and_then(|player| arms(player, speed)),
        score: score(scenario),
        time_limit: (!is_endless).then_some(scenario.time_limit.value),
        kill_limit: scenario.kill_limit.value,
        rate: speed / (EVERY as f64 * FRAME),
        tracks,
        is_fixed: player_track.is_empty() && player.is_some_and(is_fixed),
        player: player_track,
        frame: FRAME,
        keys,
    }
}

/// Tells whether no key moves the player to the side.
fn is_fixed(player: &Player) -> bool {
    player.character.movement.speed <= 0.0
}

/// Describes the weapon in the hand of the player.
fn arms(player: &Player, speed: f64) -> Option<Arms> {
    let weapon = &player.weapons.first()?.value;
    Some(Arms {
        name: weapon.name.clone(),
        damage: [weapon.damage.body, weapon.damage.head],
        bullets: weapon.bullets,
        interval: weapon.shot_interval / speed,
        is_automatic: weapon.is_automatic,
        spread: weapon.spread.standing,
        reach: weapon.reach,
        projectile: weapon.projectile.map(|projectile| Bullet {
            speed: projectile.speed * speed,
            gravity: projectile.gravity * GRAVITY * speed * speed,
            radius: projectile.radius,
            blast: projectile.explosion_radius,
        }),
    })
}

/// Returns where the player appears first.
fn first_spawn(scenario: &Scenario, map: &Map, obstacles: &Obstacles) -> Option<Spawn> {
    let spawn = *map.player_spawns.first()?;
    let player = scenario.player.as_ref();
    let position = player.map_or(spawn.position, |player| {
        above_floor(&player.value.character, spawn.position, obstacles)
    });
    Some(Spawn { position, ..spawn })
}

/// Returns the eyes of the player after a fall to the ground, and where the player looks.
fn view(scenario: &Scenario, map: &Map, obstacles: &Obstacles) -> [Point; 2] {
    let ahead = Point::new(1.0, 0.0, 0.0);
    let Some(spawn) = first_spawn(scenario, map, obstacles) else {
        return [Point::default(), ahead];
    };
    let mut eyes = spawn.position;
    if let Some(player) = &scenario.player {
        let character = &player.value.character;
        let below = obstacles.way(spawn.position, Point::new(0.0, 0.0, -1.0));
        let falls = !character.movement.floats();
        if let Some(below) = below.filter(|_| falls) {
            eyes.z += character.hitbox.height / 2.0 - below;
        }
        eyes.z += character.eye_height;
    }
    [eyes, spawn.rotation.apply(ahead)]
}

/// Returns the flat sides of a convex body.
fn sides(corners: &[Point]) -> Vec<Vec<[f32; 3]>> {
    let faces = hull(corners).into_iter();
    faces
        .map(|face| face.corners.into_iter().map(numbers).collect())
        .collect()
}

/// Returns everything solid or visible in a map.
fn solids(map: &Map) -> Vec<Thing> {
    let is_seen = |index: &usize| !map.looks.iter().any(|look| look.solids.contains(index));
    let solids = map.solids.iter().enumerate();
    let solids = solids.filter(|(index, _)| is_seen(index));
    let things = solids.map(|(_, solid)| Thing {
        colour: None,
        kind: match solid.surface {
            Surface::Wall => "wall",
            Surface::Glass => "glass",
            Surface::CharacterClip => "clip",
            Surface::ShotClip => "shots",
            Surface::Scenery => "scenery",
        },
        sides: solid
            .bodies()
            .iter()
            .flat_map(|corners| sides(corners))
            .collect(),
    });
    let parts = map.looks.iter().flat_map(|look| &look.parts);
    parts.map(mesh).chain(things).take(MOST_BODIES).collect()
}

/// Returns a part of a mesh that stops nothing.
fn mesh(part: &Patch) -> Thing {
    let triangles = part.triangles.iter();
    Thing {
        kind: "scenery",
        sides: triangles.map(|it| it.map(numbers).to_vec()).collect(),
        colour: part.colour,
    }
}

/// Returns the zones of a map.
fn zones(map: &Map) -> Vec<Thing> {
    let zones = map.zones.iter().map(|zone| {
        let ends = [-0.5, 0.5];
        let corners = ends.into_iter().flat_map(|x| {
            ends.into_iter()
                .flat_map(move |y| ends.map(|z| Point::new(x, y, z)))
        });
        let corners = corners.map(|it| zone.position + zone.rotation.apply(it.scaled(zone.size)));
        Thing {
            colour: None,
            kind: match zone.effect {
                Effect::Hurt(_) => "hurt",
                Effect::Move(_) => "move",
                Effect::Throw(_) | Effect::Launch(_) => "throw",
            },
            sides: sides(&corners.collect::<Vec<_>>()),
        }
    });
    zones.collect()
}

/// Describes a kind of bot.
fn cast(kind: &BotKind) -> Cast {
    let bot = kind.profile.as_ref().map(|bot| &bot.value);
    let hitbox = bot.map(|bot| &bot.character.hitbox);
    let head = hitbox.and_then(|hitbox| {
        let head = hitbox.head.as_ref()?;
        let middle = hitbox.height / 2.0 + head.offset;
        Some([head.radius as f32, middle as f32])
    });
    Cast {
        name: kind.name.clone(),
        shape: match hitbox.map(|hitbox| hitbox.shape) {
            Some(Shape::Cylinder) => "cylinder",
            Some(Shape::Box) => "box",
            _ => "sphere",
        },
        radius: hitbox.map_or(0.0, |hitbox| hitbox.radius as f32),
        height: hitbox.map_or(0.0, |hitbox| hitbox.height as f32),
        head,
        is_helper: bot.is_some_and(|bot| bot.is_helper),
        health: bot.map_or(0.0, |bot| bot.character.health),
        is_invincible: bot.is_some_and(|bot| bot.character.invincible),
        only_headshots: hitbox.is_some_and(|hitbox| hitbox.only_headshots),
        waits: bot.is_some_and(|bot| bot.waits),
    }
}

/// A player who touches no key, and only moves if the scenario does that.
struct Guest<'a> {
    /// The player.
    hero: Hero<'a>,
    /// Where the player looks, as an angle to the right of the x axis.
    yaw: f64,
    /// The eyes, three numbers for each moment.
    track: Vec<f32>,
    /// Whether the player has moved to the side or up.
    is_moved: bool,
}

impl<'a> Guest<'a> {
    /// Returns a player at the start, who looks as the spawn point does.
    fn new(stand: &'a Stand<'a>, spawn: Option<Spawn>) -> Self {
        let ahead = spawn.unwrap_or_default().rotation;
        let ahead = ahead.apply(Point::new(1.0, 0.0, 0.0));
        Self {
            hero: Hero::new(stand),
            yaw: ahead.y.atan2(ahead.x),
            track: Vec::new(),
            is_moved: false,
        }
    }

    /// Writes down where the eyes are.
    fn note(&mut self) {
        self.track.extend(numbers(self.hero.eyes()));
    }

    /// Lives for a frame, with the shots of the bots, and shows itself to them.
    fn step<R: Rule>(&mut self, stage: &mut Stage<R>, fire: &mut Fire, now: f64) {
        let before = self.hero.middle();
        let keys = Keys {
            yaw: self.yaw,
            ..Keys::default()
        };
        self.hero.step(keys, now);
        fire.step(stage, &mut self.hero, now).for_each(drop);
        let place = self.hero.middle();
        let way = place - before;
        self.is_moved |= way.x.hypot(way.y).max(way.z) > MOVED * FRAME;
        stage.face(place);
    }

    /// Returns where the eyes were, if the player has moved.
    fn finish(self) -> Vec<f32> {
        if self.is_moved {
            self.track
        } else {
            Vec::new()
        }
    }
}

/// Numbers that are written down of a bot at each look: its kind, its place and its size.
const SEEN: usize = 6;

/// Numbers that are written down of the eyes at each look.
const EYES: usize = 3;

/// What happened while somebody watched, like the parts of a [`Scene`] with the same names.
#[derive(Default)]
struct Film {
    /// Where the bots are.
    tracks: Vec<Vec<f32>>,
    /// Where the eyes of a player are who moves.
    player: Vec<f32>,
    /// What the bots press.
    keys: Vec<Vec<Option<Press>>>,
}

/// Plays all bots for some real seconds. Bots that wait for the first hit get one.
fn watch<R: Rule>(
    mut stage: Stage<R>,
    mut guest: Option<Guest>,
    screens: &Obstacles,
    wish: &Wish,
    speed: f64,
) -> Film {
    let frames = (wish.time * speed / FRAME).round() as usize;
    let looks = frames.div_ceil(EVERY);
    let slots = || stage.slots.iter();
    let mut tracks: Vec<_> = slots().map(|_| Vec::with_capacity(looks * SEEN)).collect();
    let mut keys: Vec<_> = slots().map(|_| Vec::with_capacity(frames)).collect();
    if let Some(guest) = &mut guest {
        guest.track.reserve(looks * EYES);
    }
    let mut fire = Fire::new(screens, stage.slots.len());
    let life = wish.life.map(|life| life * speed);
    for frame in 0..frames {
        let now = frame as f64 * FRAME;
        stage.fill(now);
        if frame.is_multiple_of(EVERY) {
            for (slot, track) in stage.slots.iter().zip(&mut tracks) {
                let bot = slot.bot.as_ref();
                let place = bot.map(|bot| (bot.kind as f32, bot.actor.seen()));
                let (kind, (middle, size)) = place.unwrap_or((-1.0, Default::default()));
                track.push(kind);
                track.extend(numbers(middle));
                track.extend(size.map(|part| part as f32));
            }
            guest.iter_mut().for_each(Guest::note);
        }
        stage.wake(now, WAKE * speed);
        if let Some(guest) = &mut guest {
            guest.step(&mut stage, &mut fire, now);
        }
        stage.step(now, life);
        for (slot, keys) in stage.slots.iter().zip(&mut keys) {
            keys.push(slot.bot.as_ref().and_then(|bot| bot.actor.press(now)));
        }
    }
    Film {
        tracks,
        player: guest.map(Guest::finish).unwrap_or_default(),
        keys,
    }
}

#[cfg(test)]
mod tests;
