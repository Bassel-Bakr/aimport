//! Shows a scenario to somebody who watches it for a while, or who plays it (docs/app.md).
//!
//! The map, the eyes of the player and the places of all bots are written down as plain numbers. Lengths are
//! in centimetres, x leads ahead, y to the right and z up. All chance comes from a seed.

mod moments;

use crate::SIMULATION;
use crate::rooms::Rooms;
use crate::score::score;
use crate::session::{self, Fire, Guard};
use crate::stage::alarms::Crew;
use crate::stage::containers::{Container, join, state};
use crate::stage::customs::Customs;
use crate::stage::fields::Came;
use crate::stage::{Stage, numbers, posture};
use crate::zones::actor::Manner;
use crate::zones::hero::{Hero, Keys, Stand};
use crate::zones::role::Role;
use crate::zones::{above_floor, capsule, footing};
use contracts::scenario::map::{Effect, Map, Patch, Spawn};
use contracts::scenario::profiles::{Bot, Pattern, Player, Shape, Weapon};
use contracts::scenario::{BotKind, Bots, Scenario};
use contracts::scene::{
    Arms, Block, BlockChange, BlockNews, Bullet, Cast, Press, Scene, Seat, Show, Thing, Wish,
};
use geometry::maths::Maths;
use geometry::solid::{Solid, Surface};
use geometry::space::{Face, Point, Rotation, hull};
use physics::PHYSICS;

use physics::obstacles::Obstacles;
use physics::walls::Rule;
use std::iter;

/// Returns the seconds of a frame of a game for somebody who watches or plays, if they are usually this long.
pub fn beat(show: &Show<'_>, usual: f64) -> f64 {
    match show {
        Show::Watch(Wish {
            frames: Some(frames),
            ..
        }) => PHYSICS.clock.frame / f64::from(*frames),
        _ => usual,
    }
}

/// Tells whether the way of a ball ends at a container. It ends at unseen ones too, as only `Invisible_Block` is one of its `IgnoredClasses`
/// (`UpdateBlockCollisions` 1205 in `Container`, `AB_Projectile` 5951).
fn ends_balls(surface: Surface) -> bool {
    surface != Surface::Scenery
}

