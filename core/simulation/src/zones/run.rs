//! Plays a character among the zones of its map, frame by frame.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::keys::restart;
use super::tape::Tape;
use super::tick::Tick;
use super::{Fate, Run, Thrown, Traveler, above_floor, footing, renew, renew_upright, rise};
use crate::SIMULATION;
use contracts::scenario::map::{Effect, Harm};
use contracts::scenario::profiles::Pattern;
use geometry::maths::Maths;
use geometry::space::Point;
use physics::PHYSICS;
use physics::heights::dice::Dice;

use physics::walking::{Body, Climb, Drive, Walls, directions, dot, facing, moved, sight};
use std::ptr;

/// Returns the health after a step that gives some or takes some away, in numbers of 32 bits and between none and all of it (`HealthRegen` 62341 to 62438 and `UPDATE HEALTH` 34934 to 35075 in `AB_M_BOT`).
pub(super) fn mended(health: f64, amount: f64, most: f64) -> f64 {
    let (left, most) = (health as f32 + amount as f32, most as f32);
    f64::from(if left < 0.0 {
        0.0
    } else if left < most {
        left
    } else {
        most
    })
}

/// What a frame can change of a character that no zone does anything to.
#[derive(Debug, PartialEq)]
pub(super) struct State {
    /// Where it is, seen from above.
    body: Body,
    /// How high it is.
    climb: Climb,
    /// The chance for everything after that.
    dice: Dice,
    /// The health that it has left.
    health: f64,
}

impl<'a> Run<'a> {
    /// Plays it, and returns when the character died. It ends earlier if something is true after a frame, which gets the state before that.
    pub(super) fn play(
        &mut self,
        fate: &mut Fate,
        is_over: impl Fn(&Self, &State) -> bool,
    ) -> Option<f64> {
        self.settle();
        let frames = (SIMULATION.zones.longest / PHYSICS.clock.frame) as usize;
        let start = self.base;
        for frame in 0..frames {
            let now = frame as f64 * PHYSICS.clock.frame;
            self.look();
            fate.drop = fate.drop.max(start - self.middle().z);
            fate.visit(self.middle());
            let is_dead = self.suffer(now, fate);
            let last = self.state();
            self.decide(now);
            self.step(now);
            if is_dead {
                return Some(now);
            }
            if is_over(self, &last) {
                break;
            }
        }
        None
    }

    /// Tells whether no later frame can change anything, because the last one did not, it is in no zone, and it is on no way to another place.
    pub(super) fn rests(&self, last: &State) -> bool {
        self.passages.is_empty()
            && !self.inside.contains(&true)
            && self.is_steady()
            && *last == self.state()
    }

    /// Tells whether nothing that it does depends on the time: it has no recorded movement, no intervals and no keys that it holds for a while.
    fn is_steady(&self) -> bool {
        let moves = |pattern: &Pattern| pattern.jumps.is_some() || pattern.renewal.is_some();
        let swings = [&self.sides, &self.ahead, &self.climb.upward];
        self.until == f64::INFINITY
            && self.tape.is_none()
            && !self.pattern.is_some_and(moves)
            && swings.iter().all(|own| own.swing.is_none())
            && !self.traveler.obstacles.can_change()
    }

    /// Returns all that a frame can change of it while no zone does anything to it. How long ago it touched a wall only counts if it touches one.
    fn state(&self) -> State {
        let mut body = self.body.clone();
        if body.touches == [None; 2] {
            body.ago = 0.0;
        }
        State {
            body,
            climb: self.climb.clone(),
            dice: self.dice.clone(),
            health: self.health,
        }
    }

    /// Returns where the middle of its body is.
    pub(super) fn middle(&self) -> Point {
        let [x, y] = self.body.place;
        Point::new(x, y, self.base + self.climb.height - self.lower / 2.0)
    }

    /// Returns its speed.
    pub(super) fn speed(&self) -> Point {
        let [x, y] = self.body.speed;
        Point::new(x, y, self.climb.speed)
    }

