//! Plays a bot between the walls of its room, frame by frame.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::rules::{Rule, Side, View, end_time, leads_away, obey};
use super::{Leg, Tape, Walker};
use crate::PHYSICS;
use geometry::maths::Maths;

use crate::heights::dice::Dice;
use crate::obstacles::Outline;
use crate::walking::{Body, Climb, Own, Walls, distance, dot, moved};
use contracts::scenario::profiles::{Movement, Range, Start, Swing};
use geometry::space::Point;

/// A run of a bot.
pub(super) struct Run<'a, R> {
    /// The bot in its room.
    walker: &'a Walker,
    /// How it moves in this run.
    movement: &'a Movement,
    /// The rules by which it turns around besides its own times: between left and right, and between ahead
    /// and back.
    rules: [R; 2],
    /// The chance for everything.
    dice: Dice,
    /// The directions ahead and to the right at its start.
    view: [[f64; 2]; 2],
    /// Its body.
    body: Body,
    /// Its own movement to the sides.
    sides: Own,
    /// Its own movement ahead and back.
    pub(super) ahead: Own,
    /// Its movement up and down.
    climb: Climb,
    /// Where it last began to move to a side or to rest.
    leg: Leg,
    /// The outlines that are near.
    near: Vec<&'a Outline>,
    /// Where the bot was when they were collected.
    center: [f64; 2],
    /// The number of the layer from which they are.
    layer: usize,
    /// The mean acceleration by the pushes of other bots.
    push: Point,
}

impl<'a, R: Rule> Run<'a, R> {
    /// Begins the run with a number.
    pub(super) fn new(
        walker: &'a Walker,
        movement: &'a Movement,
        sideways: &Swing,
        run: u64,
        rules: [R; 2],
    ) -> Self {
        let mut dice = Dice(run.wrapping_mul(PHYSICS.distances.spread));
        let place = walker.starts[dice.pick(walker.starts.len())];
        let sides = Own::new(Some(*sideways), None, &mut dice);
        let ahead = Own::new(walker.forward, walker.first_forward, &mut dice);
        let climb = Climb::new(walker.upward, &mut dice);
        let leg = Leg {
            way: sides.way(0.0),
            since: 0.0,
        };
        Self {
            walker,
            movement,
            rules,
            dice,
            view: walker.front(place),
            body: Body::new(place),
            sides,
            ahead,
            climb,
            leg,
            near: Vec::new(),
            center: [f64::INFINITY; 2],
            layer: 0,
            push: Point::default(),
        }
    }

    /// Plays all of it.
    pub(super) fn play(&mut self, tape: &mut Tape) {
        let clock = &PHYSICS.clock;
        for start in (0..clock.frames).step_by(clock.sample) {
            let seen = self.seen();
            for (places, way) in tape.places.iter_mut().zip(self.view) {
                places.push(dot(seen, way) as f32);
            }
            for frame in start..clock.frames.min(start + clock.sample) {
                let now = frame as f64 * clock.frame;
                self.advance(frame);
                tape.pass(&mut self.leg, now, self.sides.way(now));
            }
        }
    }

    /// Plays its start with a first direction to the sides. Returns how far to its right it is after each
    /// frame, without an end.
    pub(super) fn begin(mut self, start: Start) -> impl Iterator<Item = f64> {
        self.sides = Own::new(self.sides.swing, Some(start), &mut self.dice);
        let from = self.body.place;
        (0..).map(move |frame| {
            self.advance(frame);
            dot(moved(self.body.place, from, -1.0), self.view[1])
        })
    }

    /// Plays the frame with a number.
    fn advance(&mut self, frame: usize) {
        let now = frame as f64 * PHYSICS.clock.frame;
        self.collect();
        if !self.walker.pushers.is_empty() && frame.is_multiple_of(PHYSICS.walls.push) {
            self.push = self.pushes();
        }
        let front = self.walker.front(self.body.place);
        self.pass(front, now);
        self.step(front, now);
    }

    /// Returns the way from the player to the bot.
    fn seen(&self) -> [f64; 2] {
        moved(self.body.place, self.walker.player, -1.0)
    }

