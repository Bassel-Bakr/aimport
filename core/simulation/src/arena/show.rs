//! Shows a run of the arena to somebody who watches it for a while, or who plays it (docs/app.md).

use super::being::Being;
use super::fate::Blow;
use super::{Arena, Stage, tale};
use crate::SIMULATION;
use crate::course::Course;
use crate::scene::{Film, describe, note_turn};
use crate::stage::{numbers, posture};
use crate::zones::figure::hands::{Grips, Wish as Hold};
use crate::zones::pilot::Held;
use contracts::run::{Key, Seen, Strike, Stroke, Talk, Turn, View};
use contracts::scenario::Scenario;
use contracts::scenario::profiles::{Half, Shape};
use contracts::scene::{Press, Scene, Show, Wish};
use geometry::space::Point;
use physics::PHYSICS;

/// Shows a scenario on its stage.
pub async fn perform(scenario: &Scenario, show: Show<'_>, stage: Stage<'_>) -> Scene {
    let (film, lacks_poses) = match show {
        Show::Watch(wish) => {
            let mut arena = Arena::new(stage, wish.seed);
            if wish.is_uneven {
                arena.run_unevenly(wish.seed);
            }
            (watch(&mut arena, &wish), arena.lacks_poses())
        }
        Show::Play { seed, talk } => {
            let mut arena = Arena::new(stage, seed);
            arena.run_unevenly(seed);
            host(&mut arena, talk).await;
            (Film::default(), arena.lacks_poses())
        }
    };
    let unplayed = lacks_poses.then(|| SIMULATION.arena_skins.unplayed.clone());
    let fields = scenario.field_of_view.value;
    let mut scene = Scene {
        fields: fields.map(|range| [range.min, range.max].map(|field| field as f32)),
        ..describe(scenario, film)
    };
    scene.unplayed.extend(unplayed);
    scene
}

/// Returns a key as a part of a direction, where the first half is the one below 0.
fn half(key: f64) -> Option<Half> {
    match key {
        key if key < 0.0 => Some(Half::There),
        key if key > 0.0 => Some(Half::Back),
        _ => None,
    }
}

impl Being<'_> {
    /// Tells whether somebody can see it.
    fn shows(&self) -> bool {
        !self.has_left && !self.figure.is_hidden()
    }

    /// Returns where its body without its head is, and how wide and how high that is, as multiples of what is written for it.
    fn looks(&self) -> (Point, [f32; 2]) {
        let [_, height] = self.figure.size();
        let trunk = self.member.kind.sizes.trunk;
        let part = if trunk > 0.0 { height / trunk } else { 1.0 };
        let [width, tall] = self.figure.scale();
        (self.figure.trunk(), [width as f32, (tall * part) as f32])
    }

    /// Returns how the shape that somebody sees of it is turned (`Scene::turns`), if somebody can see that because it is a box or leans.
    fn posture(&self) -> Option<[f32; 5]> {
        let is_box = self.figure.kind.character().hitbox.shape == Shape::Box;
        (is_box || self.figure.is_aslant()).then(|| posture(self.figure.turn(), 1.0))
    }

    /// Returns what it presses.
    fn press(&self) -> Option<Press> {
        let Held { ways, .. } = self.figure.mind.held();
        let [ahead, aside] = ways;
        let [crouches, jumps] = self.figure.wanted();
        self.shows().then(|| Press {
            sideways: half(aside),
            forward: half(-ahead),
            jumps,
            crouches,
        })
    }

    /// Describes it for somebody who plays.
    pub(crate) fn seen_by_player(&self) -> Option<Seen> {
        let kind = self.member.role.filter(|_| self.shows())?;
        let (middle, size) = self.looks();
        Some(Seen {
            number: self.lives.deaths.into(),
            kind,
            place: numbers(middle),
            size,
            turn: self.posture(),
            health: self.health.left as f32,
        })
    }

    /// Writes down its kind, its place and its size, and how it is turned.
    fn note(&self, track: &mut Vec<f32>, turns: &mut Vec<f32>) {
        let kind = self.member.role.filter(|_| self.shows());
        let (middle, size) = kind.map(|_| self.looks()).unwrap_or_default();
        track.extend([kind.map_or(-1.0, |kind| kind as f32)]);
        track.extend(numbers(middle));
        track.extend(size);
        note_turn(kind.and_then(|_| self.posture()), turns);
    }
}

