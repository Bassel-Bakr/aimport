//! Shows a scenario to somebody who watches it for a while, or who plays it (docs/app.md).
//!
//! The map, the eyes of the player and the places of all bots are written down as plain numbers. Lengths are
//! in centimetres, x leads ahead, y to the right and z up. All chance comes from a seed.

use serde::Serialize;

use crate::distances::{FRAME, SPREAD, draw};
use crate::heights::dice::Dice;
use crate::model::map::{Effect, GRAVITY, Map, Obstacles, Spawn, Surface};
use crate::model::profiles::{Bot, Gun, Pattern, Player, Shape};
use crate::model::space::{Point, hull};
use crate::model::{BotKind, Bots, Order, Scenario};
use crate::session::{self, Fire, Talk};
use crate::walls::Rule;
use crate::zones::above_floor;
use crate::zones::actor::{Actor, Manner, Manners, Role};
use crate::zones::crowd::Blocker;
use crate::zones::hero::{Hero, Keys, Stand};

/// Real seconds after which a bot that waits for the first hit gets it if nobody plays.
const WAKE: f64 = 1.0;

/// Number of frames from one moment that is written down to the next.
const EVERY: usize = 2;

/// Shortest way in centimetres, to the side or up, that counts as a movement of the player.
const MOVED: f64 = 1.0;

/// Number of places that are tried for a bot until one is free.
const TRIES: u64 = 30;

/// Slowest speed of a game that is played.
const SLOWEST: f64 = 0.01;

/// Most bodies of a map whose sides are written down.
const MOST_BODIES: usize = 20_000;

/// What somebody wants to see of a scenario, in real seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wish {
    /// For how many seconds it is played.
    pub time: f64,
    /// Seconds after which each bot dies that is still alive, if somebody kills them.
    pub life: Option<f64>,
    /// The number from which all chance comes.
    pub seed: u64,
}

/// What somebody does with a scenario.
pub enum Show<'a> {
    /// Watches it for a while.
    Watch(Wish),
    /// Plays it.
    Play {
        /// The number from which all chance comes.
        seed: u64,
        /// Takes what happened, and gives what the player does next.
        talk: &'a mut Talk<'a>,
    },
}

/// A scenario that has been played.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Scene {
    /// What is solid or visible in the map.
    pub solids: Vec<Thing>,
    /// The zones of the map.
    pub zones: Vec<Thing>,
    /// The eyes of the player.
    pub eyes: [f32; 3],
    /// Where the player looks first.
    pub ahead: [f32; 3],
    /// The kinds of bots.
    pub bots: Vec<Cast>,
    /// The weapon in the hand of the player, if it is known.
    pub arms: Option<Arms>,
    /// Real seconds until the run ends, if it does.
    pub time_limit: Option<f64>,
    /// Kills that end the run, if any number does.
    pub kill_limit: Option<f64>,
    /// How many moments of each real second are written down.
    pub rate: f64,
    /// For each bot that can be there at the same time, what it is and where, six numbers for each moment: the
    /// number of its kind, or -1 while there is none, its middle, and how wide and how high it is, as multiples
    /// of what its kind is.
    pub tracks: Vec<Vec<f32>>,
    /// The eyes of the player, three numbers for each moment, if the scenario moves a player who touches no key.
    pub player: Vec<f32>,
}

/// Something in the map.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Thing {
    /// What it does: `wall`, `glass`, `clip`, `shots`, `scenery`, `hurt`, `move` or `throw`.
    pub kind: &'static str,
    /// Its flat sides, each with its corners in their order.
    pub sides: Vec<Vec<[f32; 3]>>,
}

/// A weapon as far as somebody can play with it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Arms {
    /// Its name.
    pub name: String,
    /// The damage of each bullet to the body and to the head.
    pub damage: [f64; 2],
    /// The bullets of a shot.
    pub bullets: f64,
    /// Real seconds from one shot to the next.
    pub interval: f64,
    /// Whether it goes on shooting while the button is held.
    pub is_automatic: bool,
    /// Largest angle in degrees between the crosshair and a bullet.
    pub spread: f64,
    /// How far bullets reach, if that is limited.
    pub reach: Option<f64>,
    /// What it shoots, if a shot does not hit at once.
    pub projectile: Option<Bullet>,
}

