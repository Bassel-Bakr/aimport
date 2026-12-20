//! How a bot walks, jumps and flies: the physics that all simulations in a room share.
//!
//! Everything is played frame by frame, with the same rules for speed, friction and gravity that every game
//! of the Unreal Engine has.

use std::borrow::Borrow;

use crate::distances::{FRAME, draw};
use crate::heights::dice::Dice;
use crate::model::map::{GRAVITY, Outline};
use crate::model::profiles::{Half, Held, Jumps, Movement, Range, Start, Swing};

/// How far a bot moves until what is near it is collected again.
pub const STRIDE: f64 = 300.0;

/// A movement to and fro with its times.
#[derive(Debug)]
pub struct Own {
    /// The times, if it moves there.
    pub swing: Option<Swing>,
    /// Whether it moves back.
    pub is_back: bool,
    /// When its pause is over.
    pub rests: f64,
    /// When the time for its way is over.
    pub until: f64,
}

impl Own {
    /// Begins a run in the first direction, or in one of the two by chance.
    pub fn new(swing: Option<Swing>, first: Option<Start>, dice: &mut Dice) -> Self {
        let is_back = first.map_or_else(|| dice.roll() >= 0.5, |first| first.half == Half::Back);
        let until = swing.map_or(f64::INFINITY, |swing| draw(time_of(&swing, is_back), dice));
        Self {
            swing,
            is_back,
            rests: 0.0,
            until,
        }
    }

    /// Takes a direction, after a pause if one is wanted.
    pub fn go(&mut self, now: f64, is_back: bool, with_pause: bool, dice: &mut Dice) {
        let Some(swing) = self.swing else { return };
        self.is_back = is_back;
        self.rests = now;
        if with_pause {
            self.rests += draw(swing.pause, dice);
        }
        self.until = self.rests + draw(time_of(&swing, is_back), dice);
    }

    /// Turns around if it is time for that.
    pub fn pass(&mut self, now: f64, dice: &mut Dice) {
        if now >= self.until {
            self.go(now, !self.is_back, true, dice);
        }
    }

    /// Returns where it moves: 1 there, -1 back, and 0 during a pause.
    pub fn way(&self, now: f64) -> f64 {
        match self.is_back {
            _ if self.swing.is_none() || now < self.rests => 0.0,
            false => 1.0,
            true => -1.0,
        }
    }
}

/// Returns how long a bot moves there or back.
pub fn time_of(swing: &Swing, is_back: bool) -> Range {
    if is_back { swing.back } else { swing.there }
}

/// How high a bot is, and how it moves up and down.
#[derive(Debug)]
pub struct Climb {
    /// Its height above its start.
    pub height: f64,
    /// Its speed upwards.
    pub speed: f64,
    /// Whether it stands.
    pub stands: bool,
    /// How many jumps it has left in the air. It has none before it first lands.
    left: u32,
    /// Whether it holds its jump key.
    is_held: bool,
    /// When it decides about the key again.
    until: f64,
    /// Its own movement up and down.
    upward: Own,
}

impl Climb {
    /// Begins a run.
    pub fn new(upward: Option<Swing>, dice: &mut Dice) -> Self {
        Self {
            height: 0.0,
            speed: 0.0,
            stands: false,
            left: 0,
            is_held: false,
            until: 0.0,
            upward: Own::new(upward, None, dice),
        }
    }

    /// Moves it for a frame, as far down and up as it can get.
    pub fn step(
        &mut self,
        movement: &Movement,
        jumps: Option<Jumps>,
        [low, high]: [f64; 2],
        now: f64,
        dice: &mut Dice,
    ) {
        if movement.flight.is_some() {
            self.fly(movement, now, dice);
        } else if movement.gravity != 0.0 {
            let is_pressed = self.press(jumps, now, dice);
            self.jump(movement, is_pressed);
        }
        let height = self.height + self.speed * FRAME;
        self.height = height.clamp(low, high);
        if height <= low {
            self.speed = 0.0;
            self.stands = !movement.floats();
            self.left = movement.air_jumps.map_or(0, |jumps| jumps.count);
        } else if height >= high {
            let back = if movement.bounces { -self.speed } else { 0.0 };
            self.speed = self.speed.min(back);
        }
    }

