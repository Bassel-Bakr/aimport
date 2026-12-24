//! How a bot walks, jumps and flies: the physics that all simulations in a room share.
//!
//! Everything is played frame by frame, with the same rules for speed, friction and gravity that every game
//! of the Unreal Engine has.

use std::borrow::Borrow;

use crate::distances::{FRAME, draw};
use crate::heights::FASTEST_FALL;
use crate::heights::dice::Dice;
use crate::model::map::GRAVITY;
use crate::model::profiles::{Half, Held, Jumps, Movement, Range, Start, Swing};
use crate::model::space::{Point, Rotation};
use crate::obstacles::Outline;

/// Centimetres that are nothing but a rounding error.
const EDGE: f64 = 1e-6;

/// How far a bot moves until what is near it is collected again.
pub const STRIDE: f64 = 300.0;

/// Way up or down after which the walls around a body can be other ones.
pub const LEVEL: f64 = 25.0;

/// How much faster than its highest speed a body has to be until it counts as too fast, as a share of the
/// squares.
const TOO_FAST: f64 = 1.01;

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

    /// Goes with another movement, whose first half comes with one of its own halves.
    pub fn join(&mut self, other: &Self, half: Half) {
        self.is_back = other.is_back != (half == Half::Back);
        self.rests = other.rests;
        self.until = other.until;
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
    /// When it last jumped.
    jumped: f64,
    /// Its own movement up and down.
    pub upward: Own,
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
            jumped: f64::NEG_INFINITY,
            upward: Own::new(upward, None, dice),
        }
    }

    /// Moves it for a frame, as far down and up as it can get. Others may push it up or down, with a mean
    /// acceleration.
    pub fn step(
        &mut self,
        movement: &Movement,
        jumps: Option<Jumps>,
        pushes: Option<f64>,
        [low, high]: [f64; 2],
        now: f64,
        dice: &mut Dice,
    ) {
        let lift = pushes.unwrap_or_default();
        if movement.flight.is_some() {
            self.speed += lift * FRAME;
            self.fly(movement, now, dice);
        } else if movement.gravity != 0.0 || pushes.is_some() {
            let is_pressed = self.press(jumps, now, dice);
            self.jump(movement, is_pressed, now);
            self.fall(movement, lift, now);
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

    /// Tells whether a floor or a ceiling stops its own way up or down.
    pub fn is_stopped(&self, [low, high]: [f64; 2], now: f64) -> bool {
        let way = self.upward.way(now);
        (way > 0.0 && self.height >= high) || (way < 0.0 && self.height <= low)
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

    /// Lets a player hold the jump key or not.
    pub fn hold(&mut self, movement: &Movement, is_held: bool, now: f64) {
        let is_pressed = is_held && !self.is_held;
        self.is_held = is_held;
        self.jump(movement, is_pressed, now);
    }

    /// Lets it decide about its jump key, and tells whether it presses the key now.
    fn press(&mut self, jumps: Option<Jumps>, now: f64, dice: &mut Dice) -> bool {
        let Some(jumps) = jumps.filter(|_| now >= self.until) else {
            return false;
        };
        let was_held = self.is_held;
        let is_other = was_held && matches!(jumps.held, Held::InTurns { .. });
        self.is_held = match jumps.held {
            Held::ByChance(share) => dice.roll() < share,
            Held::InTurns { .. } => !was_held,
        };
        self.until = now + draw(jumps.interval, dice);
        if let Held::InTurns { pause } = jumps.held
            && is_other
        {
            self.until += draw(pause, dice) + draw(pause, dice);
        }
        self.is_held && !was_held
    }

    /// Gives it a speed up from something that lifts it. It stays on the floor if gravity is stronger.
    pub fn lift(&mut self, movement: &Movement, speed: f64) {
        self.stands &= speed <= movement.gravity * GRAVITY * FRAME;
        self.speed = if self.stands { 0.0 } else { speed };
    }

    /// Lets it jump from the ground or in the air.
    fn jump(&mut self, movement: &Movement, is_pressed: bool, now: f64) {
        if self.stands && (is_pressed || (self.is_held && movement.keeps_jumping)) {
            self.speed = movement.jump_speed;
            self.stands = false;
            self.jumped = now;
        } else if let Some(jumps) = movement.air_jumps
            && is_pressed
            && self.left > 0
        {
            self.speed = jumps.speed;
            self.left -= 1;
            self.jumped = now;
        }
    }

    /// Lets it fall. The pushes of others and its own jetpack can lift it.
    fn fall(&mut self, movement: &Movement, lift: f64, now: f64) {
        let jetpack = movement.jetpack.filter(|jetpack| {
            self.is_held && self.speed < jetpack.speed && now >= self.jumped + jetpack.delay
        });
        let up = lift + jetpack.map_or(0.0, |jetpack| jetpack.acceleration);
        let pull = movement.gravity * GRAVITY;
        self.stands &= up <= pull;
        if !self.stands {
            let fastest = movement.fall_speed.unwrap_or(FASTEST_FALL);
            let speed = self.speed + (up - pull) * FRAME;
            self.speed = speed.max(-fastest.min(FASTEST_FALL));
        }
    }
}

/// What changes the speed of a body that uses its keys, or none.
struct Grip {
    /// Share of its speed that friction turns to the way of its keys in a second.
    friction: f64,
    /// Share of its speed that it loses in a second while it brakes.
    braking: f64,
    /// Speed that it loses in a second besides that.
    deceleration: f64,
    /// Speed that it gains in a second by its keys.
    acceleration: f64,
    /// Highest speed that it gains by them.
    most: f64,
}

impl Grip {
    /// Tells whether a speed is so high that a body brakes although it uses its keys.
    fn is_too_fast(&self, speed: f64) -> bool {
        speed * speed > self.most * self.most * TOO_FAST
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

    /// Lets others push it for a frame, with a mean acceleration.
    pub fn push(&mut self, acceleration: [f64; 2]) {
        self.speed = moved(self.speed, acceleration, FRAME);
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

    /// Moves it for a frame without friction and keys. What is solid takes the speed away that leads into
    /// it.
    pub fn slide(&mut self, walls: Walls<impl Borrow<Outline>>) {
        self.step(walls, None);
    }

    /// Changes its speed by its keys on the ground.
    fn drive(&mut self, movement: &Movement, [ahead, right]: [f64; 2], directions: [[f64; 2]; 2]) {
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
        let grip = Grip {
            friction: movement.friction,
            braking: movement.friction * movement.braking_friction,
            deceleration: movement.braking_deceleration,
            acceleration: movement.acceleration,
            most: most * movement.speed,
        };
        self.accelerate(&grip, way_of([ahead, right], directions));
    }

    /// Changes its speed by its keys in the air, where only its own control and friction of the air count.
    /// If it flies, that friction does not turn it.
    fn glide(&mut self, movement: &Movement, keys: [f64; 2], directions: [[f64; 2]; 2]) {
        let grip = Grip {
            friction: match movement.flight {
                Some(_) => 0.0,
                None => movement.air_friction,
            },
            braking: movement.air_friction * movement.braking_friction,
            deceleration: 0.0,
            acceleration: movement.acceleration * movement.air_control,
            most: movement.speed,
        };
        self.accelerate(&grip, way_of(keys, directions));
    }

    /// Changes its speed for a frame by the way of its keys, if it uses some. One that is too fast brakes
    /// instead of turning, but not below its highest speed as long as its keys do not lead back.
    fn accelerate(&mut self, grip: &Grip, way: Option<[f64; 2]>) {
        let speed = self.speed[0].hypot(self.speed[1]);
        let is_too_fast = grip.is_too_fast(speed);
        let Some(way) = way else {
            self.brake(grip, speed, 0.0);
            return;
        };
        if is_too_fast {
            let leads_on = dot(way, self.speed) > 0.0;
            self.brake(grip, speed, if leads_on { grip.most } else { 0.0 });
        } else {
            let turned = (grip.friction * FRAME).min(1.0);
            for (own, way) in self.speed.iter_mut().zip(way) {
                *own += (way * speed - *own) * turned;
            }
        }
        let speed = self.speed[0].hypot(self.speed[1]);
        let most = if grip.is_too_fast(speed) {
            speed
        } else {
            grip.most
        };
        self.speed = moved(self.speed, way, grip.acceleration * FRAME);
        let total = self.speed[0].hypot(self.speed[1]);
        if total > most {
            self.speed = self.speed.map(|part| part * most / total);
        }
    }

    /// Brakes it for a frame from a speed, but not below another one.
    fn brake(&mut self, grip: &Grip, speed: f64, least: f64) {
        let left = speed * (1.0 - grip.braking * FRAME) - grip.deceleration * FRAME;
        let factor = if speed > 0.0 {
            left.max(least) / speed
        } else {
            0.0
        };
        self.speed = self.speed.map(|part| part * factor);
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
            if far < radius {
                let (far, normal) = round_corner(outline.borrow(), self.place, (far, normal));
                let into = dot(self.speed, normal);
                if far >= radius {
                    continue;
                }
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

/// Returns the direction of some keys ahead and to the right, if any is used.
fn way_of([ahead, right]: [f64; 2], directions: [[f64; 2]; 2]) -> Option<[f64; 2]> {
    let length = ahead.hypot(right);
    let way = |axis| (directions[0][axis] * ahead + directions[1][axis] * right) / length;
    (length > 0.0).then(|| [0, 1].map(way))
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

/// Returns how far a point is from an outline, and the direction away from it, if it is that far from the line
/// of its farthest side. Next to a corner, the corner is nearer than any side. So a body can slide along a wall
/// that has several parts.
fn round_corner(
    outline: &Outline,
    point: [f64; 2],
    (far, normal): (f64, [f64; 2]),
) -> (f64, [f64; 2]) {
    let foot = moved(point, normal, -far);
    let (beyond, other) = distance(outline, foot);
    let turn = dot(normal, other);
    let along = moved(other, normal, -turn);
    let length = dot(along, along);
    if far <= 0.0 || beyond <= EDGE || length <= EDGE {
        return (far, normal);
    }
    let corner = moved(foot, along, -beyond / length);
    let way = moved(point, corner, -1.0);
    let far = way[0].hypot(way[1]);
    (far, way.map(|part| part / far))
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

/// Returns the level directions ahead and to the right of somebody who is turned like this.
pub fn facing(rotation: Rotation) -> [[f64; 2]; 2] {
    let ahead = rotation.apply(Point::new(1.0, 0.0, 0.0));
    directions([ahead.x, ahead.y].map(|part| part * STRIDE), [0.0; 2])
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
    use crate::model::profiles::Jetpack;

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

    /// A body slides along a wall of two parts, over the edge between them, and around its last corner.
    #[test]
    fn bodies_slide_over_edges() {
        let part = |low: f64, high: f64| -> Outline {
            vec![
                ([0.0, 1.0], 0.0),
                ([0.0, -1.0], 100.0),
                ([-1.0, 0.0], -low),
                ([1.0, 0.0], high),
            ]
        };
        let near = [part(200.0, 400.0), part(0.0, 200.0)];
        let mut body = Body::new([100.5, 20.0]);
        body.speed[0] = 600.0;
        let mut lowest = f64::INFINITY;
        for _ in 0..40 {
            body.speed[1] = -60.0;
            body.slide(Walls {
                near: &near,
                radius: 20.0,
                reach: 0.0,
            });
            if body.place[0] <= 400.0 {
                lowest = lowest.min(body.place[1]);
            }
        }
        assert!((body.place[0] - 500.5).abs() < 1.0, "{:?}", body.place);
        assert!((lowest - 20.0).abs() < 0.01, "{lowest}");
        assert!(body.place[1] < 20.0, "{:?}", body.place);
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
            climb.step(&movement, None, None, [-100.0, 1.0], 0.0, &mut dice);
            assert_eq!(climb.speed, expected);
        }
    }

    /// A bot with keys in turns first holds the one for jumping, and then the other one for as long. A pause
    /// follows each of them.
    #[test]
    fn keys_in_turns_leave_time_for_the_other_one() {
        let jumps = Jumps {
            interval: Range::new(1.0, 1.0),
            held: Held::InTurns {
                pause: Range::new(0.5, 0.5),
            },
        };
        let mut dice = Dice(1);
        let mut climb = Climb::new(None, &mut dice);
        let held = (0..12).map(|half| {
            climb.press(Some(jumps), f64::from(half) * 0.5, &mut dice);
            climb.is_held
        });
        let held: Vec<_> = held.collect();
        let round = [true, true, false, false, false, false];
        assert_eq!(held, [round, round].concat());
    }

    /// Returns the speed of a body in the air after a frame. It is faster than its highest speed of 500 cm/s,
    /// and its keys lead ahead, back or nowhere.
    fn after_push(speed: f64, key: f64, braking_friction: f64) -> f64 {
        let mut body = Body::new([0.0; 2]);
        body.push([speed / FRAME, 0.0]);
        let movement = Movement {
            speed: 500.0,
            acceleration: 600.0,
            air_control: 1.0,
            air_friction: 6.0,
            braking_friction,
            ..Movement::default()
        };
        let walls = Walls {
            near: &[] as &[Outline],
            radius: 0.0,
            reach: 0.0,
        };
        let ahead = [[1.0, 0.0], [0.0, 1.0]];
        body.go(&movement, [key, 0.0], ahead, false, walls);
        body.speed[0]
    }

    /// A body that others push keeps a speed above its highest one, unless it brakes or uses its keys against
    /// it. Braking ends at its highest speed as long as its keys lead on.
    #[test]
    fn pushed_bodies_keep_their_speed() {
        for (speed, key, braking, expected) in [
            (1000.0, 1.0, 0.0, 1000.0),
            (1000.0, 1.0, 1.0, 900.0),
            (510.0, 1.0, 1.0, 500.0),
            (1000.0, -1.0, 0.0, 990.0),
            (1000.0, -1.0, 1.0, 890.0),
            (1000.0, 0.0, 1.0, 900.0),
            (495.0, 1.0, 0.0, 500.0),
        ] {
            let found = after_push(speed, key, braking);
            assert!(
                (found - expected).abs() < 1e-6,
                "{speed} {key} {braking}: {found}"
            );
        }
    }

    /// Pushes and a jetpack lift a bot off the floor if they are stronger than gravity, and a fall has a
    /// highest speed.
    #[test]
    fn bots_are_lifted() {
        let jetpack = Jetpack {
            acceleration: 1500.0,
            speed: 200.0,
            air_control: 1.0,
            delay: 0.0,
        };
        let jumps = Jumps {
            held: Held::ByChance(1.0),
            interval: Range::new(1.0, 1.0),
        };
        for (pushes, jetpack, start, expected) in [
            (None, None, 0.0, 0.0),
            (Some(500.0), None, 0.0, 0.0),
            (Some(1500.0), None, 0.0, 520.0),
            (None, Some(jetpack), 0.0, 200.0),
            (None, None, -5000.0, -300.0),
        ] {
            let mut dice = Dice(1);
            let mut climb = Climb::new(None, &mut dice);
            (climb.speed, climb.stands) = (start, start == 0.0);
            let movement = Movement {
                gravity: 1.0,
                fall_speed: Some(300.0),
                jetpack,
                ..Movement::default()
            };
            let low = if start == 0.0 { 0.0 } else { -10_000.0 };
            for frame in 0..60 {
                let now = f64::from(frame) * FRAME;
                let room = [low, 10_000.0];
                climb.step(&movement, Some(jumps), pushes, room, now, &mut dice);
            }
            let is_near = (climb.speed - expected).abs() < 10.0;
            assert!(is_near, "{pushes:?} {jetpack:?}: {}", climb.speed);
        }
    }
}