    /// Returns the speed that it had in its last frame before something solid changed it.
    pub(super) fn wanted(&self) -> Point {
        let [x, y] = self.body.wanted;
        Point::new(x, y, self.climb.wanted)
    }

    /// Returns the direction out of the floor on which it landed in its last frame, or out of the ceiling that it reached.
    pub(super) fn met(&self) -> Option<Point> {
        let reaches = self.climb.wanted > 0.0 && self.climb.height >= self.heights[1];
        if self.climb.landed.is_some() {
            Some(self.out)
        } else {
            reaches.then(|| Point::new(0.0, 0.0, -1.0))
        }
    }

    /// Gives it frames of the length that its game has. Its character may move in frames of its own. If one of its characters does not, those of the
    /// last one go on later where they were (0x141045b80).
    pub(super) fn keep_time(&mut self, beat: f64) {
        let tick = self.traveler.character.movement.tick;
        self.beat = beat;
        self.frame = tick.unwrap_or(beat);
        let last = self.tick.or(self.idle);
        self.tick = tick.map(|_| last.unwrap_or_default());
        self.idle = last.filter(|_| tick.is_none());
        self.body.frame = self.frame;
        self.climb.frame = self.frame;
    }

    /// Has frames of another length from now on. One that moves in steps of its own keeps these.
    pub(super) fn take_beat(&mut self, beat: f64) {
        self.beat = beat;
        if self.tick.is_none() {
            self.frame = beat;
            self.body.frame = beat;
            self.climb.frame = beat;
        }
    }

    /// Lets its body move as if its frames had another length, as a multiple of theirs.
    pub(super) fn hasten(&mut self, haste: f64) {
        self.frame *= haste;
        self.body.frame = self.frame;
        self.climb.frame = self.frame;
    }

    /// Becomes the body of another character, in the same place.
    pub(super) fn turn_into(&mut self, traveler: &'a Traveler<'a>) {
        let middle = self.middle();
        self.traveler = traveler;
        self.keep_time(self.beat);
        self.put(middle);
    }

    /// Puts the middle of its body somewhere, without a change of its speed.
    pub(super) fn shift(&mut self, place: Point) {
        self.body.place = [place.x, place.y];
        self.climb.height = place.z - self.base + self.lower / 2.0;
    }

    /// Puts the middle of its body somewhere else, where it has to look anew for what is around it. Its own frames notice that as the next ones
    /// begin.
    pub(super) fn put(&mut self, place: Point) {
        self.shift(place);
        self.feet.iter_mut().for_each(super::feet::Feet::jump);
        self.looked = None;
        self.center = None;
    }

    /// Turns its body along a direction on the map at once.
    pub(super) fn face(&mut self, front: [f64; 2]) {
        self.feet.iter_mut().for_each(|feet| feet.face(front));
    }

    /// Turns its body at once along a direction on the map and lets it lean, as before a teleporter stood it upright.
    pub(super) fn lean_back(&mut self, lean: super::lean::Lean, front: [f64; 2]) {
        self.lean = lean;
        self.feet
            .iter_mut()
            .for_each(|feet| feet.lean(lean.up(front)));
        self.face(front);
    }

    /// Returns the direction ahead of its body, which is that of its spawn point if nothing has turned it yet.
    pub(super) fn front(&self) -> [f64; 2] {
        let front = self.feet.as_ref().and_then(super::feet::Feet::front);
        front.unwrap_or_else(|| facing(self.area.rotation)[0])
    }

    /// Goes back to where its own frames have led it, and returns how many of these are over in a frame of its game.
    pub(super) fn begin_ticks(&mut self) -> usize {
        let own = (self.middle(), self.speed());
        let (beat, frame) = (self.beat, self.frame);
        let Some(tick) = &mut self.tick else { return 1 };
        let count = tick.count(own, beat, frame);
        let place = tick.now;
        self.shift(place);
        count
    }