    /// Changes its speed while it flies.
    fn fly(&mut self, movement: &Movement, now: f64, dice: &mut Dice) {
        let Some(flight) = movement.flight else {
            return;
        };
        self.upward.pass(now, dice);
        let way = self.upward.way(now);
        let [most, gain] = if way >= 0.0 {
            [flight.up_speed, flight.up_acceleration]
        } else {
            [flight.down_speed, flight.down_acceleration]
        };
        let step = gain.abs() * FRAME;
        self.speed += (way * most - self.speed).clamp(-step, step);
    }

    /// Lets it decide about its jump key, and tells whether it presses the key now.
    fn press(&mut self, jumps: Option<Jumps>, now: f64, dice: &mut Dice) -> bool {
        let Some(jumps) = jumps.filter(|_| now >= self.until) else {
            return false;
        };
        let was_held = self.is_held;
        let (is_held, time) = match jumps.held {
            Held::ByChance(share) => (dice.roll() < share, jumps.interval),
            Held::InTurns { pause } if was_held => (false, pause),
            Held::InTurns { .. } => (true, jumps.interval),
        };
        self.is_held = is_held;
        self.until = now + draw(time, dice);
        is_held && !was_held
    }

    /// Lets it jump or fall.
    fn jump(&mut self, movement: &Movement, is_pressed: bool) {
        if self.stands && (is_pressed || (self.is_held && movement.keeps_jumping)) {
            self.speed = movement.jump_speed;
            self.stands = false;
        } else if let Some(jumps) = movement.air_jumps
            && is_pressed
            && self.left > 0
        {
            self.speed = jumps.speed;
            self.left -= 1;
        }
        if !self.stands {
            self.speed -= movement.gravity * GRAVITY * FRAME;
        }
    }
}

/// What a body can hit.
#[derive(Debug)]
pub struct Walls<'a, O> {
    /// The outlines that are near.
    pub near: &'a [O],
    /// The radius of the body.
    pub radius: f64,
    /// How far from its surface it has to know the walls.
    pub reach: f64,
}

/// The body of a bot in its room.
#[derive(Debug)]
pub struct Body {
    /// Where it is.
    pub place: [f64; 2],
    /// Its speed.
    pub speed: [f64; 2],
    /// The direction away from the wall that it has just moved against, if any.
    pub touches: Option<[f64; 2]>,
    /// Shortest way that its surface can have to anything solid. It is never longer than what is known
    /// about what is near.
    pub free: f64,
}

impl Body {
    /// Puts a body somewhere, where it stands still.
    pub fn new(place: [f64; 2]) -> Self {
        Self {
            place,
            speed: [0.0; 2],
            touches: None,
            free: 0.0,
        }
    }

    /// Moves it for a frame by its keys, which are parts of the directions ahead and to the right. What is
    /// solid stops it, or throws it back if it does not stand and bounces.
    pub fn go(
        &mut self,
        movement: &Movement,
        keys: [f64; 2],
        directions: [[f64; 2]; 2],
        stands: bool,
        walls: Walls<impl Borrow<Outline>>,
    ) {
        let before = self.speed;
        if stands {
            self.drive(movement, keys, directions);
        } else {
            self.glide(movement, keys, directions);
        }
        let mirrored = (movement.bounces && !stands).then_some(before);
        self.step(walls, mirrored);
    }