    /// Returns the mean acceleration by the pushes of other bots where it is.
    fn pushes(&self) -> Point {
        let [x, y] = self.body.place;
        let place = Point::new(x, y, self.walker.height + self.climb.height);
        let Walker {
            pushers, radius, ..
        } = self.walker;
        pushers.push(place, *radius, R::IS_PUSHED)
    }

    /// Collects the outlines that are near, if the bot has moved far enough for that.
    fn collect(&mut self) {
        let [x, y] = moved(self.body.place, self.center, -1.0);
        let layer = self.walker.layer(self.climb.height);
        let stride = PHYSICS.walking.stride;
        if x.hypotenuse(y) < stride / 2.0 && layer == self.layer {
            return;
        }
        self.center = self.body.place;
        self.layer = layer;
        self.body.free = 0.0;
        self.near.clear();
        let span = self.walker.radius + self.reach() + stride;
        let room = &self.walker.room;
        let outlines = room.get(layer).into_iter().flat_map(|it| &it.outlines);
        let near = outlines.filter(|outline| distance(outline, self.center).0 < span);
        self.near.extend(near);
    }

    /// Returns how far from its surface it looks for walls.
    fn reach(&self) -> f64 {
        self.rules.iter().map(Rule::reach).fold(0.0, f64::max)
    }

    /// Lets it decide about its keys while it is turned like this.
    fn pass(&mut self, front: [[f64; 2]; 2], now: f64) {
        let leads_away = self.leads_away(front, now);
        let [at_sides, at_ends] = &mut self.rules;
        at_sides.feel(leads_away, now - self.body.ago, &mut self.dice);
        end_time(&mut self.sides, at_sides, now, &mut self.dice);
        end_time(&mut self.ahead, at_ends, now, &mut self.dice);
        let Walker { jumps, heights, .. } = self.walker;
        let lift = (!self.walker.pushers.is_empty()).then_some(self.push.z);
        let rise = self.climb.speed;
        self.climb
            .step(self.movement, *jumps, lift, *heights, now, &mut self.dice);
        let [x, y] = self.body.speed;
        let view = |own: &Own, right| View {
            now,
            rests: own.rests,
            side: Side::of(own),
            speed: x.hypotenuse(y).hypotenuse(rise),
            pace: 1.0,
            body: &self.body,
            right,
            radius: self.walker.radius,
            near: &self.near,
        };
        let [at_sides, at_ends] = &mut self.rules;
        let seen = view(&self.sides, front[1]);
        obey(&mut self.sides, at_sides, &seen, &mut self.dice);
        if self.ahead.swing.is_some() {
            let seen = view(&self.ahead, front[0].map(|part| -part));
            obey(&mut self.ahead, at_ends, &seen, &mut self.dice);
        }
    }

    /// Returns how much its last keys lead it away from the wall that it touches, if it does. Those for ahead
    /// and back only count if it moves there by itself.
    fn leads_away(&self, front: [[f64; 2]; 2], now: f64) -> Option<f64> {
        let before = now - PHYSICS.clock.frame;
        leads_away(&self.body, [&self.sides, &self.ahead], front, before)
    }

    /// Returns how far the middle of the bot is from that of the player, also in height.
    fn away(&self) -> f64 {
        let [x, y] = self.seen();
        x.hypotenuse(y)
            .hypotenuse(self.walker.above + self.climb.height)
    }

    /// Moves it for a frame while it is turned like this.
    fn step(&mut self, front: [[f64; 2]; 2], now: f64) {
        let Range { min, max } = self.walker.distance;
        let is_anywhere = min <= 0.0 && max == f64::INFINITY;
        let far = if is_anywhere { 0.0 } else { self.away() };
        let ahead = if far > max {
            1.0
        } else if far < min {
            -1.0
        } else {
            self.ahead.way(now)
        };
        let keys = [ahead, -self.sides.way(now)];
        let walls = Walls {
            near: &self.near,
            others: &[],
            radius: self.walker.radius,
            reach: self.reach(),
        };
        if R::IS_PUSHED {
            self.body.push([self.push.x, self.push.y]);
        }
        self.body
            .go(self.movement, keys, front, self.climb.stands, walls);
    }
}