    /// Shows it between the last two places to which its own frames have led it.
    pub(super) fn end_ticks(&mut self) {
        let own = (self.middle(), self.speed());
        let frame = self.frame;
        if let Some(tick) = &mut self.tick {
            let place = tick.end(own, frame);
            self.shift(place);
        }
    }

    /// Gets the speed back with which its last own frame ended, as KovaaKs does it with the place too (0x141042480).
    pub(super) fn recall_speed(&mut self) {
        if let Some(speed) = self.tick.as_ref().map(Tick::speed) {
            self.take_speed(speed);
        }
    }

    /// Shows the speed between those of its last two own frames, in the same way as its place.
    pub(super) fn show_speed(&mut self) {
        let frame = self.frame;
        if let Some(speed) = self.tick.as_ref().map(|tick| tick.shown_speed(frame)) {
            self.take_speed(speed);
        }
    }

    /// Has another speed from now on, without any other change.
    fn take_speed(&mut self, speed: Point) {
        self.body.speed = [speed.x, speed.y];
        self.climb.speed = speed.z;
    }

    /// Begins one of its own frames.
    pub(super) fn begin_tick(&mut self) {
        let (middle, speed) = (self.middle(), self.speed());
        if let Some(tick) = &mut self.tick {
            tick.begin(middle, speed);
        }
    }

    /// Returns how far the ends of its body are from the middle.
    pub(super) fn half(&self) -> f64 {
        self.traveler.half() - self.lower / 2.0
    }

    /// Takes a part of its height while it crouches. Its feet stay where they are (docs/porting-followup.md, C-022).
    pub(super) fn shrink(&mut self, part: f64) {
        self.lower_by(self.traveler.character.hitbox.height * (1.0 - part));
    }

    /// Takes some of its height while it crouches.
    pub(super) fn lower_by(&mut self, lower: f64) {
        if lower != self.lower {
            self.lower = lower;
            self.looked = None;
            self.center = None;
        }
    }

    /// Changes the height of its body around the middle, by how much less that is than usual (`SetCapsuleSize` in `AB_M_BOT`).
    pub(super) fn fit(&mut self, lower: f64) {
        let middle = self.middle();
        self.lower_by(lower);
        self.shift(middle);
    }

    /// Gives it a speed up instead of its own in its next frame, after all pushes. It leaves the floor if the whole speed leads away
    /// from it at all.
    pub(super) fn throw_next(&mut self, speed: Point) {
        self.climb.thrown = Some([speed.z, speed.dot(self.out)]);
    }

    /// Looks for the first time at what is around it, exactly where it appears. Only its movement gets it out of something that is there (0x140b71040 in
    /// Aimbeast).
    pub(super) fn look_around(&mut self) {
        self.look();
        (self.looked, self.center) = (None, None);
    }

    /// Lifts it out of a floor, or lowers it out of a ceiling, if it appears in one.
    pub(super) fn settle(&mut self) {
        let Traveler {
            character,
            obstacles,
            ..
        } = self.traveler;
        let place = above_floor(character, self.middle(), obstacles);
        self.base = place.z + rise(character, place, obstacles) - self.climb.height;
        self.look();
        let [low, high] = self.heights;
        self.base += self.climb.height.clamp(low, high) - self.climb.height;
        self.looked = None;
        self.center = None;
    }

    /// Puts it on the ground below it, if there is one, and returns how far down that was.
    pub(super) fn sink(&mut self) -> f64 {
        let Some((below, _)) = self.floor(self.middle()) else {
            return 0.0;
        };
        let way = below - self.traveler.half();
        self.climb.height -= way;
        self.climb.stands = true;
        self.looked = None;
        self.center = None;
        self.look();
        way
    }

    /// Returns how far below its middle the floor is that carries it, and the direction out of it.
    fn floor(&self, middle: Point) -> Option<(f64, Point)> {
        if self.is_flat {
            self.traveler.flat_floor(middle)
        } else {
            self.traveler.floor(middle)
        }
    }

