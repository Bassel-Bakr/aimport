//! Plays a character among the zones of its map, frame by frame.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::keys::restart;
use super::tape::Tape;
use super::{Fate, Run, Thrown, Traveler, above_floor, footing, renew, renew_upright, rise};
use crate::SIMULATION;
use contracts::scenario::map::{Effect, Harm};
use geometry::space::Point;
use physics::PHYSICS;

use physics::walking::{Body, Drive, Walls, directions, dot, moved};
use std::ptr;

impl<'a> Run<'a> {
    /// Plays it, and returns when the character died.
    pub(super) fn play(&mut self, fate: &mut Fate) -> Option<f64> {
        self.settle();
        let frames = (SIMULATION.zones.longest / PHYSICS.clock.frame) as usize;
        let start = self.base;
        (0..frames)
            .map(|frame| frame as f64 * PHYSICS.clock.frame)
            .find(|now| {
                self.look();
                fate.drop = fate.drop.max(start - self.middle().z);
                fate.visit(self.middle());
                let is_dead = self.suffer(*now, fate);
                self.decide(*now);
                self.step(*now);
                is_dead
            })
    }

    /// Returns where the middle of its body is.
    pub(super) fn middle(&self) -> Point {
        let [x, y] = self.body.place;
        Point::new(x, y, self.base + self.climb.height)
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
        let Some((below, _)) = self.traveler.floor(self.middle()) else {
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

    /// Looks for the floor, the ceiling and the walls if it has moved far enough.
    pub(super) fn look(&mut self) {
        let middle = self.middle();
        let paced = self.looked.map(|place| {
            let [x, y] = moved(self.body.place, place, -1.0);
            x.hypot(y)
        });
        if paced.is_none_or(|way| way >= SIMULATION.zones.pace) {
            self.looked = Some(self.body.place);
            self.find_heights(middle);
        }
        let way = self.center.map(|center| middle - center);
        if way.is_none_or(|way| {
            way.x.hypot(way.y) >= PHYSICS.walking.stride / 2.0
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
        let half = self.traveler.half();
        let above = obstacles.way(middle, Point::new(0.0, 0.0, 1.0));
        let below = self.traveler.floor(middle);
        let height = self.climb.height;
        let low = height + half - below.map_or(SIMULATION.zones.endless, |(way, _)| way);
        let high = height - half + above.unwrap_or(SIMULATION.zones.endless);
        self.tilt = below
            .map(|(_, out)| out)
            .filter(|out| self.traveler.is_steep(middle, *out));
        self.heights = [low, high.max(low)];
        self.stay();
        if self.climb.stands {
            self.climb.height = low;
        }
    }

    /// Returns how much room there is above its body.
    pub(super) fn above(&self) -> f64 {
        self.heights[1] - self.climb.height
    }

    /// Lets it fall if the floor is further below it than a step.
    pub(super) fn stay(&mut self) {
        let step = self.traveler.character.movement.step_height.max(1.0);
        self.climb.stands &= self.climb.height - self.heights[0] <= step;
    }

    /// Lets it slide down if it stands on a floor that is too steep. It had a speed up when it met that. Its own
    /// way cannot lead it up there.
    pub(super) fn slip(&mut self, speed: f64) {
        let Some(out) = self.tilt.filter(|_| self.climb.stands) else {
            return;
        };
        let level = out.x.hypot(out.y);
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
        let half = self.traveler.half();
        let step = footing(self.traveler.character).step;
        let ends = [middle.z - half + step, middle.z + half - 1.0];
        self.traveler
            .collect(middle, ends, self.reach, &mut self.near);
        self.body.free = 0.0;
    }

    /// Lets the zones do what they do, and tells whether one of them kills the character.
    pub(super) fn suffer(&mut self, now: f64, fate: &mut Fate) -> bool {
        let Traveler { character, map, .. } = self.traveler;
        let gain = character.regeneration * PHYSICS.clock.frame;
        self.health = (self.health + gain).min(character.health);
        let middle = self.middle();
        for (index, zone) in map.zones.iter().enumerate() {
            let was_inside = self.inside[index];
            let side = zone.side(middle, character.hitbox.radius, self.traveler.half());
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
        let height = climb.height + climb.speed * PHYSICS.clock.frame;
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

    /// Moves it to another place when it is time for that.
    fn pass(&mut self, now: f64) {
        let due = self.passages.iter().position(|(time, _)| now >= *time);
        let Some((_, passage)) = due.map(|index| self.passages.remove(index)) else {
            return;
        };
        self.body = Body::new([passage.place.x, passage.place.y]);
        self.base = passage.place.z + passage.rise * self.traveler.character.hitbox.height;
        self.climb.height = 0.0;
        self.throw(Point::default());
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

    /// Moves it for a frame.
    pub(super) fn step(&mut self, now: f64) {
        let Traveler {
            character, player, ..
        } = self.traveler;
        let movement = &character.movement;
        let jumps = self.pattern.and_then(|it| it.jumps);
        self.climb
            .step(movement, jumps, None, self.heights, now, &mut self.dice);
        let [x, y] = moved(self.body.place, *player, -1.0);
        let kept = self.pattern.and_then(|it| it.distance);
        let ahead = match kept {
            Some(kept) if x.hypot(y) < kept.min => -1.0,
            Some(kept) if x.hypot(y) > kept.max => 1.0,
            _ => self.ahead.way(now),
        };
        let keys = [ahead, -self.sides.way(now)];
        let front = self
            .view
            .unwrap_or_else(|| directions(*player, self.body.place));
        let walls = Walls {
            near: self.near.all(),
            others: &[],
            radius: character.hitbox.radius,
            reach: 0.0,
        };
        self.body
            .go(movement, keys, front, self.climb.stands, walls);
    }
}