/// What flies out of a weapon, with real seconds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Bullet {
    /// Its speed.
    pub speed: f64,
    /// The speed down that it gains in a second.
    pub gravity: f64,
    /// Its radius.
    pub radius: f64,
    /// The radius of its explosion when it hits a bot, or 0.
    pub blast: f64,
}

/// A kind of bot.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cast {
    /// Its name.
    pub name: String,
    /// Its shape: `sphere`, `cylinder` or `box`.
    pub shape: &'static str,
    /// Its radius, or half its width.
    pub radius: f32,
    /// Its height.
    pub height: f32,
    /// The radius of its head and how high the middle of that is above the middle of the body, if it has one.
    pub head: Option<[f32; 2]>,
    /// Whether it is no target and only helps the others.
    pub is_helper: bool,
    /// Its health.
    pub health: f64,
    /// Whether nothing takes health away.
    pub is_invincible: bool,
    /// Whether hits on the body do nothing.
    pub only_headshots: bool,
    /// Whether it does not move before the first hit.
    pub waits: bool,
}

/// Shows a scenario whose game treats bots in its own way with each pattern.
pub(crate) async fn perform<R: Rule>(
    scenario: &Scenario,
    show: Show<'_>,
    manner: impl Fn(&Bot, Option<&Pattern>) -> Manner<R>,
) -> Scene {
    let empty = Map::default();
    let map = scenario.geometry.as_ref().map_or(&empty, |map| &map.value);
    let obstacles = map.obstacles();
    let bots = &scenario.bots.value;
    let player = scenario.player.as_ref().map(|player| &player.value);
    let speed = scenario.time_scale.value.max(SLOWEST);
    let roles = bots.kinds.iter();
    let roles = roles.map(|kind| Role::new(kind, &bots.kinds, map, &obstacles));
    let roles: Vec<_> = roles.collect();
    let spawn = first_spawn(scenario, map, &obstacles);
    let stand = player.zip(spawn.as_ref());
    let stand = stand.map(|(player, spawn)| Stand::new(&player.character, spawn, map, &obstacles));
    let screens = map.screens();
    let (tracks, player_track) = match show {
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
        time_limit: (!is_endless).then_some(scenario.time_limit.value),
        kill_limit: scenario.kill_limit.value,
        rate: speed / (EVERY as f64 * FRAME),
        tracks,
        player: player_track,
    }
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

/// Returns a place as numbers with one digit after the point.
pub(crate) fn numbers(point: Point) -> [f32; 3] {
    point
        .axes()
        .map(|part| ((part * 10.0).round() / 10.0) as f32)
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
    let things = map.solids.iter().map(|solid| Thing {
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
    things.take(MOST_BODIES).collect()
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

/// Chooses which bot appears next.
struct Choice<'a> {
    /// The bots.
    bots: &'a Bots,
    /// The numbers of the kinds, as often as each of them is there.
    list: Vec<usize>,
    /// How many have been chosen in turn.
    count: usize,
}

impl<'a> Choice<'a> {
    /// Begins with the first one.
    fn new(bots: &'a Bots) -> Self {
        let kinds = bots.kinds.iter().enumerate();
        let list = kinds.flat_map(|(index, kind)| {
            let copies = kind.weight.round().max(1.0) as usize;
            std::iter::repeat_n(index, copies)
        });
        Self {
            bots,
            list: list.collect(),
            count: 0,
        }
    }

    /// Returns the number of the kind that appears at one of the places of the list.
    fn next(&mut self, slot: usize, dice: &mut Dice) -> usize {
        match self.bots.order {
            Order::Fixed => self.list[slot % self.list.len()],
            Order::InTurn => {
                self.count += 1;
                (self.count - 1) % self.bots.kinds.len()
            }
            Order::Random => {
                let kinds = &self.bots.kinds;
                let total: f64 = kinds.iter().map(|kind| kind.weight).sum();
                let mut left = dice.roll() * total;
                let chosen = kinds.iter().position(|kind| {
                    left -= kind.weight;
                    left < 0.0
                });
                chosen.unwrap_or_default()
            }
        }
    }
}

/// A bot that is there.
pub(crate) struct Living<'a, R> {
    /// Its number among all that have appeared.
    pub number: u64,
    /// The number of its kind.
    pub kind: usize,
    /// When it appeared.
    born: f64,
    /// Whether it has got the first hit, or needs none.
    is_awake: bool,
    /// The bot.
    pub actor: Actor<'a, R>,
}

/// A place in the list of the bots that are there at the same time.
pub(crate) struct Slot<'a, R> {
    /// The bot, if there is one.
    pub bot: Option<Living<'a, R>>,
    /// When the next one appears.
    next: f64,
}

/// Lets bots appear, live and die. All times are those of the game.
pub(crate) struct Stage<'a, R> {
    /// The bots.
    bots: &'a Bots,
    /// Each kind in its room, if there is a place for it.
    roles: &'a [Option<Role<'a>>],
    /// How the game treats them.
    manners: Manners<'a, R>,
    /// Whether bots may wait for the first hit.
    can_wait: bool,
    /// Which one appears next.
    choice: Choice<'a>,
    /// The chance for the choice.
    dice: Dice,
    /// The chance for the delays.
    delays: Dice,
    /// The number from which the chance of each bot comes.
    seed: u64,
    /// How many bots have appeared.
    count: u64,
    /// The bots that are there at the same time.
    pub slots: Vec<Slot<'a, R>>,
}