    /// Looks for the floor, the ceiling and the walls if it has moved far enough.
    pub(super) fn look(&mut self) {
        let middle = self.middle();
        if self.traveler.obstacles.can_change() {
            (self.looked, self.center) = (None, None);
        }
        let paced = self.looked.map(|place| {
            let [x, y] = moved(self.body.place, place, -1.0);
            x.hypotenuse(y)
        });
        if paced.is_none_or(|way| way >= SIMULATION.zones.pace) {
            self.looked = Some(self.body.place);
            self.find_heights(middle);
        }
        let way = self.center.map(|center| middle - center);
        if way.is_none_or(|way| {
            way.x.hypotenuse(way.y) >= PHYSICS.walking.stride / 2.0
                || way.z.abs() >= PHYSICS.walking.level
        }) {
            self.center = Some(middle);
            self.collect(middle);
        }
    }

    /// Finds how low and how high it can get. It stands on a floor that is a small step higher, and
    /// begins to fall if there is none any more.
    fn find_heights(&mut self, middle: Point) {
        let Traveler { obstacles, .. } = self.traveler;
        let half = self.half();
        let above = obstacles.way(middle, Point::new(0.0, 0.0, 1.0));
        let stood = middle + Point::new(0.0, 0.0, self.lower / 2.0);
        let below = self.floor(stood);
        let height = self.climb.height;
        let low =
            height + self.traveler.half() - below.map_or(SIMULATION.zones.endless, |(way, _)| way);
        let high = height - half + above.unwrap_or(SIMULATION.zones.endless);
        self.out = below.map_or(Point::new(0.0, 0.0, 1.0), |(_, out)| out);
        self.climb.out = [self.out.x, self.out.y, self.out.z];
        self.tilt = below
            .map(|(_, out)| out)
            .filter(|out| self.traveler.is_steep(stood, *out));
        self.heights = [low, high.max(low)];
        self.stay();
        if self.feet.is_none() {
            self.climb.stand(self.heights);
        }
    }

    /// Returns how much room there is above its body.
    pub(super) fn above(&self) -> f64 {
        self.heights[1] - self.climb.height
    }

    /// Lets it fall if the floor is further below it than a step, unless it finds its floor as a capsule.
    pub(super) fn stay(&mut self) {
        if self.feet.is_some() {
            return;
        }
        let step = self.traveler.character.movement.step_height;
        let [_, above] = PHYSICS.walking.above_floor;
        self.climb.stands &= self.climb.height - self.heights[0] <= step + above;
    }

    /// Lets it slide down if it stands on a floor that is too steep. It had a speed up when it met that. Its own
    /// way cannot lead it up there.
    pub(super) fn slip(&mut self, speed: f64) {
        let Some(out) = self.tilt.filter(|_| self.climb.stands) else {
            return;
        };
        let level = out.x.hypotenuse(out.y);
        let down = [out.x / level, out.y / level];
        let along = dot(self.body.speed, down);
        let into = (along.max(0.0) * level + speed * out.z).min(0.0);
        let gain = (-along).max(0.0) - into * level;
        self.body.speed = moved(self.body.speed, down, gain);
        self.climb.speed = speed - into * out.z;
        self.climb.drive = Drive::none(self.climb.speed);
        self.climb.stands = false;
    }

    /// Collects the outlines that are near.
    fn collect(&mut self, middle: Point) {
        let half = self.half();
        let step = footing(self.traveler.character).step;
        let ends = [middle.z - half + step, middle.z + half - 1.0];
        self.traveler
            .collect(middle, ends, self.reach, &mut self.near);
        self.body.free = 0.0;
    }