    /// Changes its speed by its keys on the ground.
    fn drive(&mut self, movement: &Movement, [ahead, right]: [f64; 2], directions: [[f64; 2]; 2]) {
        let speed = self.speed[0].hypot(self.speed[1]);
        let factors = movement.directions;
        let (part, most) = if ahead > 0.0 {
            (factors.ahead_part, 1.0)
        } else if ahead < 0.0 && right != 0.0 {
            (factors.back_part, factors.back_sideways)
        } else if ahead < 0.0 {
            (1.0, factors.back)
        } else {
            (1.0, factors.sideways)
        };
        let ahead = if right == 0.0 { ahead } else { ahead * part };
        let length = ahead.hypot(right);
        if length == 0.0 {
            let braking = movement.friction * movement.braking_friction * FRAME;
            let left = speed * (1.0 - braking) - movement.braking_deceleration * FRAME;
            let factor = if speed > 0.0 {
                left.max(0.0) / speed
            } else {
                0.0
            };
            self.speed = self.speed.map(|part| part * factor);
            return;
        }
        let turned = (movement.friction * FRAME).min(1.0);
        let gain = movement.acceleration * FRAME;
        for (axis, own) in self.speed.iter_mut().enumerate() {
            let way = (directions[0][axis] * ahead + directions[1][axis] * right) / length;
            *own += (way * speed - *own) * turned + way * gain;
        }
        let total = self.speed[0].hypot(self.speed[1]);
        let most = most * movement.speed;
        if total > most {
            self.speed = self.speed.map(|part| part * most / total);
        }
    }

    /// Changes its speed by its keys in the air, where only its own control and friction of the air count.
    /// If it flies, that friction does not turn it.
    fn glide(&mut self, movement: &Movement, [ahead, right]: [f64; 2], directions: [[f64; 2]; 2]) {
        let speed = self.speed[0].hypot(self.speed[1]);
        let length = ahead.hypot(right);
        if length == 0.0 {
            let braking = movement.air_friction * movement.braking_friction * FRAME;
            self.speed = self.speed.map(|part| part * (1.0 - braking).max(0.0));
            return;
        }
        let friction = match movement.flight {
            Some(_) => 0.0,
            None => movement.air_friction,
        };
        let turned = (friction * FRAME).min(1.0);
        let gain = movement.acceleration * movement.air_control * FRAME;
        for (axis, own) in self.speed.iter_mut().enumerate() {
            let way = (directions[0][axis] * ahead + directions[1][axis] * right) / length;
            *own += (way * speed - *own) * turned + way * gain;
        }
        let total = self.speed[0].hypot(self.speed[1]);
        let most = movement.speed.max(speed);
        if total > most {
            self.speed = self.speed.map(|part| part * most / total);
        }
    }

    /// Moves it for a frame. What is solid stops the part of its speed that leads there. If there is a
    /// speed to be mirrored, the last wall that it hits gives it that one, seen in a mirror.
    fn step(
        &mut self,
        Walls {
            near,
            radius,
            reach,
        }: Walls<impl Borrow<Outline>>,
        mirrored: Option<[f64; 2]>,
    ) {
        let way = self.speed[0].hypot(self.speed[1]) * FRAME;
        self.place = moved(self.place, self.speed, FRAME);
        self.free -= way;
        self.touches = None;
        if self.free > reach {
            return;
        }
        self.free = STRIDE / 2.0;
        for outline in near.iter().chain(near) {
            let (far, normal) = distance(outline.borrow(), self.place);
            self.free = self.free.min((far - radius).max(0.0));
            let into = dot(self.speed, normal);
            if far < radius {
                self.place = moved(self.place, normal, radius - far);
                if into < 0.0 {
                    self.speed = match mirrored {
                        Some(speed) => moved(speed, normal, -2.0 * dot(speed, normal)),
                        None => moved(self.speed, normal, -into),
                    };
                    self.touches = Some(normal);
                }
            }
        }
    }
}