impl Arena<'_> {
    /// Returns the bots at each place of the list.
    pub(crate) fn bots(&self) -> impl Iterator<Item = &Being<'_>> {
        self.all.iter().filter(|being| being.wits.is_some())
    }

    /// Plays until a time of the game, a picture later, and returns how many of the player's seconds that takes. In each frame, he wants what is
    /// asked for then, after the strokes that this adds. The speed of the game can change from one frame to the next.
    fn pass(&mut self, end: f64, mut wish: impl FnMut(&mut Vec<Stroke>) -> Hold) -> f64 {
        let spent = PHYSICS.clock.frame / self.speed();
        while !self.is_over && self.time + self.usual_beat() / 2.0 < end {
            let wish = wish(&mut self.strokes);
            self.frame(&wish);
        }
        spent
    }

    /// Returns how many frames there are in the pictures that begin before a time of the player, if his clock is at another one now and the
    /// speed of the game stays as it is.
    fn frames_until(&self, spent: f64, end: f64) -> usize {
        let picture = PHYSICS.clock.frame / self.speed();
        let begins = std::iter::successors(Some(spent), |begin| Some(begin + picture));
        let frames = (PHYSICS.clock.frame / self.usual_beat()).round() as usize;
        begins.take_while(|begin| *begin < end).count() * frames
    }

    /// Returns the wish of a player who touches nothing.
    fn rest(&self) -> Hold {
        let view = self
            .player
            .map(|player| self.all[player].figure.mind.view());
        let [yaw, pitch, _] = view.unwrap_or_default();
        Hold {
            view: [yaw, pitch],
            ..Hold::default()
        }
    }

    /// Hurts bots that wait until something does, after they have waited for a while, and kills those that have lived for so many seconds of
    /// the player, whatever time of its own a bot has.
    fn nudge(&mut self, life: Option<f64>) {
        let speed = self.speed();
        let (wait, life) = (SIMULATION.scene.wake * speed, life.map(|life| life * speed));
        for index in 0..self.all.len() {
            let being = &self.all[index];
            if being.wits.is_none() || !being.shows() || !being.health.is_alive() {
                continue;
            }
            let age = being.figure.age(self.time_of(index));
            let lived = age / being.pace;
            if life.is_some_and(|life| lived >= life) {
                self.fall(index);
            } else if age >= wait && being.waits() {
                self.hurt(index, &Blow::still(0.0, self.player));
            }
        }
    }

    /// Returns what the camera of the player shows if his screen shows so many degrees without sights. Sights slow his mouse down by the
    /// same part by which they make everything larger, which is what the game does unless he changes that (`AutoScaleZoomSens`,
    /// 0x141094650). The key for them slows it down with a weapon that has none, too (0x14108a440).
    pub(crate) fn shown(&self, index: usize, field: f64) -> View {
        let being = &self.all[index];
        let [zoom, pace] =
            [being.arms.zoom(field), being.arms.steer(field)].map(|part| part as f32);
        View {
            place: numbers(self.camera(index)),
            turns: being.figure.camera().map(|angle| angle as f32),
            zoom,
            pace,
        }
    }

    /// Returns where the camera of the player is, measured from the eyes, and how it is turned.
    fn seat(&self) -> Option<[[f32; 3]; 2]> {
        let index = self.player?;
        let being = &self.all[index];
        let place = self.camera(index) - being.figure.eyes();
        Some([
            numbers(place),
            being.figure.camera().map(|angle| angle as f32),
        ])
    }

    /// Returns a hit of the player as others know it, if it was one at a bot.
    pub(crate) fn told(&self, strike: &tale::Strike) -> Option<Strike> {
        self.all[strike.victim].wits.as_ref()?;
        let before = self.all[..strike.victim].iter();
        Some(Strike {
            slot: before.filter(|being| being.wits.is_some()).count(),
            number: strike.deaths.into(),
            damage: strike.damage as f32,
            is_head: strike.is_head,
            is_kill: strike.is_kill,
        })
    }

    /// Lets the shots of the player hit bots that are still there.
    fn take(&mut self, turn: &Turn) {
        for hit in turn.hits.iter().filter(|hit| hit.damage >= 0.0) {
            let bots = self.all.iter().enumerate();
            let mut bots = bots
                .filter(|(_, being)| being.wits.is_some())
                .skip(hit.slot);
            let found = bots
                .next()
                .filter(|(_, being)| being.shows() && u64::from(being.lives.deaths) == hit.number);
            if let Some((index, _)) = found {
                self.hurt(index, &Blow::still(hit.damage, self.player));
            }
        }
    }
}