    /// Lets the zones do what they do, and tells whether one of them kills the character. Launch pads and teleporters of a scenario that
    /// is played are not among them, because all characters use these together.
    pub(super) fn suffer(&mut self, now: f64, fate: &mut Fate) -> bool {
        let Traveler { character, map, .. } = self.traveler;
        let gain = character.regeneration * self.beat;
        if gain != 0.0 {
            self.health = (self.health + gain).min(character.health);
        }
        let middle = self.middle();
        for (index, zone) in map.zones.iter().enumerate() {
            if matches!(zone.effect, Effect::Pad(_) | Effect::Gate(_)) {
                continue;
            }
            let was_inside = self.inside[index];
            let side = zone.side(middle, character.hitbox.radius, self.half());
            self.inside[index] = side.is_some();
            let Some(side) = side else {
                continue;
            };
            fate.touched.entry(index).or_insert(side);
            match zone.effect {
                Effect::Hurt(harm) => {
                    fate.is_hurt |= self.hurt(index, harm, now, was_inside);
                }
                Effect::Move(passage) if !was_inside && self.passages.is_empty() => {
                    self.passages.push((now + passage.delay, passage));
                }
                effect if !was_inside => {
                    if let Some(speed) = effect.speed(middle, character.movement.gravity) {
                        fate.throws.push(Thrown {
                            zone: index,
                            place: middle,
                            speed,
                        });
                        self.throw(speed);
                    }
                }
                _ => {}
            }
        }
        self.pass(now);
        self.health <= 0.0
    }

    /// Loses some health in numbers of 32 bits, and tells whether none is left (`ReceiveAnyDamage` 59499 in `AB_M_BOT` and 64573 in `AB_C_Trainer`).
    pub(super) fn lose(&mut self, damage: f64) -> bool {
        self.health = f64::from(self.health as f32 - damage as f32);
        self.health <= 0.0
    }

    /// Lets a zone take away health, if it can by now, and tells whether it does. One around a character
    /// that appears does so after its pause, because it hurt the character before the life began. As long as the character
    /// stays, the pauses follow each other without the rest of a frame between them.
    fn hurt(&mut self, index: usize, harm: Harm, now: f64, was_inside: bool) -> bool {
        let Traveler {
            character,
            is_player,
            ..
        } = self.traveler;
        let is_safe = character.invincible && harm.damage.is_finite();
        if now == 0.0 && harm.damage.is_finite() {
            self.ready[index] = harm.pause;
        }
        if now < self.ready[index] || is_safe || (*is_player && harm.spares_player) {
            return false;
        }
        let last = if was_inside { self.ready[index] } else { now };
        self.ready[index] = last + harm.pause;
        self.health -= harm.damage;
        true
    }

    /// Moves it up or down by a speed that nothing takes away until a floor or a ceiling stops it. It walks on the floor then.
    pub(super) fn drift(&mut self) {
        let [low, high] = self.heights;
        let climb = &mut self.climb;
        let height = climb.height + climb.speed * self.frame;
        climb.height = height.clamp(low.min(climb.height), high.max(climb.height));
        if climb.height != height {
            climb.stands = climb.speed < 0.0;
            climb.speed = 0.0;
        }
    }

    /// Gives it a speed.
    pub(super) fn throw(&mut self, speed: Point) {
        self.body.speed = [speed.x, speed.y];
        self.climb.speed = speed.z;
        self.climb.stands = false;
    }

    /// Lets it lose what its whole speed has too much, if it is faster than that on the level (`Update Movement Speed`, L8294 and L8296 of `AB_M_BOT`).
    pub(super) fn limit(&mut self, most: f64) {
        let [x, y] = self.body.speed;
        if x.hypotenuse(y) > most {
            let part = (most / x.hypotenuse(y).hypotenuse(self.climb.speed)).min(1.0);
            self.body.speed = [x * part, y * part];
            self.climb.speed *= part;
        }
    }

    /// Puts its middle at another place, from which it goes on with a speed.
    fn appear(&mut self, place: Point, speed: Point) {
        self.body = Body::new([place.x, place.y]).with_frame(self.frame);
        self.base = place.z;
        self.climb.height = 0.0;
        self.throw(speed);
    }

    /// Moves it to another place when it is time for that.
    fn pass(&mut self, now: f64) {
        let due = self.passages.iter().position(|(time, _)| now >= *time);
        let Some((_, passage)) = due.map(|index| self.passages.remove(index)) else {
            return;
        };
        let rise = passage.rise * self.traveler.character.hitbox.height;
        self.appear(passage.place + Point::new(0.0, 0.0, rise), Point::default());
        self.looked = None;
        self.center = None;
        self.look();
    }