impl<'a, R: Rule> Stage<'a, R> {
    /// Returns an empty stage. The seed decides about all chance.
    fn new(
        bots: &'a Bots,
        roles: &'a [Option<Role<'a>>],
        manners: Manners<'a, R>,
        seed: u64,
        can_wait: bool,
    ) -> Self {
        let mut all = Dice(seed.wrapping_mul(SPREAD));
        let mut next = || all.roll().to_bits();
        let count = if bots.kinds.is_empty() {
            0
        } else {
            bots.count.max(1)
        };
        let slots = (0..count).map(|_| Slot {
            bot: None,
            next: 0.0,
        });
        Self {
            bots,
            roles,
            manners,
            can_wait,
            choice: Choice::new(bots),
            dice: Dice(next()),
            delays: Dice(next()),
            seed: next(),
            count: 0,
            slots: slots.collect(),
        }
    }

    /// Lets all bots appear for which it is time.
    pub fn fill(&mut self, now: f64) {
        let is_empty = self.slots.iter().all(|slot| slot.bot.is_none());
        for index in 0..self.slots.len() {
            let slot = &self.slots[index];
            let is_due = slot.bot.is_none() && now >= slot.next;
            if is_due && (!self.bots.together || is_empty) {
                self.slots[index].bot = self.cast(index, now);
            }
        }
    }

    /// Lets a bot appear at one of the places of the list, away from the others if that is possible.
    fn cast(&mut self, index: usize, now: f64) -> Option<Living<'a, R>> {
        let kind = self.choice.next(index, &mut self.dice);
        let role = self.roles[kind].as_ref()?;
        self.count += 1;
        let first = self.seed.wrapping_add(self.count.wrapping_mul(TRIES));
        let mut actors = (0..TRIES).map(|number| {
            let seed = first.wrapping_add(number);
            Actor::new(role, seed, self.manners, self.can_wait)
        });
        let mut last = actors.next()?;
        while !is_free(role.bot, &last, &self.slots) {
            let Some(next) = actors.next() else {
                break;
            };
            last = next;
        }
        Some(Living {
            number: self.count,
            kind,
            born: now,
            is_awake: !self.can_wait,
            actor: last,
        })
    }

    /// Tells all bots where the middle of the player is.
    pub fn face(&mut self, player: Point) {
        let bots = self.slots.iter_mut().filter_map(|slot| slot.bot.as_mut());
        bots.for_each(|bot| bot.actor.face(player));
    }

    /// Lets all bots live for a frame. They may die after a time.
    pub fn step(&mut self, now: f64, life: Option<f64>) {
        for index in 0..self.slots.len() {
            let others = self.others(index);
            let Some(living) = &mut self.slots[index].bot else {
                continue;
            };
            living.actor.meet(others.into_iter());
            let age = now - living.born;
            let is_dead = living.actor.step(age);
            if is_dead || life.is_some_and(|life| age >= life) {
                self.remove(index, now);
            }
        }
    }

    /// Returns what a bot shoots with, if it does.
    pub fn gun(&self, living: &Living<R>) -> Option<&'a Gun> {
        let bot = self.bots.kinds[living.kind].profile.as_ref()?;
        bot.value.gun.as_ref().map(|gun| &gun.value)
    }

    /// Returns the bodies of all bots that block others, except for one of them.
    fn others(&self, index: usize) -> Vec<Blocker> {
        let slots = self.slots.iter().enumerate();
        let others = slots.filter(|(other, _)| *other != index);
        let bots = others.filter_map(|(_, slot)| slot.bot.as_ref());
        bots.filter_map(|bot| bot.actor.blocker()).collect()
    }

    /// Lets a shot without damage hit each bot that has been there for some time.
    fn wake(&mut self, now: f64, time: f64) {
        for slot in &mut self.slots {
            let bots = slot.bot.iter_mut();
            for living in bots.filter(|living| !living.is_awake && now - living.born >= time) {
                living.is_awake = true;
                living.actor.hit(0.0, now - living.born);
            }
        }
    }

    /// Lets a shot hit the bot with a number, if that is still there.
    pub fn hit(&mut self, index: usize, number: u64, damage: f64, now: f64) {
        let slot = self.slots.get_mut(index);
        let living = slot.and_then(|slot| slot.bot.as_mut());
        let living = living.filter(|living| living.number == number);
        if living.is_some_and(|living| living.actor.hit(damage, now - living.born)) {
            self.remove(index, now);
        }
    }

    /// Takes a bot away that died, and decides when the next one appears.
    fn remove(&mut self, index: usize, now: f64) {
        let slot = &mut self.slots[index];
        let Some(living) = slot.bot.take() else {
            return;
        };
        let bot = self.bots.kinds[living.kind].profile.as_ref();
        let delay = bot.map(|bot| bot.value.respawn_delay).unwrap_or_default();
        slot.next = now + draw(delay, &mut self.delays);
    }
}