/// Shows a scenario by the rules of its game, which treats bots in its own way with each pattern.
pub async fn perform<R: Rule>(
    scenario: &Scenario,
    customs: &Customs,
    show: Show<'_>,
    manner: impl Fn(&Bot, Option<&Pattern>) -> Manner<R>,
) -> Scene {
    let empty = Map::default();
    let beat = beat(&show, SIMULATION.play.beat);
    let map = scenario.geometry.as_ref().map_or(&empty, |map| &map.value);
    let changing = &customs.containers[..];
    let build = |solids, stops: fn(Surface) -> bool, contained| {
        let all = join(changing, solids, contained);
        let meshes = [&customs.meshes[..], &customs.contained];
        if customs.is_hollow {
            all.emptied(map, stops, meshes)
        } else {
            all
        }
    };
    let is_still = customs.is_hollow && changing.is_empty() && customs.contained.is_empty();
    let kept = is_still.then(|| Rooms::of(map, &customs.meshes));
    let own = kept.is_none().then(|| {
        build(
            Obstacles::of(map),
            Surface::stops_characters,
            Surface::stops_characters,
        )
    });
    let obstacles = kept.as_deref().map(Rooms::solid).or(own.as_ref());
    let obstacles = obstacles.expect("they are kept or built");
    let bots = &without_healing(&scenario.bots.value);
    let player = scenario.player.as_ref().map(|player| &player.value);
    let speed = scenario.time_scale.value.max(SIMULATION.scene.slowest);
    let roles = bots.kinds.iter();
    let eyes = player.map_or(0.0, |player| player.character.eye_height);
    let roles = roles.map(|kind| Role::new(kind, &bots.kinds, map, obstacles));
    let roles = roles.map(|role| role.map(|role| role.facing(eyes)));
    let roles: Vec<_> = roles.collect();
    let spawn = first_spawn(scenario, map, obstacles);
    let stand = player.zip(spawn.as_ref());
    let seed = match &show {
        Show::Watch(wish) => wish.seed,
        Show::Play { seed, .. } => *seed,
    };
    let stand = stand.map(|(player, spawn)| {
        let possession = player.possession.as_ref().map(|it| &it.value);
        let stand =
            Stand::new(&player.character, spawn, (map, obstacles), beat).led_by(possession, seed);
        let places = map.player_spawns.iter();
        let places = places.map(|spawn| (spawn.position, spawn.rotation));
        let views = map.player_spawns.iter().map(|spawn| spawn.rotation);
        let stand = stand.among(places, customs.is_first_drawn).seeing(views);
        if customs.has_no_spawn {
            stand.staying()
        } else {
            stand
        }
    });
    let screens = |contained: fn(Surface) -> bool| {
        build(Obstacles::screens(map), Surface::stops_shots, contained)
    };
    let own = kept.is_none().then(|| {
        [
            screens(Surface::stops_shots),
            screens(ends_balls).with_zones(map),
        ]
    });
    let walls = kept
        .as_ref()
        .map(|rooms| [rooms.screens(), rooms.shields()]);
    let walls = walls.or(own.as_ref().map(<[_; 2]>::each_ref));
    let walls = walls.expect("they are kept or built");
    let rooms = [obstacles, walls[0], walls[1]];
    let (film, changes) = match show {
        Show::Watch(wish) => {
            let stage = Stage::new(
                bots,
                &roles,
                &manner,
                (wish.seed, beat),
                wish.life.is_none(),
            );
            let stage = stage.ruled_by(customs).within(rooms);
            let guest = stand.as_ref().map(|stand| Guest::new(stand, spawn));
            watch(stage, guest, walls, &wish, speed)
        }
        Show::Play { seed, talk } => {
            let stage = Stage::new(bots, &roles, &manner, (seed, beat), true);
            let stage = stage.ruled_by(customs).within(rooms);
            session::host(stage, stand.as_ref(), walls, speed, talk).await;
            Default::default()
        }
    };
    let arrival = film.arrival;
    let mut scene = describe(scenario, film);
    scene.looks_back = true;
    if let Some((_, spawn)) = player.zip(spawn.as_ref()) {
        let low = Point::from(scene.eyes.map(f64::from)) - Point::new(0.0, 0.0, eyes);
        let own = low + spawn.rotation.axes()[2] * eyes;
        scene.eyes = arrival.unwrap_or_else(|| numbers(own));
    }
    let fields = customs.fields.iter().map(|field| field.trigger);
    let fields = fields.map(|it| boxed("hurt", (it.middle, it.turn), Point::from(it.sides) * 2.0));
    scene.zones.extend(fields);
    let others = customs
        .arms
        .iter()
        .skip(1)
        .map(|armed| armed.weapon.as_ref());
    scene.others = others
        .map(|weapon| weapon.map(|weapon| held(weapon, speed)))
        .collect();
    let changes = changes.into_iter().chain(iter::repeat_with(Vec::new));
    scene.blocks = changing.iter().zip(changes).map(block).collect();
    scene
}

/// Describes a block of the map that changes during a run, with how it has changed.
fn block((container, changes): (&Container, Vec<BlockChange>)) -> Block {
    let hurt = container.touch.map(|touch| {
        let [low, high] = touch.ends;
        boxed(
            "hurt",
            ((low + high) * 0.5, Rotation::default()),
            high - low,
        )
    });
    Block {
        things: container.shape.iter().map(thing).chain(hurt).collect(),
        state: state(&container.place, [true; 2]),
        changes,
    }
}

/// Returns the bots without steady changes of their health, which come in steps instead.
fn without_healing(bots: &Bots) -> Bots {
    let mut bots = bots.clone();
    let profiles = bots
        .kinds
        .iter_mut()
        .filter_map(|kind| kind.profile.as_mut());
    profiles.for_each(|bot| bot.value.character.regeneration = 0.0);
    bots
}

/// Returns how long a run of a scenario takes in real seconds, if it has an end.
fn limit(scenario: &Scenario) -> Option<f64> {
    let is_endless = scenario.infinite_time.value || scenario.time_limit.value <= 0.0;
    (!is_endless).then_some(scenario.time_limit.value)
}