/// Films a run in which the player touches nothing. The moments are as far apart for him as they are with the speed that the scenario has at
/// first, also while that changes.
fn watch(arena: &mut Arena, wish: &Wish) -> Film {
    let frame = PHYSICS.clock.frame;
    let speed = arena.stage.limits.speed.max(SIMULATION.scene.slowest);
    let frames = (wish.time * speed / frame).round() as usize;
    let apart = SIMULATION.scene.every as f64 * frame / speed;
    let mut film = Film::new(arena.bots().count(), frames);
    let first = arena.player.map(|player| arena.all[player].figure.eyes());
    let mut is_moved = false;
    let (mut index, mut spent, mut moments) = (0, 0.0, 0);
    loop {
        let half = frame / arena.speed() / 2.0;
        if spent + half > wish.time {
            break;
        }
        while f64::from(moments) * apart <= spent + half {
            moments += 1;
            for ((being, track), turns) in arena.bots().zip(&mut film.tracks).zip(&mut film.turns) {
                being.note(track, turns);
            }
            let eyes = arena.player.map(|player| arena.all[player].figure.eyes());
            film.player.extend(eyes.into_iter().flat_map(numbers));
            is_moved |= eyes
                .zip(first)
                .is_some_and(|(eyes, first)| (eyes - first).length() > SIMULATION.scene.moved);
        }
        arena.nudge(wish.life);
        index += 1;
        let rest = arena.rest();
        spent += arena.pass(f64::from(index) * frame, |_| rest);
        if index == 1 {
            film.seat = arena.seat();
        }
        for (being, keys) in arena.bots().zip(&mut film.keys) {
            keys.extend([being.press()]);
        }
    }
    if !is_moved {
        film.player.clear();
    }
    film
}

/// Returns what the player wants in a frame. The weapon is the one whose key he held in the frame before.
fn hold(course: &Course, turn: &Turn, weapon: Option<usize>) -> Hold {
    let now = course.now();
    let is_held = |key, is_held| course.holds(key, 0, is_held);
    let said = turn.held.unwrap_or_default();
    let held: [bool; 4] = std::array::from_fn(|way| course.holds(Key::Way, way, said[way]));
    let [ahead, back, left, right] = held.map(f64::from);
    let ways = if held == said {
        turn.keys.map(|way| way.clamp(-1.0, 1.0))
    } else {
        [ahead - back, right - left]
    };
    let mut grips = Grips {
        weapon,
        ..Grips::default()
    };
    course.strokes().for_each(|stroke| grips.take(stroke));
    let weapon = match turn.weapon {
        Some(weapon) if course.holds(Key::Weapon, weapon, true) => Some(weapon),
        Some(_) => grips.weapon,
        None => grips
            .weapon
            .filter(|weapon| course.holds(Key::Weapon, *weapon, false)),
    };
    let skills = (0..u32::BITS)
        .filter(|skill| course.holds(Key::Skill, *skill as usize, turn.skills >> skill & 1 != 0));
    Hold {
        ways,
        view: now.view.map(f64::to_degrees),
        steps: now.steps,
        held: [
            is_held(Key::Crouch, turn.crouches),
            is_held(Key::Jump, turn.jumps),
        ],
        grips: Grips {
            shoots: is_held(Key::Fire, turn.fires),
            reloads: is_held(Key::Reload, turn.reloads),
            peers: is_held(Key::Sights, turn.aims),
            weapon,
            helps: is_held(Key::Help, turn.helps),
            skills: skills.fold(0, |all, skill| all | 1 << skill),
        },
    }
}

/// Plays until the player ends it. The game has its own speed, which can change. The frames until the end of a turn, in whole pictures, share what it
/// says of the mouse and the keys. Nothing here goes on in another run.
async fn host(arena: &mut Arena<'_>, talk: &mut Talk<'_>) {
    let (mut frame, mut spent) = (0, 0.0);
    let (mut course, mut weapon) = (Course::default(), None);
    let mut field = SIMULATION.arena.field;
    arena.tale.is_told = true;
    let mut moments = Vec::new();
    moments.extend([arena.moment(0.0, field)]);
    while let Some(turn) = talk(std::mem::take(&mut moments)).await {
        if turn.restarts {
            return;
        }
        field = turn.field.unwrap_or(field);
        arena.screen = [field, turn.wide.unwrap_or(SIMULATION.arena.wide)];
        arena.take(&turn);
        course.hear(&turn);
        let end = turn.until.min(spent + SIMULATION.session.longest);
        while spent < end {
            frame += 1;
            let mut left = arena.frames_until(spent, end);
            spent += arena.pass(f64::from(frame) * PHYSICS.clock.frame, |strokes| {
                course.step(left);
                left = left.saturating_sub(1);
                strokes.extend(course.strokes());
                let wish = hold(&course, &turn, weapon);
                weapon = wish.grips.weapon;
                wish
            });
            moments.extend([arena.moment(spent, field)]);
        }
    }
}