/// Tells whether a bot is far enough from all others.
fn is_free<R: Rule>(bot: &Bot, actor: &Actor<R>, slots: &[Slot<R>]) -> bool {
    let place = actor.middle();
    let least = bot.free_radius.max(bot.character.hitbox.radius);
    let is_outside = |way: Point| match bot.free_box {
        Some([x, y, z]) => way.x.abs() >= x || way.y.abs() >= y || way.z.abs() >= z,
        None => way.length() >= least,
    };
    let mut others = slots.iter().filter_map(|slot| slot.bot.as_ref());
    others.all(|other| is_outside(other.actor.middle() - place))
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
        fire.step(stage, &mut self.hero, now);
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

/// Plays all bots for some real seconds, and returns where they are, and where the eyes of a player are who moves.
/// Bots that wait for the first hit get one.
fn watch<R: Rule>(
    mut stage: Stage<R>,
    mut guest: Option<Guest>,
    screens: &Obstacles,
    wish: &Wish,
    speed: f64,
) -> (Vec<Vec<f32>>, Vec<f32>) {
    let mut tracks = vec![Vec::new(); stage.slots.len()];
    let mut fire = Fire::new(screens, stage.slots.len());
    let life = wish.life.map(|life| life * speed);
    for frame in 0..(wish.time * speed / FRAME).round() as usize {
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
    }
    (tracks, guest.map(Guest::finish).unwrap_or_default())
}

/// Tests for the player of scenarios.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Sourced;
    use crate::model::map::Launch;
    use crate::model::profiles::Range;
    use crate::walls::Turning;

    /// Count of the numbers of a track for each moment.
    const NUMBERS: usize = 6;
    use crate::zones::actor::Height;
    use crate::zones::tests::{map, runner};

    /// Returns a scenario with some bots of the same behaviour that wait half a second before they appear
    /// again.
    fn scenario(count: i32, names: &[&str], order: Order) -> Scenario {
        let mut place = map(&[]);
        place.spawn_groups[0].bots = names.iter().map(|name| (*name).to_owned()).collect();
        place.spawn_groups[0].areas[0].size = Point::new(0.0, 4000.0, 0.0);
        let mut bot = runner();
        bot.respawn_delay = Range::new(0.5, 0.5);
        let kinds = names.iter().map(|name| BotKind {
            name: (*name).to_owned(),
            weight: 1.0,
            profile: Some(Sourced::unsourced(bot.clone())),
        });
        Scenario {
            time_scale: Sourced::unsourced(1.0),
            geometry: Some(Sourced::unsourced(place)),
            bots: Sourced::unsourced(Bots {
                count,
                kinds: kinds.collect(),
                order,
                together: false,
            }),
            ..Scenario::default()
        }
    }

    /// Plays a scenario by the rules of KovaaKs.
    fn watch(scenario: &Scenario, time: f64, life: Option<f64>) -> Scene {
        let wish = Wish {
            time,
            life,
            seed: 1,
        };
        let run = perform(scenario, Show::Watch(wish), |bot, _| Manner {
            turns: Turning::pair(None, bot.character.movement.speed),
            height: Height::Stopped,
            sweep: None,
            growth: None,
        });
        session::finish(run).expect("nobody plays it")
    }

    /// Returns the numbers of the kinds that a track shows after each other, with -1 for none.
    fn kinds(track: &[f32]) -> Vec<f32> {
        let mut kinds: Vec<_> = track.iter().step_by(NUMBERS).copied().collect();
        kinds.dedup();
        kinds
    }

    /// Bots stay until they are killed, and the next one appears after the delay.
    #[test]
    fn bots_die_and_appear_again() {
        let scenario = scenario(1, &["Bot"], Order::Fixed);
        let calm = watch(&scenario, 3.0, None);
        assert_eq!(kinds(&calm.tracks[0]), [0.0]);
        assert_eq!(calm.tracks[0].len(), NUMBERS * 90);
        let shot = watch(&scenario, 3.0, Some(1.0));
        assert_eq!(kinds(&shot.tracks[0]), [0.0, -1.0, 0.0, -1.0]);
        let gone = shot.tracks[0]
            .iter()
            .step_by(NUMBERS)
            .position(|kind| *kind < 0.0);
        let gone = gone.expect("the bot dies") as f64 / shot.rate;
        assert!((gone - 1.0).abs() < 0.05, "{gone}");
    }

    /// A bot that waits for the first hit gets one after a second, or none is needed because bots die.
    #[test]
    fn hits_wake_bots() {
        let mut scenario = scenario(1, &["Bot"], Order::Fixed);
        let bot = scenario.bots.value.kinds[0].profile.as_mut();
        bot.expect("the bot is known").value.waits = true;
        let way = |scene: &Scene| scene.tracks[0][NUMBERS * 20 + 1] - scene.tracks[0][1];
        assert_eq!(way(&watch(&scenario, 1.0, None)), 0.0);
        let late = watch(&scenario, 2.0, None);
        assert!(late.tracks[0][NUMBERS * 50 + 1] - late.tracks[0][1] > 100.0);
        assert!(way(&watch(&scenario, 1.0, Some(5.0))) > 100.0);
    }

    /// Bots can come in turn, and each place of the list can have its own bot.
    #[test]
    fn bots_come_in_their_order() {
        let turns = watch(&scenario(1, &["A", "B"], Order::InTurn), 3.0, Some(0.5));
        assert_eq!(kinds(&turns.tracks[0]), [0.0, -1.0, 1.0, -1.0, 0.0, -1.0]);
        let fixed = watch(&scenario(2, &["A", "B"], Order::Fixed), 2.0, Some(0.5));
        assert_eq!(kinds(&fixed.tracks[0]), [0.0, -1.0, 0.0, -1.0]);
        assert_eq!(kinds(&fixed.tracks[1]), [1.0, -1.0, 1.0, -1.0]);
    }

    /// Bots that need room around them do not appear next to each other.
    #[test]
    fn bots_appear_apart() {
        let mut scenario = scenario(3, &["Bot"], Order::Fixed);
        let bot = scenario.bots.value.kinds[0].profile.as_mut();
        bot.expect("the bot is known").value.free_radius = 600.0;
        let scene = watch(&scenario, 0.1, None);
        let places: Vec<_> = scene.tracks.iter().map(|track| track[2]).collect();
        for (index, place) in places.iter().enumerate() {
            let mut others = places[..index].iter();
            assert!(
                others.all(|other| (other - place).abs() >= 600.0),
                "{places:?}"
            );
        }
    }

    /// Bots with a box around them can appear near each other if they are outside in one direction.
    #[test]
    fn boxes_keep_bots_apart() {
        for (width, is_apart) in [(600.0, true), (0.0, false)] {
            let mut scenario = scenario(3, &["Bot"], Order::Fixed);
            let bot = scenario.bots.value.kinds[0].profile.as_mut();
            let bot = &mut bot.expect("the bot is known").value;
            bot.free_radius = 5000.0;
            bot.free_box = Some([5000.0, width, 5000.0]);
            bot.character.hitbox.radius = 0.0;
            let scene = watch(&scenario, 0.1, None);
            let mut places: Vec<_> = scene.tracks.iter().map(|track| track[2]).collect();
            places.sort_by(f32::total_cmp);
            let gaps = places.windows(2).map(|pair| pair[1] - pair[0]);
            let least = gaps.fold(f32::INFINITY, f32::min);
            assert_eq!(least >= 600.0, is_apart, "{places:?}");
        }
    }

    /// A slow game shows the same moments in more real seconds.
    #[test]
    fn slow_games_look_slow() {
        let mut scenario = scenario(1, &["Bot"], Order::Fixed);
        let normal = watch(&scenario, 2.0, None);
        scenario.time_scale.value = 0.5;
        let slow = watch(&scenario, 4.0, None);
        assert_eq!(slow.rate, normal.rate / 2.0);
        assert_eq!(slow.tracks, normal.tracks);
    }

    /// Bots that run to the same place push each other aside there if they block each other, and else meet in it.
    #[test]
    fn bots_block_each_other() {
        for blocks in [true, false] {
            let mut scenario = scenario(3, &["Bot"], Order::Fixed);
            let bot = scenario.bots.value.kinds[0].profile.as_mut();
            bot.expect("the bot is known").value.blocks = blocks;
            let scene = watch(&scenario, 6.0, None);
            let places = scene.tracks.iter().map(|track| {
                let last = &track[track.len() - NUMBERS..];
                [f64::from(last[1]), f64::from(last[2])]
            });
            let places: Vec<_> = places.collect();
            let far = |one: usize, other: usize| {
                let way = [0, 1].map(|axis| places[one][axis] - places[other][axis]);
                way[0].hypot(way[1])
            };
            let least = far(0, 1).min(far(0, 2)).min(far(1, 2));
            assert_eq!(least > 98.0, blocks, "{places:?}");
        }
    }

    /// A launch pad moves a player who touches no key, and nobody else moves without one.
    #[test]
    fn scenarios_move_the_player() {
        let launch = Effect::Launch(Launch {
            way: Point::new(0.0, 1.0, 0.0),
            speed: Range::new(300.0, 300.0),
        });
        for zones in [&[][..], &[(Point::new(3000.0, 0.0, 50.0), launch)]] {
            let mut scenario = scenario(1, &["Bot"], Order::Fixed);
            let map = scenario.geometry.as_mut().expect("there is a map");
            map.value.zones = crate::zones::tests::map(zones).zones;
            let mut character = runner().character;
            character.movement.speed = 0.0;
            character.movement.friction = 0.0;
            character.movement.gravity = 1.0;
            scenario.player = Some(Sourced::unsourced(Player {
                character,
                weapons: Vec::new(),
                clear_view: None,
            }));
            let scene = watch(&scenario, 2.0, None);
            assert_eq!(scene.player.is_empty(), zones.is_empty());
            if let [.., x, y, _] = scene.player[..] {
                assert_eq!(scene.player.len(), scene.tracks[0].len() / NUMBERS * 3);
                assert!(
                    (x - 3000.0).abs() < 1.0 && (550.0..650.0).contains(&y),
                    "{x} {y}"
                );
            }
        }
    }

    /// The map and the bots are written down as they are.
    #[test]
    fn maps_and_bots_are_written_down() {
        let scene = watch(&scenario(1, &["Bot"], Order::Fixed), 0.1, None);
        assert_eq!(scene.eyes, [3000.0, 0.0, 50.0]);
        assert_eq!(scene.ahead, [1.0, 0.0, 0.0]);
        assert_eq!(scene.solids.len(), 1);
        assert_eq!(scene.solids[0].kind, "wall");
        assert_eq!(scene.solids[0].sides.len(), 6);
        assert!(scene.solids[0].sides.iter().all(|side| side.len() == 4));
        assert_eq!(scene.bots[0].radius, 50.0);
        assert!(!scene.bots[0].is_helper);
    }
}