/// Describes a scenario with what somebody saw of it.
pub(crate) fn describe(scenario: &Scenario, film: Film) -> Scene {
    let Film {
        tracks,
        turns,
        player: player_track,
        keys,
        seat,
        ..
    } = film;
    let empty = Map::default();
    let map = scenario.geometry.as_ref().map_or(&empty, |map| &map.value);
    let obstacles = Obstacles::of(map);
    let bots = &scenario.bots.value;
    let player = scenario.player.as_ref().map(|player| &player.value);
    let speed = scenario.time_scale.value.max(SIMULATION.scene.slowest);
    let [eyes, ahead] = view(scenario, map, &obstacles);
    Scene {
        solids: solids(map),
        zones: zones(map),
        blocks: Vec::new(),
        eyes: numbers(eyes),
        ahead: [ahead.x, ahead.y, ahead.z].map(|part| part as f32),
        bots: bots.kinds.iter().map(|kind| cast(scenario, kind)).collect(),
        arms: player.and_then(|player| Some(held(&player.weapons.first()?.value, speed))),
        others: Vec::new(),
        score: score(scenario),
        time_limit: limit(scenario),
        kill_limit: scenario.kill_limit.value,
        rate: speed / (SIMULATION.scene.every as f64 * PHYSICS.clock.frame),
        tracks,
        turns: turns.into_iter().map(turned).collect(),
        is_fixed: player_track.is_empty() && player.is_some_and(is_fixed),
        player: player_track,
        fields: None,
        camera: None,
        seat: seat.zip(player).map(|([place, turns], player)| Seat {
            place,
            turns,
            radius: player.character.hitbox.radius as f32,
            depth: player.character.eye_height as f32,
        }),
        looks_back: false,
        unplayed: Vec::new(),
        frame: PHYSICS.clock.frame,
        keys,
    }
}

/// Returns how a bot is turned, or nothing if it always stands as it would without any turn.
fn turned(turns: Vec<f32>) -> Vec<f32> {
    let usual = posture(Rotation::default(), 1.0);
    if turns.chunks(usual.len()).all(|turn| turn == usual) {
        Vec::new()
    } else {
        turns
    }
}

/// Tells whether no key moves the player to the side.
fn is_fixed(player: &Player) -> bool {
    let movement = &player.character.movement;
    movement.rules.ignores_keys || movement.speed <= 0.0
}

/// Describes a weapon in the hand of the player.
fn held(weapon: &Weapon, speed: f64) -> Arms {
    Arms {
        name: weapon.name.clone(),
        damage: [weapon.damage.body, weapon.damage.head],
        bullets: weapon.bullets,
        interval: weapon.shot_interval / speed,
        is_automatic: weapon.is_automatic,
        spread: weapon.spread.standing,
        reach: weapon.reach,
        projectile: weapon.projectile.map(|projectile| Bullet {
            speed: projectile.speed * speed,
            gravity: projectile.gravity * speed * speed,
            radius: projectile.radius,
            blast: projectile.explosion_radius,
        }),
    }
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
        let body = capsule(character, spawn.position);
        let below = obstacles.floor(&body, footing(character));
        let falls = !character.movement.floats();
        if let Some((below, _)) = below.filter(|_| falls) {
            eyes.z += character.hitbox.height / 2.0 - below;
        }
        eyes.z += character.eye_height;
    }
    [eyes, spawn.rotation.apply(ahead)]
}

/// Returns the corners of the flat sides of a convex body.
fn sides(faces: Vec<Face>) -> Vec<Vec<[f32; 3]>> {
    let faces = faces.into_iter();
    faces
        .map(|face| face.corners.into_iter().map(numbers).collect())
        .collect()
}

/// Returns everything solid or visible in a map.
fn solids(map: &Map) -> Vec<Thing> {
    let is_seen = |index: &usize| !map.looks.iter().any(|look| look.solids.contains(index));
    let solids = map.solids.iter().enumerate();
    let solids = solids.filter(|(index, _)| is_seen(index));
    let things = solids.map(|(_, solid)| thing(solid));
    let parts = map.looks.iter().flat_map(|look| &look.parts);
    parts
        .map(mesh)
        .chain(things)
        .take(SIMULATION.scene.most_bodies)
        .collect()
}

/// Describes a solid.
fn thing(solid: &Solid) -> Thing {
    Thing {
        colour: None,
        kind: match solid.surface {
            Surface::Wall => "wall",
            Surface::Glass => "glass",
            Surface::CharacterClip => "clip",
            Surface::ShotClip => "shots",
            Surface::Scenery => "scenery",
        },
        sides: solid
            .pieces()
            .iter()
            .flat_map(|piece| sides(piece.faces()))
            .collect(),
    }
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
        let kind = match zone.effect {
            Effect::Hurt(_) => "hurt",
            Effect::Move(_) | Effect::Gate(_) => "move",
            Effect::Throw(_) | Effect::Launch(_) | Effect::Pad(_) => "throw",
        };
        boxed(kind, (zone.position, zone.rotation), zone.size)
    });
    zones.collect()
}