/// Returns a point after a way in a direction.
pub fn moved(point: [f64; 2], direction: [f64; 2], way: f64) -> [f64; 2] {
    [0, 1].map(|axis| point[axis] + direction[axis] * way)
}

/// Returns how far a point is at least from an outline, and the side of it that says so. It is less
/// than 0 inside.
pub fn distance(outline: &Outline, point: [f64; 2]) -> (f64, [f64; 2]) {
    let sides = outline.iter();
    let far = sides.map(|(normal, distance)| (dot(point, *normal) - distance, *normal));
    let farthest = |one: (f64, _), other: (f64, _)| if other.0 > one.0 { other } else { one };
    far.fold((f64::NEG_INFINITY, [0.0; 2]), farthest)
}

/// Returns how far an outline is from a point in a direction. It is infinite if the way misses it.
pub fn way_to(outline: &Outline, from: [f64; 2], way: [f64; 2]) -> f64 {
    let (mut start, mut end) = (0.0_f64, f64::INFINITY);
    for (normal, distance) in outline {
        let left = distance - dot(from, *normal);
        let speed = dot(way, *normal);
        if speed == 0.0 {
            end = if left < 0.0 { f64::NEG_INFINITY } else { end };
        } else if speed < 0.0 {
            start = start.max(left / speed);
        } else {
            end = end.min(left / speed);
        }
    }
    if start <= end { start } else { f64::INFINITY }
}

/// Returns how far a way leads in a direction of length 1.
pub fn dot(way: [f64; 2], direction: [f64; 2]) -> f64 {
    way[0] * direction[0] + way[1] * direction[1]
}

/// Returns where the player is, seen from a place, and where the right is then.
pub fn directions(player: [f64; 2], place: [f64; 2]) -> [[f64; 2]; 2] {
    let way = [player[0] - place[0], player[1] - place[1]];
    let length = way[0].hypot(way[1]).max(1.0);
    let [x, y] = way.map(|part| part / length);
    [[x, y], [-y, x]]
}

/// Tests for bodies that hit something.
#[cfg(test)]
mod tests {
    use super::*;

    /// Returns a body that has moved for a frame against a wall at an angle of 45 degrees, at which it was
    /// before. It uses no keys.
    fn after_hit(bounces: bool, stands: bool) -> [f64; 2] {
        let mut body = Body::new([0.0; 2]);
        body.speed = [600.0, 0.0];
        let half = 0.5_f64.sqrt();
        let near = [vec![([-half, half], 0.0)]];
        let movement = Movement {
            bounces,
            ..Movement::default()
        };
        let walls = Walls {
            near: &near,
            radius: 0.0,
            reach: 0.0,
        };
        let ahead = [[1.0, 0.0], [0.0, 1.0]];
        body.go(&movement, [0.0; 2], ahead, stands, walls);
        body.speed
    }

    /// What is solid mirrors the speed of a body in the air that bounces. It only stops the part that leads
    /// there if the body stands, or does not bounce.
    #[test]
    fn bodies_bounce_in_the_air() {
        let close =
            |one: [f64; 2], other: [f64; 2]| dot(moved(one, other, -1.0), [1.0, 1.0]).abs() < 1e-6;
        assert!(close(after_hit(true, false), [0.0, 600.0]));
        assert!(close(after_hit(false, false), [300.0, 300.0]));
        assert!(close(after_hit(true, true), [300.0, 300.0]));
    }

    /// A ceiling throws a bot down at once if it bounces, and only stops any other.
    #[test]
    fn bots_bounce_at_ceilings() {
        for (bounces, expected) in [(true, -500.0), (false, 0.0)] {
            let mut dice = Dice(1);
            let mut climb = Climb::new(None, &mut dice);
            climb.speed = 500.0;
            let movement = Movement {
                bounces,
                ..Movement::default()
            };
            climb.step(&movement, None, [-100.0, 1.0], 0.0, &mut dice);
            assert_eq!(climb.speed, expected);
        }
    }
}