    /// Lets it take another pattern, and decide about its keys.
    pub(super) fn decide(&mut self, now: f64) {
        if now >= self.until {
            let last = self.pattern;
            self.pattern = self.traveler.pattern(&mut self.came, &mut self.dice);
            let pattern = self.pattern;
            self.until = self.traveler.pattern_end(now, pattern, &mut self.dice);
            self.sides.swing = pattern.and_then(|it| it.sideways);
            self.ahead.swing = pattern.and_then(|it| it.forward);
            if let Some((pattern, renewal)) = pattern.and_then(|it| Some((it, it.renewal?))) {
                let [aside, along] = renewal.returns;
                let (first, dice) = (pattern.first, &mut self.dice);
                renew(&mut self.sides, first.sideways, aside, true, now, dice);
                renew(&mut self.ahead, first.forward, along, false, now, dice);
                renew_upright(&mut self.climb.upward, pattern, now, dice);
                if last.is_none_or(|last| !ptr::eq(pattern, last)) {
                    let climb = &mut self.climb;
                    restart(&mut climb.key, &mut climb.upward, pattern, now, dice);
                }
            }
            self.rewind(now);
        }
        if let Some(tape) = &mut self.tape {
            tape.steer(now, [&mut self.sides, &mut self.ahead], &mut self.dice);
        }
        self.sides.pass(now, &mut self.dice);
        self.ahead.pass(now, &mut self.dice);
    }

    /// Begins the recording of its pattern, if it has one.
    pub(super) fn rewind(&mut self, now: f64) {
        let was_playing = self.tape.is_some();
        self.tape = Tape::of(self.pattern, now);
        if was_playing && self.tape.is_none() {
            self.sides.release(now);
            self.ahead.release(now);
        }
    }

    /// Returns how far up its view leads for each part ahead, which is towards the player unless it keeps its view.
    fn rise(&self, [ahead, _]: [[f64; 2]; 2]) -> f64 {
        let player = self.traveler.map.player_spawns.first();
        let Some(player) = player.filter(|_| self.view.is_none()) else {
            return 0.0;
        };
        let way = player.position - self.middle();
        let level = dot([way.x, way.y], ahead);
        if level > 0.0 { way.z / level } else { 0.0 }
    }

    /// Moves it for a frame.
    pub(super) fn step(&mut self, now: f64) {
        let Traveler {
            character, player, ..
        } = self.traveler;
        let movement = &character.movement;
        let jumps = self.pattern.and_then(|it| it.jumps);
        let soars = movement.flight.is_some_and(|flight| flight.whole.is_some());
        if !soars {
            self.climb
                .step(movement, jumps, None, self.heights, now, &mut self.dice);
        }
        let [x, y] = moved(self.body.place, *player, -1.0);
        let kept = self.pattern.and_then(|it| it.distance);
        let ahead = match kept {
            Some(kept) if x.hypotenuse(y) < kept.min => -1.0,
            Some(kept) if x.hypotenuse(y) > kept.max => 1.0,
            _ => self.ahead.way(now),
        };
        let keys = [ahead, -self.sides.way(now)];
        let front = self
            .view
            .unwrap_or_else(|| directions(*player, self.body.place));
        let rise = self.rise(front);
        let walls = Walls {
            near: self.near.all(),
            others: &[],
            radius: character.hitbox.radius,
            reach: 0.0,
        };
        if soars {
            let up = self.climb.lead(now, &mut self.dice);
            let [ahead, _] = front;
            let keys = ([keys[0], keys[1], up], sight([ahead[0], ahead[1], rise]));
            self.body
                .soar(movement, &mut self.climb, keys, (walls, self.heights));
        } else {
            self.body.go(movement, keys, front, &self.climb, walls);
        }
    }
}