/// Returns a box of a kind with its middle, its rotation and its size.
fn boxed(kind: &'static str, (middle, turn): (Point, Rotation), size: Point) -> Thing {
    let ends = [-0.5, 0.5];
    let corners = ends.into_iter().flat_map(|x| {
        ends.into_iter()
            .flat_map(move |y| ends.map(|z| Point::new(x, y, z)))
    });
    let corners = corners.map(|it| middle + turn.apply(it.scaled(size)));
    Thing {
        colour: None,
        kind,
        sides: sides(hull(&corners.collect::<Vec<_>>())),
    }
}

/// Describes a kind of bot of a scenario.
fn cast(scenario: &Scenario, kind: &BotKind) -> Cast {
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
        is_deadly: bot.is_some_and(|bot| scenario.is_deadly(bot)),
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
            yaw: ahead.y.arctangent_over(ahead.x),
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
        self.hero.hold();
        session::suffer(stage, fire, &mut self.hero);
        fire.go_on(stage, &mut self.hero);
        stage.warn(&mut self.hero);
        let known = self.hero.known();
        self.hero.step(keys, now);
        fire.meet(stage, &mut self.hero);
        stage.meet(&mut self.hero, Came::Moved, now + stage.beat);
        stage.nudge(&self.hero, now);
        let place = self.hero.middle();
        let way = place - before;
        self.is_moved |= way.x.hypotenuse(way.y).max(way.z) > SIMULATION.scene.moved * stage.beat;
        stage.face(&self.hero);
        stage.tell_speed(self.hero.speed(), known);
        stage.heed(keys.held());
        stage.admit(&self.hero);
    }

    /// Ends the delays of the bots that shoot, after everybody has moved.
    fn end_moves<R: Rule>(&mut self, stage: &mut Stage<R>, fire: &mut Fire) {
        session::suffer(stage, fire, &mut self.hero);
        fire.pass(stage, &mut self.hero);
        fire.ends().for_each(|way| stage.end_ball(&way));
    }

    /// Lets the bots shoot at the end of a frame.
    fn end_frame<R: Rule>(&mut self, stage: &mut Stage<R>, fire: &mut Fire) {
        fire.shots(stage, &mut self.hero);
        fire.ends().for_each(|way| stage.end_ball(&way));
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

/// Numbers that are written down of its turn at each look.
const TURNS: usize = 5;

/// Numbers that are written down of the eyes at each look.
const EYES: usize = 3;

/// What happened while somebody watched, like the parts of a [`Scene`] with the same names.
#[derive(Default)]
pub(crate) struct Film {
    /// Where the bots are.
    pub(crate) tracks: Vec<Vec<f32>>,
    /// How they are turned.
    pub(crate) turns: Vec<Vec<f32>>,
    /// Where the eyes of a player are who moves.
    pub(crate) player: Vec<f32>,
    /// What the bots press.
    pub(crate) keys: Vec<Vec<Option<Press>>>,
    /// Where the camera of the player is after the first frame, measured from the eyes, and how it is turned, if the game was asked.
    pub(crate) seat: Option<[[f32; 3]; 2]>,
    /// Where the eyes of the player are first, if a teleporter takes them away from the spawn point at once.
    pub(crate) arrival: Option<[f32; 3]>,
}

impl Film {
    /// Begins a film of some bots, in which each of them presses something for about so many frames.
    pub(crate) fn new(bots: usize, frames: usize) -> Self {
        Self {
            tracks: vec![Vec::new(); bots],
            turns: vec![Vec::new(); bots],
            player: Vec::new(),
            keys: (0..bots).map(|_| Vec::with_capacity(frames)).collect(),
            seat: None,
            arrival: None,
        }
    }
}

/// Writes down how a bot is turned, if somebody can see that.
pub(crate) fn note_turn(turn: Option<[f32; TURNS]>, turns: &mut Vec<f32>) {
    turns.extend(turn.unwrap_or_else(|| posture(Rotation::default(), 1.0)));
}

/// Plays all bots for some real seconds, and tells how each block of the map has changed. Bots that wait for the first hit get one.
fn watch<R: Rule>(
    mut stage: Stage<R>,
    mut guest: Option<Guest>,
    walls: [&Obstacles; 2],
    wish: &Wish,
    speed: f64,
) -> (Film, Vec<Vec<BlockChange>>) {
    let pictures = (wish.time * speed / PHYSICS.clock.frame).round() as usize;
    let looks = pictures.div_ceil(SIMULATION.scene.every);
    let (beat, apart) = (stage.beat, stage.frames());
    let every = SIMULATION.scene.every * apart;
    let slots = || stage.slots.iter();
    let mut tracks: Vec<_> = slots().map(|_| Vec::with_capacity(looks * SEEN)).collect();
    let mut turns: Vec<_> = slots().map(|_| Vec::with_capacity(looks * TURNS)).collect();
    let mut keys: Vec<_> = slots().map(|_| Vec::with_capacity(pictures)).collect();
    if let Some(guest) = &mut guest {
        guest.track.reserve(looks * EYES);
    }
    let mut changes: Vec<Vec<BlockChange>> = Vec::new();
    let mut fire = Fire::new(walls, stage.slots.len(), beat);
    let life = wish.life.map(|life| life * speed);
    let start = guest.as_ref().map(|guest| guest.hero.middle());
    if let Some(guest) = &mut guest {
        stage.meet(&mut guest.hero, Came::Appears, 0.0);
        stage.face(&guest.hero);
        stage.admit(&guest.hero);
    }
    let arrival = guest
        .as_ref()
        .filter(|guest| Some(guest.hero.middle()) != start)
        .map(|guest| numbers(guest.hero.eyes()));
    for frame in 0..pictures * apart {
        let now = frame as f64 * beat;
        stage.fill(
            now,
            &mut Guard {
                hero: guest.as_mut().map(|guest| &mut guest.hero),
                fire: &mut fire,
            },
        );
        if let Some(guest) = guest.as_mut().filter(|_| frame > 0) {
            guest.end_frame(&mut stage, &mut fire);
        }
        stage.glide_on();
        if frame.is_multiple_of(every) {
            for ((slot, track), turns) in stage.slots.iter().zip(&mut tracks).zip(&mut turns) {
                let bot = slot.bot.as_ref().filter(|bot| !bot.shell.is_hidden);
                note_turn(bot.and_then(|bot| bot.actor.posture()), turns);
                let place = bot.map(|bot| (bot.dress() as f32, bot.actor.seen()));
                let (kind, (middle, size)) = place.unwrap_or((-1.0, Default::default()));
                track.push(kind);
                track.extend(numbers(middle));
                track.extend(size.map(|part| part as f32));
            }
            guest.iter_mut().for_each(Guest::note);
            let moment = frame / every;
            for BlockNews { number, state } in stage.blocks() {
                changes.resize_with(changes.len().max(number + 1), Vec::new);
                changes[number].push(BlockChange { moment, state });
            }
        }
        if let Some(guest) = guest.as_mut().filter(|_| frame == 0) {
            let before = -beat;
            guest.step(&mut stage, &mut fire, before);
            Guard {
                hero: Some(&mut guest.hero),
                fire: &mut fire,
            }
            .act(&mut stage, before);
        }
        stage.wake(now, SIMULATION.scene.wake * speed);
        stage.open(now + beat);
        stage.glide();
        stage.grow(now);
        if let Some(guest) = &mut guest {
            guest.step(&mut stage, &mut fire, now);
        }
        stage.step(
            now,
            life,
            &mut Guard {
                hero: guest.as_mut().map(|guest| &mut guest.hero),
                fire: &mut fire,
            },
        );
        stage.end_moves();
        if let Some(guest) = &mut guest {
            guest.end_moves(&mut stage, &mut fire);
        }
        stage.blows.clear();
        if frame.is_multiple_of(apart) {
            for (slot, keys) in stage.slots.iter().zip(&mut keys) {
                keys.push(slot.bot.as_ref().and_then(|bot| bot.actor.press(now)));
            }
        }
    }
    let film = Film {
        tracks,
        turns,
        player: guest.map(Guest::finish).unwrap_or_default(),
        keys,
        seat: None,
        arrival,
    };
    (film, changes)
}

#[cfg(test)]
mod tests;
