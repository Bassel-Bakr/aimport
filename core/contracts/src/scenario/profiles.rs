//! The bots, the player and the weapons of a scenario.
//!
//! Distances are in centimetres, the unit of games with the Unreal Engine, and
//! angles are in degrees. Times are in seconds of the game, of which the time
//! scale says how many pass in a real second.

use super::aiming::Aiming;
use super::{HitDamage, Sourced};
use crate::SCENARIO;
use geometry::maths::Maths;
use geometry::space::Point;
use std::f64::consts::{LN_2, PI, TAU};
use std::fmt;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

/// The lowest and highest of some values, of which a game picks one at random.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Range {
    /// Lowest value.
    pub min: f64,
    /// Highest value.
    pub max: f64,
}

impl Range {
    /// Builds a range from two values in any order.
    pub fn new(one: f64, other: f64) -> Self {
        Self {
            min: one.min(other),
            max: one.max(other),
        }
    }

    /// Multiplies both ends.
    pub fn times(self, factor: f64) -> Self {
        Self::new(self.min * factor, self.max * factor)
    }

    /// Returns the middle of the range.
    pub fn mean(self) -> f64 {
        f64::midpoint(self.min, self.max)
    }
}

/// Returns the mean of some values by their weights, which are equal if all are 0.
pub fn weighted_mean(values: &[(f64, f64)]) -> Option<f64> {
    let total: f64 = values.iter().map(|(_, weight)| weight).sum();
    let sum: f64 = values.iter().map(|(value, weight)| value * weight).sum();
    if total > 0.0 {
        return Some(sum / total);
    }
    let sum: f64 = values.iter().map(|(value, _)| value).sum();
    (!values.is_empty()).then(|| sum / values.len() as f64)
}

/// What the player and the bots have in common.
#[derive(Debug, Clone, PartialEq)]
pub struct Character {
    /// Name of the character.
    pub name: String,
    /// Where it can be hit.
    pub hitbox: Hitbox,
    /// How far the eyes are above the middle of the body.
    pub eye_height: f64,
    /// Health after a spawn.
    pub health: f64,
    /// Health that it gains each second. A negative number is a loss, which
    /// kills it in the end.
    pub regeneration: f64,
    /// Seconds of its gain of health that a hit takes away, on average.
    pub hit_pause: f64,
    /// Whether nothing takes health away.
    pub invincible: bool,
    /// How strongly hits push it compared to others, where 1 is normal.
    pub knockback: f64,
    /// How it moves.
    pub movement: Movement,
}

/// The part of a character that can be hit.
#[derive(Debug, Clone, PartialEq)]
pub struct Hitbox {
    /// Shape of the body.
    pub shape: Shape,
    /// Radius of the body, or half the width of a box.
    pub radius: f64,
    /// Height of the body, which is twice the radius for a sphere.
    pub height: f64,
    /// The head, if it is separate from the body.
    pub head: Option<Head>,
    /// Whether hits on the body do nothing.
    pub only_headshots: bool,
}

impl Hitbox {
    /// Returns how far the middle of the body together with its head is above the middle of the
    /// body alone.
    pub fn lift(&self) -> f64 {
        self.head
            .map_or(0.0, |head| (head.offset + head.radius) / 2.0)
    }

    /// Returns the height of the body together with its head, which is how much room it needs.
    pub fn whole(&self) -> f64 {
        self.height + 2.0 * self.lift()
    }
}

/// Shape of a body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// A ball.
    Sphere,
    /// An upright cylinder, with round ends in some games.
    Cylinder,
    /// An upright box.
    Box,
}

/// A round head.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Head {
    /// Radius of the head.
    pub radius: f64,
    /// How far its centre is above the top of the body.
    pub offset: f64,
}

/// How a character moves by itself. Friction, gravity and air control are
/// factors of the Unreal Engine.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Movement {
    /// Highest speed.
    pub speed: f64,
    /// What the direction changes about its way.
    pub directions: Directions,
    /// Highest speed while crouching.
    pub crouch_speed: f64,
    /// Acceleration.
    pub acceleration: f64,
    /// Friction on the ground.
    pub friction: f64,
    /// Factor of the friction while stopping.
    pub braking_friction: f64,
    /// Deceleration while stopping.
    pub braking_deceleration: f64,
    /// Share of the acceleration that is left in the air, which is all of it if it flies.
    pub air_control: f64,
    /// Friction in the air. It turns the speed to the direction of the keys, and takes it away without
    /// any. If the character flies, it only does the latter.
    pub air_friction: f64,
    /// Whether it keeps its last direction while it is in the air, whatever its pattern is.
    pub keeps_direction: bool,
    /// Acceleration of its fall in cm/s², which is the pull of the world of its game times its own multiplier.
    pub gravity: f64,
    /// Whether it can jump at all.
    pub can_jump: bool,
    /// Length of the own frames in seconds in which it moves, if these are not the frames of its game.
    pub tick: Option<f64>,
    /// Seconds of the first frame of its life, if a bot walks in that wherever it appears.
    pub first_step: Option<f64>,
    /// Upward speed at the start of a jump off the ground. Each one draws its own.
    pub jump_speed: Range,
    /// Its jumps in the air, if it can jump again there.
    pub air_jumps: Option<AirJumps>,
    /// Whether it jumps again at each landing while it holds its jump key. Any other jump
    /// needs a new press of the key.
    pub keeps_jumping: bool,
    /// What its jump key does while it holds it. Without this, the key only counts in the moment in which it is
    /// pressed.
    pub jump_key: Option<JumpKey>,
    /// Highest speed of falling, if it is limited.
    pub fall_speed: Option<f64>,
    /// What brakes it when it is too fast in any direction, if something does.
    pub drag: Option<Drag>,
    /// Highest step that it walks up.
    pub step_height: f64,
    /// Steepest slope that it walks up, as an angle in degrees.
    pub steepest_slope: f64,
    /// Whether what it hits in the air throws it back at its whole speed, like a mirror. On the ground,
    /// nothing does.
    pub bounces: bool,
    /// How it makes up for that in a game whose walls only stop it, if somebody has worked it out.
    pub rebound: Option<Rebound>,
    /// What brings it closer to its source in a game with other rules, as far as somebody has found that by playing both.
    pub tuning: Tuning,
    /// How it flies, if it does.
    pub flight: Option<Flight>,
    /// Its jetpack, if it has one.
    pub jetpack: Option<Jetpack>,
    /// What the movement rules of older games add to those of the engine.
    pub rules: Rules,
    /// What makes it slower for a time after it has landed, if something does.
    pub stumble: Option<Stumble>,
    /// After how long it takes the highest speed for its keys again and again. If this is 0, it always has it.
    pub pace: f64,
    /// What its crouch key does.
    pub crouch: CrouchKey,
}

/// How a character that walls throw back gets about as high where they only stop it. It turns around as soon as it touches one there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rebound {
    /// How many times its own speed up a jump off the ground gives it.
    pub jump: f64,
    /// How many times its own gravity pulls it down.
    pub fall: f64,
    /// Whether it turns back when it lands, because it touches the ground then too. Right beside a wall, that can turn it to the wall again.
    pub returns: bool,
    /// What both versions did while somebody looked for these numbers.
    pub trial: Option<Trial>,
}

/// What runs of a scenario and of its conversion showed about a character that walls throw back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trial {
    /// Number of the runs of the conversion.
    pub runs: u64,
    /// How many seconds each of them took.
    pub time: f64,
    /// How high it was for some parts of the time.
    pub heights: [Level; 2],
    /// How far its heights were from those of the source in cm on average, first without and then with these numbers.
    pub gaps: [f64; 2],
}

/// The height above the eyes of the player below which a character was for a part of the time, in cm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Level {
    /// The part of the time.
    pub share: f64,
    /// The height in the source.
    pub source: f64,
    /// The height in the conversion without these numbers, and with them.
    pub new: [f64; 2],
}

/// What the crouch key of a character does.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CrouchKey {
    /// Whether it does nothing in the air.
    pub only_on_ground: bool,
    /// Whether it stops the jump key and the jetpack. A jump key that it stops lets the character stand up until that is let go.
    pub stops_jumps: bool,
    /// Whether a character that flies goes up while it holds both keys for that. Otherwise they cancel out.
    pub both_lead_up: bool,
    /// Whether the body that walls and ceilings hold back gets lower too, on the ground and in the air. Its feet stay where they are.
    pub shrinks_body: bool,
    /// Whether the character never crouches with it, so that holding it only does something to its other keys. That is so for balls.
    pub is_idle: bool,
    /// How the character is while it crouches, if it can.
    pub low: Option<Low>,
    /// How its eyes go down with the key, if they do that by themselves.
    pub nod: Option<Nod>,
}

/// How the eyes of a character go down while it crouches, and up again, evenly and from where they are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nod {
    /// How far they go in cm.
    pub way: f64,
    /// How long the whole way takes.
    pub time: f64,
}

/// How a character is while it crouches, as parts of what it has while it stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Low {
    /// Part of its highest speed.
    pub speed: f64,
    /// Highest speed in cm/s, if it has none while it stands.
    pub own_speed: f64,
    /// Part of its acceleration.
    pub acceleration: f64,
    /// Acceleration in cm/s², if it has none while it stands.
    pub own_acceleration: f64,
    /// Part of its height. Its feet stay where they are.
    pub height: f64,
    /// How it gets down and up again.
    pub lowering: Lowering,
}

/// What makes a character slower for a time after it has landed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stumble {
    /// Share of its speed that is left.
    pub share: f64,
    /// For how long.
    pub time: f64,
}

/// How a player leaps or blinks with a key (`InpActEvt_Leap` and `InpActEvt_Blink` in `AB_C_Trainer`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Leap {
    /// How much faster a leap makes the player, or how far a blink goes.
    pub way: Range,
    /// The speed up of a leap, if it is not a blink.
    pub up: Option<Range>,
    /// How long a blink takes.
    pub time: f64,
    /// How long the player waits for the next one. It never comes without such a time.
    pub pause: f64,
    /// What it adds to the score: with keys to the sides, and with keys ahead or back, or without any.
    pub bonuses: [f64; 2],
}

/// What the movement rules of older games add to those of the engine. All numbers are 0 if they add nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rules {
    /// What they do on the ground.
    pub ground: Terrain,
    /// What they do in the air.
    pub air: Terrain,
    /// Speed on the ground below which the loss is that of another speed.
    pub slow: f64,
    /// The speed whose loss that is.
    pub slow_like: f64,
    /// Highest speed in the air, if it has its own one there.
    pub air_speed: Option<f64>,
    /// Whether its keys can make it faster than its highest speed.
    pub is_free: bool,
    /// Whether it keeps its speed up or down when it lands, and gets on by its new speed alone while it falls.
    pub keeps_fall: bool,
    /// Whether it does not walk any more in the frame in which it lands.
    pub skips_landing: bool,
    /// Whether its keys are not stronger in the air while it is slow.
    pub keeps_control: bool,
    /// The highest speeds upright and crouched while it aims down the sights, if they are others.
    pub aimed: Option<[f64; 2]>,
    /// Whether the player's own keys for walking, jumping and crouching do nothing.
    pub ignores_keys: bool,
    /// How it leaps or blinks, if it can.
    pub leap: Option<Leap>,
    /// Which part of its speed down a slope a jump there takes away, if it keeps its speed as it lands.
    pub ramp_jump: f64,
    /// Whether of two keys the one with the larger part gets longer. Otherwise the one ahead or back gets longer or shorter. Both lead the same way, but
    /// a body that leans loses a part of it.
    pub stretches: bool,
    /// Whether it moves as a capsule among solids, step by step as the engine of its game does it.
    pub sweeps: bool,
    /// Whether the friction of the air always counts for it, if its profile decides that. Otherwise it does while nothing pulls the character down.
    pub drags: Option<bool>,
}

/// What the movement rules of older games do in one kind of place.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Terrain {
    /// Share of the speed that is lost in a second, whatever the keys do.
    pub loss: f64,
    /// Share of the highest speed that the keys add in a second besides the acceleration, until the speed along their way is the
    /// highest one.
    pub gain: f64,
}

impl Movement {
    /// Returns the acceleration that its keys give it, with the share of its highest speed that they add besides while it flies along its view.
    pub fn drive(&self) -> f64 {
        let whole = self.flight.and_then(|flight| flight.whole);
        self.acceleration + whole.map_or(0.0, |whole| whole.gain * self.speed)
    }

    /// Makes a flight with a speed of its own for each direction of one along the view, which has one speed for all of them together
    /// (docs/porting-followup.md, C-100). Its keys need no control in the air, friction there does not turn it, and without a key it slows down as before.
    /// Returns what the flight was, if it was such a one. Nothing else may put another flight in the place of one along the view.
    pub fn divide(&mut self) -> Option<Whole> {
        let whole = self.flight?.whole?;
        let is_braked = whole.braking > 0.0 && self.speed > 0.0;
        self.acceleration = self.drive();
        self.air_control = 1.0;
        self.air_friction = 0.0;
        self.flight = Some(Flight {
            up_speed: self.speed,
            down_speed: self.speed,
            up_acceleration: self.acceleration,
            down_acceleration: self.acceleration,
            stopping: Some(if is_braked {
                Flight::friction_like(whole.braking, self.speed)
            } else {
                0.0
            }),
            ..Flight::default()
        });
        Some(whole)
    }

    /// Tells whether a body with it moves without being thrown: by its keys, by falling or by flying.
    pub fn is_mobile(&self) -> bool {
        self.speed > 0.0 || self.gravity != 0.0 || self.flight.is_some()
    }

    /// Tells whether nothing pulls the character down.
    pub fn floats(&self) -> bool {
        self.flight.is_some() || self.gravity == 0.0
    }
}

/// What brings a bot closer to its source in a game that moves it by other rules. No setting tells that, so somebody has to play both.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tuning {
    /// Where it turns while it goes from one end of its distance to the other, as shares of that from the nearest place to the farthest. A bot without friction and without times of its own ahead and back
    /// pushes on all the time then.
    pub ends: Option<[f64; 2]>,
    /// How many times as strong it jumps, if its own game brakes it in all directions together.
    pub jump: f64,
    /// How many times as much it is pulled down then.
    pub pull: f64,
    /// Which share of its speed a fall loses in a second then, if anything brakes it.
    pub brake: Option<f64>,
}

impl Default for Tuning {
    /// Changes nothing.
    fn default() -> Self {
        Self {
            ends: None,
            jump: 1.0,
            pull: 1.0,
            brake: None,
        }
    }
}

/// What brakes a character that is too fast, whatever its direction is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drag {
    /// The speed above which it brakes, and below which it never brings the character.
    pub speed: f64,
    /// Share of the speed that it takes in a second.
    pub rate: f64,
}

/// How a held jump key counts. It makes a character jump as soon as it may, if the key was up since the last jump.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JumpKey {
    /// Whether it also counts on the ground if it was only up in the air. Otherwise, it must have been up on the ground.
    pub remembers: bool,
    /// How long nobody jumps after it appeared: in its first life, and in all others.
    pub blocked: [f64; 2],
    /// From when on the key counts after it appeared, even if it was not up until then.
    pub counts: f64,
}

/// Jumps of a character in the air.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirJumps {
    /// How many it has until it lands.
    pub count: u32,
    /// Upward speed at the start of each.
    pub speed: f64,
    /// Share of the way from its speed to the sides to the highest speed along its keys that each of them takes at once.
    pub turn: f64,
}

/// How the direction changes the speed of a character along its way, and how its way
/// lies between two directions. Ahead is where it looks. Each number is 1 if nothing
/// depends on the direction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Directions {
    /// Factor of the speed while it only moves sideways.
    pub sideways: f64,
    /// Factor of the speed while it only moves back.
    pub back: f64,
    /// Factor of the speed while it moves back and sideways at once.
    pub back_sideways: f64,
    /// How far it moves ahead for each part sideways, if it does both at once.
    pub ahead_part: f64,
    /// How far it moves back for each part sideways, if it does both at once.
    pub back_part: f64,
}

impl Default for Directions {
    /// Returns directions that are all the same.
    fn default() -> Self {
        Self {
            sideways: 1.0,
            back: 1.0,
            back_sideways: 1.0,
            ahead_part: 1.0,
            back_part: 1.0,
        }
    }
}

/// Vertical movement of a flying character.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Flight {
    /// Highest speed upwards.
    pub up_speed: f64,
    /// Highest speed downwards.
    pub down_speed: f64,
    /// Acceleration upwards.
    pub up_acceleration: f64,
    /// Acceleration downwards.
    pub down_acceleration: f64,
    /// Share of its speed that it loses in a second while its key leads the other way, besides its acceleration.
    pub turning: f64,
    /// Share of its speed that it loses in a second without a key. If there is none, it slows down as fast as it
    /// speeds up.
    pub stopping: Option<f64>,
    /// How it flies by one speed for all its directions together, if it does. Then its movement to the sides has that speed, and
    /// nothing else here counts.
    pub whole: Option<Whole>,
    /// Whether it walks on a floor that it reaches, until it flies up again.
    pub lands: bool,
    /// How many cm/s² pull it down. While it uses a key, they only do that if its way begins from rest.
    pub pull: f64,
    /// Whether its keys alone make its speed: each way begins from rest, whatever its speed was, and nothing else
    /// changes it on the way.
    pub restarts: bool,
    /// The speed up with which it leaves a floor, if its keys alone make its speed.
    pub start: f64,
    /// Whether a key takes away at once what it has above the highest speed of its way.
    pub is_cut: bool,
    /// How many times its mean speed on the level a bot has while it flies neither up nor down, if each of these ways takes its part of one speed for all.
    pub resting: Option<f64>,
}

/// A flight with one speed for all directions together, which its view leads up and down too.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Whole {
    /// Share of its speed that the air takes in a second, and as much of it turns to the way of its keys.
    pub friction: f64,
    /// How many cm/s² it loses without a key.
    pub braking: f64,
    /// Share of the highest speed that its keys add in a second besides the acceleration.
    pub gain: f64,
}

impl Flight {
    /// Tells whether it falls by the rules of the engine whenever it is not on a floor.
    pub fn falls(&self) -> bool {
        self.lands && self.whole.is_none()
    }

    /// Returns the friction that takes away half of a speed as soon as a steady deceleration does.
    pub fn friction_like(deceleration: f64, speed: f64) -> f64 {
        2.0 * LN_2 * deceleration / speed
    }

    /// Returns the steady deceleration that takes away half of a speed as soon as a friction does.
    pub fn deceleration_like(friction: f64, speed: f64) -> f64 {
        friction * speed / (2.0 * LN_2)
    }
}

/// A jetpack.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Jetpack {
    /// Acceleration upwards while it is on.
    pub acceleration: f64,
    /// Highest speed upwards.
    pub speed: f64,
    /// Share of the acceleration that the character has in the air while it is on.
    pub air_control: f64,
    /// Time after a jump until it works.
    pub delay: f64,
    /// Its fuel, if that has an end.
    pub fuel: Option<Fuel>,
}

/// The fuel of a jetpack, as time for which it can be on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fuel {
    /// How long a full tank lasts.
    pub size: f64,
    /// How much comes back in each second without the jetpack.
    pub refill: f64,
    /// How much is missing before it works again after it ran dry.
    pub debt: f64,
    /// For how long it does nothing after it ran dry.
    pub block: f64,
    /// How much more than a full tank can be missing.
    pub deepest: f64,
    /// Whether it also comes back in the air.
    pub refills_in_air: bool,
}

/// The player.
#[derive(Debug, Clone, PartialEq)]
pub struct Player {
    /// The player's character.
    pub character: Character,
    /// The weapons, with the one in hand first.
    pub weapons: Vec<Sourced<Weapon>>,
    /// What new bots keep away from, or where they appear, if the player's view decides that.
    pub clear_view: Option<ClearView>,
    /// The recording that moves the player instead of its own keys, if one does.
    pub possession: Option<Sourced<Possession>>,
    /// How far above the eyes the camera is, and how far up it looks in degrees, if it always looks straight down on the player from there, or nearly so.
    pub above: Option<[f64; 2]>,
    /// How the player's own shots push them, if they do.
    pub rocket: Option<Rocket>,
    /// The damage that the player does to whom they touch, if an ability does that.
    pub bite: f64,
}

/// How an explosion pushes whoever shot, away from its middle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rocket {
    /// The speed that it adds to a body whose middle is where it explodes, and to one at the end of its reach. Between these, it changes evenly.
    pub push: [f64; 2],
    /// How far it reaches.
    pub reach: f64,
    /// Seconds from one shot to the next.
    pub pause: f64,
}

/// Recorded movement that takes the place of the player's own. Its directions are seen from where the player looks.
#[derive(Debug, Clone, PartialEq)]
pub struct Possession {
    /// Name of the recording.
    pub name: String,
    /// What it does again and again.
    pub recording: Recording,
    /// Whether it leads away from walls that are near.
    pub turns: bool,
    /// For how many seconds the player stands on the ground before each jump on average, if the recording has jumps.
    pub stands: Option<f64>,
    /// What else it does, if it goes on over a death.
    pub whims: Option<Whims>,
}

/// What a recording that goes on over a death does with the player, step by step.
#[derive(Debug, Clone, PartialEq)]
pub struct Whims {
    /// All that a person recorded. A step whose action has no direction that the game knows ends the recording.
    pub steps: Vec<Option<Step>>,
    /// How many times the recording has, which decide where it can begin. There can be more steps than that.
    pub times: usize,
    /// How many steps follow each other from a drawn place.
    pub run: usize,
    /// After how many times the length of a frame it takes its direction and the turn of the body anew.
    pub frames: f64,
    /// Time from one decision to the next.
    pub pause: f64,
    /// The chance of a jump at each decision.
    pub jumps: f64,
    /// The chance of a stop at each decision.
    pub stops: f64,
    /// How long a stop takes.
    pub time: Range,
    /// Whether it never takes any of its steps. Then only walls at a side and behind the player together lead the player away.
    pub is_empty: bool,
}

/// The part of the player's view in which no bot appears as long as there is another place, or outside of which none does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClearView {
    /// Angle in degrees to each side, and up and down.
    pub angle: f64,
    /// Distance from the player that it reaches to. Bots may always appear farther away.
    pub reach: f64,
    /// Whether bots appear in it instead of outside.
    pub is_inverted: bool,
}

impl ClearView {
    /// Tells whether bots may appear at a place of the map, seen from the middle of a player who looks along a way. Games count angles with 32 bits, so a
    /// place exactly at the limit is still in the view.
    pub fn allows(&self, (middle, front): (Point, Point), place: Point) -> bool {
        let way = place - middle;
        if way.length() > self.reach {
            return true;
        }
        let turns = |way: Point| {
            [
                way.y.arctangent_over(way.x),
                way.z.arctangent_over(way.x.hypotenuse(way.y)),
            ]
        };
        let (own, other) = (turns(front), turns(way));
        let is_near = |axis: usize| {
            let gap = (other[axis] - own[axis] + PI).rem_euclid(TAU) - PI;
            f64::from(gap.abs().to_degrees() as f32) <= self.angle
        };
        (is_near(0) && is_near(1)) == self.is_inverted
    }
}

impl Character {
    /// Returns the time after which it dies by itself, if it loses health.
    pub fn life(&self) -> Option<f64> {
        (self.regeneration < 0.0).then(|| self.health / -self.regeneration)
    }
}

/// A flight along the line from a bot to the eyes of the player.
#[derive(Debug, Clone, PartialEq)]
pub struct Approach {
    /// Distance from the player at which it starts. Different places have their mean.
    pub start: f64,
    /// Its parts, one after the other.
    pub legs: Vec<Leg>,
}

/// A part of a flight with a steady speed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Leg {
    /// How long it takes. It is infinite for a bot that stays there.
    pub time: f64,
    /// Speed towards the player. Below 0, it leads away.
    pub speed: f64,
}

impl Approach {
    /// Returns how long the flight takes, without the time for which the bot stays at its end.
    pub fn time(&self) -> f64 {
        let times = self.legs.iter().map(|leg| leg.time);
        times.filter(|time| time.is_finite()).sum()
    }

    /// Tells whether the bot stays at the end of the flight instead of dying there.
    pub fn stays(&self) -> bool {
        self.legs.last().is_some_and(|leg| leg.time.is_infinite())
    }

    /// Returns the distance from the player a time after the start.
    pub fn distance(&self, time: f64) -> f64 {
        let way = |(left, way): (f64, f64), leg: &Leg| {
            let time = leg.time.min(left);
            (left - time, way + time * leg.speed)
        };
        self.start - self.legs.iter().fold((time, 0.0), way).1
    }
}

/// A bot.
#[derive(Debug, Clone, PartialEq)]
pub struct Bot {
    /// The bot's character.
    pub character: Character,
    /// How the bot moves. Without any pattern it stands still.
    pub patterns: Vec<Sourced<Pattern>>,
    /// Whether the patterns follow each other in their order.
    pub patterns_in_order: bool,
    /// How likely each pattern is the next one among those that are left, if each comes once before any comes again. Empty
    /// if they come in another way.
    pub patterns_once: Vec<f64>,
    /// Time until the bot takes another pattern, unless the pattern has its own time.
    pub pattern_time: Range,
    /// Whether the bot does not move by itself until a hit hurts it, each time that it appears.
    pub waits: bool,
    /// Whether the bot always looks the way of its spawn point, so that its directions do not follow the
    /// player.
    pub keeps_view: bool,
    /// Whether the bot only finds the player, and keeps its distance, once a hit of the player hurts it.
    pub finds_late: bool,
    /// Number of its team, if others that are there at the same time can be in it too.
    pub team: Option<i32>,
    /// Whether the bot and other characters block each other.
    pub blocks: bool,
    /// Time between the death and the next spawn.
    pub respawn_delay: Range,
    /// How long nobody can see or hit the bot after each spawn but the first one, in seconds.
    pub hidden: f64,
    /// The number of its group, if it only comes back when all bots of that are dead.
    pub group: Option<i32>,
    /// Radius around the other bots in which this one does not appear.
    pub free_radius: f64,
    /// How far the sides of the box around the others are from their middle in which it does not appear, if that
    /// is a box. The radius then reaches to the nearest side.
    pub free_box: Option<[f64; 3]>,
    /// Radius around the middle of the player in which this bot does not appear.
    pub player_radius: f64,
    /// Whether the bot is no target and only helps the others, if there are any. It is on the
    /// player's side, or hits neither hurt it nor give points.
    pub is_helper: bool,
    /// How the bot pushes others, which can keep them in the air.
    pub pushes: Vec<Push>,
    /// How the bot pushes the player, if it does.
    pub shove: Option<Shove>,
    /// How the bot pushes itself up again and again, if it does.
    pub boost: Option<Sourced<Boost>>,
    /// How the bot dashes again and again, if it does.
    pub dash: Option<Sourced<Dash>>,
    /// How the bot stops again and again, if it does.
    pub freeze: Option<Sourced<Freeze>>,
    /// Its flight at the player, if it makes one. The bot dies by itself at the end of it.
    pub approach: Option<Approach>,
    /// How it shoots at the player, if it does and that matters.
    pub gun: Option<Sourced<Gun>>,
    /// Damage that the player takes when the bot loses its last health by itself.
    pub blast: f64,
    /// Damage that the player takes from a touch of the bot.
    pub bite: f64,
    /// The radius of the ball right in front of the bot, where it looks, in which it bites.
    pub jaw: f64,
    /// Whether the bot gives points.
    pub scores: bool,
}

impl Bot {
    /// Returns how much of its time the bot takes a pattern compared to its others: by how often
    /// it does, and how long each time.
    pub fn share(&self, pattern: &Pattern) -> f64 {
        let length = |time: Range| time.mean().max(SCENARIO.profiles.shortest_pattern);
        let usual = length(self.pattern_time);
        pattern.weight * pattern.time.map_or(1.0, |time| length(time) / usual)
    }

    /// Tells whether the bot has a pattern and a speed for that.
    pub fn moves(&self) -> bool {
        let movement = &self.character.movement;
        !self.patterns.is_empty() && movement.speed > 0.0 && movement.acceleration > 0.0
    }

    /// Tells whether the bot wants to move to a side, ahead or back with any of its patterns, even if
    /// it has no speed for that.
    pub fn has_direction(&self) -> bool {
        let mut patterns = self.patterns.iter().map(|pattern| &pattern.value);
        patterns.any(|pattern| pattern.has_direction() || pattern.distance.is_some())
    }

    /// Tells whether the bot moves to a side, ahead or back with any of its patterns.
    pub fn moves_level(&self) -> bool {
        self.has_direction() && self.character.movement.speed > 0.0
    }

    /// Tells whether the bot jumps, uses a jetpack or flies up and down with any of its patterns, or
    /// pushes itself up.
    pub fn moves_up(&self) -> bool {
        let mut patterns = self.patterns.iter().map(|pattern| &pattern.value);
        self.boost.is_some()
            || patterns.any(|pattern| pattern.jumps.is_some() || pattern.upward.is_some())
    }

    /// Tells whether the bot is still alive after so much damage at once.
    pub fn survives(&self, damage: f64) -> bool {
        self.character.invincible || self.character.health > damage
    }
}

/// A push that a bot gives itself again and again. It then falls as after a jump.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Boost {
    /// Speed up right after it.
    pub speed: f64,
    /// Whether twice the speed up that the bot has before it counts too.
    pub adds: bool,
    /// Where it leads besides up, if it does.
    pub along: Option<Along>,
    /// Whether it also comes in the air, and not only while the bot stands on the ground.
    pub in_air: bool,
    /// Health that it gives the bot, which is negative if it takes some.
    pub health: f64,
    /// Time from one push to the next if the bot has landed by then, or if that does not matter.
    pub pause: Range,
    /// Time from a landing to the next push if the pause is over by then.
    pub delay: Range,
    /// Whether the bot waits for the pause before its first push, each time that it appears.
    pub waits: bool,
    /// Chance of each try, if the bot tries it at a beat: again after each pause, also in the air and whatever became of the last try. One that
    /// comes in the air is lost if the push does not come there. Without a beat, the bot waits until it can.
    pub beat: Option<f64>,
}

impl Boost {
    /// Returns the speed up of a bot right after the push, by the one that it had before.
    pub fn speed_after(&self, own: f64) -> f64 {
        let kept = if self.adds { 2.0 * own } else { 0.0 };
        self.speed + kept
    }
}

/// The level part of a push that a bot gives itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Along {
    /// Where it leads.
    pub heading: Heading,
    /// Speed that it adds to the own one of the bot.
    pub speed: f64,
}

/// A fast and even move that a bot makes again and again, whatever else it does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dash {
    /// Where it leads.
    pub heading: Heading,
    /// How far it leads, unless a wall is in the way.
    pub way: f64,
    /// How long it takes.
    pub time: f64,
    /// Time from the start of one dash to the start of the next one.
    pub pause: Range,
    /// Whether the bot waits that long before its first dash, each time that it appears.
    pub waits: bool,
    /// Chance that a hit which leaves the bot alive makes it dash, if only hits do. Then the pause
    /// and the wait do not count.
    pub hits: Option<f64>,
    /// Its speed up all the time, if the bot does not fall while it lasts.
    pub up: Option<f64>,
    /// Which part of its speed the bot has at its end, up and down too, if that is known.
    pub kept: Option<f64>,
}

/// A short time in which a bot does not move by itself, again and again, whatever else it does. It
/// still falls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Freeze {
    /// How long it lasts.
    pub time: Range,
    /// Time from the start of one to the start of the next one.
    pub pause: Range,
    /// Whether the bot waits that long before its first one, each time that it appears.
    pub waits: bool,
}

/// Where a dash leads, or a push that a bot gives itself, apart from its way up or down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heading {
    /// The way that the bot moves with its patterns at that moment, or ahead if it makes a pause.
    Moving,
    /// The way that the bot looks.
    Ahead,
    /// Away from where the bot looks.
    Back,
    /// To its left.
    Left,
    /// To its right.
    Right,
}

/// Pushes that a bot gives the others near it again and again.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Push {
    /// Mean acceleration upwards that they give together. A negative one is downwards.
    pub up: f64,
    /// Mean accelerations to the side that they give together, away from the bot. Each time, it is one of
    /// these by chance. Negative ones are towards the bot.
    pub aside: Range,
    /// How far they reach ahead of the eyes of the bot.
    pub reach: f64,
    /// Radius of the ball that they fill, which hangs in front of the eyes and ends at their reach.
    pub ball: f64,
}

/// A push that a bot gives the player again and again.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shove {
    /// The speed upwards that each one adds.
    pub up: Range,
    /// The speed to the side that each one adds, away from the bot.
    pub aside: Range,
    /// How many seconds there are from one to the next.
    pub pause: f64,
    /// How far from the middle of the bot it reaches.
    pub reach: f64,
}

/// A straight line on which a bot goes to and fro during a whole run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    /// Where the middle of its body appears.
    pub start: Point,
    /// Where it turns around, first at the end to which it gets first.
    pub ends: [Point; 2],
    /// Seconds of the game from the begin of the run to its first turn.
    pub first: f64,
    /// Seconds of the game from one turn to the next one.
    pub time: f64,
    /// Its speed between them.
    pub speed: f64,
    /// How many seconds of the game earlier or later than usual it may turn around.
    pub loose: f64,
}

/// A pattern of movement.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pattern {
    /// Name of the pattern.
    pub name: String,
    /// How often it is used compared to the others of the bot.
    pub weight: f64,
    /// Time until the bot takes another pattern, if it is not the one that the bot has for all.
    /// It only counts if the bot has several patterns, or if its times begin anew with each.
    pub time: Option<Range>,
    /// Movement to the left, then to the right.
    pub sideways: Option<Swing>,
    /// Movement forward, then back.
    pub forward: Option<Swing>,
    /// How the bot draws each next direction to the sides, and ahead or back, if it does not take both in turns. Its
    /// movement above is then one in turns that is similar.
    pub draws: [Option<Draws>; 2],
    /// Movement up, then down. Only a flying bot has it.
    pub upward: Option<Swing>,
    /// When a flying bot holds its keys for up and for down, if it flies with keys. In turns, that is its movement above. If each
    /// key goes by chance, that movement is one in turns that is similar, or there is none.
    pub lifts: [Option<Jumps>; 2],
    /// Half of its movement up and down that comes with the first half of its level one, if both are parts of
    /// one movement along a slope. Then they always turn around together, also at a floor or a ceiling.
    pub slope: Option<Half>,
    /// The line that it went along such a slope in a run of the source, if somebody has played it.
    pub line: Option<Line>,
    /// Where it first moves when it appears.
    pub first: First,
    /// How long the bot goes to the other side before its first direction to the sides, if it does.
    pub detour: Option<Range>,
    /// Jumps, or the use of a jetpack.
    pub jumps: Option<Jumps>,
    /// When the bot crouches, if that changes its speed or its height.
    pub crouching: Option<Crouching>,
    /// Distance from the player that the bot keeps, if it does. Outside of it, the
    /// bot moves back to the nearest end, whatever its pattern is.
    pub distance: Option<Range>,
    /// Whether the bot gets to that distance in a run of the source, if it is a single one. It then holds its key for ahead or for back in turns there, and else always the same one.
    pub arrives: bool,
    /// Distance from another bot of its team that the bot keeps in the same way while it has not found the player. If it has
    /// none from the player then, the hit with which it finds the player kills it.
    pub mate_distance: Option<Range>,
    /// How the bot moves from one end of this distance to the other, if it does that. Its movement ahead and back is
    /// then only similar to that.
    pub crossing: Option<Passage>,
    /// Whether the bot chooses a new direction as soon as it changes to this
    /// pattern. If not, it first goes on as before.
    pub turns: bool,
    /// How the times of the bot begin anew each time that it takes this pattern, even if it had it already. Without
    /// it, they go on.
    pub renewal: Option<Renewal>,
    /// When the bot turns around because of a wall. Without it, a wall changes nothing.
    pub walls: Option<WallTurn>,
    /// What hits make the bot do, if it reacts to them in a way that can show.
    pub reaction: Option<Reaction>,
    /// How far from the player the bot is in its map, if a wall ahead of it or behind it turns it around. Its movement above
    /// does not tell that.
    pub trail: Option<Trail>,
    /// What is seen of the bot with this pattern in its own game, if somebody has played that.
    pub observed: Option<Observed>,
    /// Movement that a person recorded and that the bot repeats, if it does. Its movement to the sides, ahead
    /// and back is then only similar to that.
    pub recording: Option<Recording>,
}

/// How the times of a bot begin anew each time that it takes a pattern.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Renewal {
    /// Whether it also takes a first direction again: to the sides, and ahead or back. If its movement is upright, both
    /// are what counts for that.
    pub returns: [bool; 2],
    /// Whether each life begins them anew. If not, the time of the pattern and the one between ahead and back go on
    /// from life to life.
    pub at_spawn: bool,
}

/// Movement of a bot that goes from one end of its distance to the other, and only turns around there, once it has left
/// that distance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Passage {
    /// Its movement ahead and back until then.
    pub own: Swing,
    /// Chance of a pause before it turns around.
    pub chance: f64,
    /// Time of such a pause.
    pub pause: Range,
    /// How it rests on its way, if it does.
    pub rests: Option<Rests>,
    /// Seconds from the moment in which it is beyond an end until it turns around.
    pub delay: f64,
}

/// How a bot rests between its ways ahead or back. Each time that it chooses, it rests if it moves, and moves on if it rests.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rests {
    /// Chances of another rest after one within its distance, before it moves ahead and before it moves back.
    pub again: [f64; 2],
    /// Whether it turns around without a rest when it gets beyond the end to which it moves.
    pub turns: bool,
}

impl Pattern {
    /// Returns the distance from the player that the bot keeps if its shortest and its longest one are the same.
    pub fn single_distance(&self) -> Option<f64> {
        let single = self.distance.filter(|it| it.min >= it.max && it.min > 0.0);
        single.map(|it| it.min)
    }

    /// Tells whether the bot moves to the sides, or ahead and back.
    pub fn has_direction(&self) -> bool {
        self.sideways.is_some() || self.forward.is_some()
    }

    /// Returns when the bot holds its key for jumping or flying up, and the one for crouching or flying down.
    pub fn keys(&self) -> [Option<(Range, Held)>; 2] {
        let crouching = self.crouching.map(|it| (it.interval, it.held));
        let [up, down] = self.lifts.map(|it| it.map(|it| (it.interval, it.held)));
        let jumps = self.jumps.map(|it| (it.interval, it.held));
        [jumps.or(up), crouching.or(down)]
    }

    /// Returns its movement up and down if that is all of a movement along a slope that is upright.
    pub fn upright(&self) -> Option<Swing> {
        let has_keys = self.lifts != [None; 2];
        self.upward
            .filter(|_| self.renewal.is_some() && !self.has_direction() && !has_keys)
    }

    /// Returns its movement up and down, unless each of its two keys for that goes by chance.
    pub fn steady_upward(&self) -> Option<Swing> {
        let is_steady = self.lifts == [None; 2] || self.flies_in_turns();
        self.upward.filter(|_| is_steady)
    }

    /// Tells whether the bot only holds the key for flying up, by chance, and falls while it does not.
    pub fn falls(&self) -> bool {
        self.upward.is_some() && matches!(self.lifts, [Some(_), None])
    }

    /// Tells whether the bot flies up and down with its two keys in turns.
    pub fn flies_in_turns(&self) -> bool {
        let mut keys = self.lifts.iter().flatten();
        keys.any(|key| matches!(key.held, Held::InTurns { .. }))
    }

    /// Tells whether the bot sometimes moves in no direction.
    pub fn stands_still(&self) -> bool {
        let mut swings = [self.sideways, self.forward].into_iter().flatten();
        !swings.any(|swing| swing.pause.max == 0.0)
    }

    /// Returns the movement in the two directions between which a change turns the bot around, if
    /// it does that and the bot moves there.
    pub fn turned_swing(&self, change: Change) -> Option<Swing> {
        match change {
            Change::Sideways | Change::Unfollow => self.sideways,
            Change::Forward => self.forward,
            Change::Pattern => None,
        }
    }

    /// Returns how much of its time the bot moves neither ahead nor back, ahead, and
    /// back. It is 0 for a direction that only leads back to the distance that the bot
    /// keeps, and nothing for one that it never takes. A bot that keeps a single
    /// distance is never there, so it always moves ahead or back. One that does not know the player keeps it to others.
    pub fn shares(&self) -> [Option<f64>; 3] {
        let distance = self.distance.or(self.mate_distance);
        let distance = distance.unwrap_or(Range::new(0.0, SCENARIO.profiles.farthest));
        let returns = [
            distance.max < SCENARIO.profiles.farthest,
            distance.min > 0.0,
        ];
        let times = match self.forward {
            _ if distance.min == distance.max => returns.map(f64::from),
            Some(swing) if swing.there.max + swing.back.max > 0.0 => {
                [swing.there.mean(), swing.back.mean()]
            }
            Some(_) => [1.0; 2],
            None => [0.0; 2],
        };
        let total = times[0] + times[1];
        let [ahead, back] = [0, 1].map(|way| {
            let only_returns = returns[way].then_some(0.0);
            let moves = times[way] > 0.0;
            moves.then(|| times[way] / total).or(only_returns)
        });
        [(total == 0.0).then_some(1.0), ahead, back]
    }

    /// Returns the same for a life with some length in which the bot begins ahead or back. The other direction
    /// counts too if the life is too short for it, because it may last longer.
    pub fn shares_in_life(&self, first: Half, life: f64) -> [Option<f64>; 3] {
        let shares = self.shares();
        let (Some(swing), [None, Some(ahead), Some(back)]) = (self.forward, shares) else {
            return shares;
        };
        let times = [swing.there.mean(), swing.back.mean()];
        let (own, all) = (times[usize::from(first == Half::Back)], times[0] + times[1]);
        if ahead.min(back) == 0.0 || self.distance.is_some_and(|kept| kept.min == kept.max) {
            return shares;
        }
        let start = swing.first.map_or(own, |time| time.mean()).min(life);
        let rest = life - start;
        let later = (rest / all).floor() * own + (rest % all + own - all).max(0.0);
        let share = (start + later) / life;
        match first {
            Half::There => [None, Some(share), Some(1.0 - share)],
            Half::Back => [None, Some(1.0 - share), Some(share)],
        }
    }

    /// Returns the part of its highest speed that the bot has on average, because it is slower or
    /// faster while it crouches.
    pub fn mean_speed(&self) -> f64 {
        self.crouching.map_or(1.0, |crouching| {
            let share = crouching.share();
            1.0 - share + share * crouching.speed
        })
    }
}

/// Which direction of each movement a bot first takes, if that is always the same.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct First {
    /// The one of its movement to the left and the right.
    pub sideways: Option<Start>,
    /// The one of its movement ahead and back.
    pub forward: Option<Start>,
    /// The one of its movement up and down.
    pub upward: Option<Start>,
}

/// The first direction of a movement to and fro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Start {
    /// Which of the two it is.
    pub half: Half,
    /// Whether the bot takes it in each of its lives. If not, it only does in the first one, and then
    /// goes on in the direction that it had when it died.
    pub returns: bool,
}

/// One of the two directions of a movement to and fro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Half {
    /// Its first direction.
    There,
    /// The opposite one.
    Back,
}

impl Half {
    /// Returns the other direction.
    pub fn opposite(self) -> Self {
        match self {
            Self::There => Self::Back,
            Self::Back => Self::There,
        }
    }
}

/// What a player who stands still sees of a bot that moves by the rules of its own game with only one pattern.
#[derive(Clone, PartialEq)]
pub struct Observed {
    /// The angle in degrees around the player in which the bot is at each look, for each run until its death.
    pub angles: Arc<[Vec<f64>]>,
    /// How far from the player it is at fixed times of some long runs, if the bot keeps a distance.
    pub distances: Arc<[Vec<f32>]>,
}

impl fmt::Debug for Observed {
    /// Writes a number that differs between what was observed instead of all of it.
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        let mut hasher = DefaultHasher::new();
        let angles = self.angles.iter().flatten();
        angles.for_each(|angle| angle.to_bits().hash(&mut hasher));
        let distances = self.distances.iter().flatten();
        distances.for_each(|distance| distance.to_bits().hash(&mut hasher));
        write!(out, "Observed({:x})", hasher.finish())
    }
}

/// Distances from the player at fixed times of some runs, one run after the other.
#[derive(Clone, PartialEq)]
pub struct Trail(pub Arc<[f32]>);

impl fmt::Debug for Trail {
    /// Writes a number that differs between trails instead of all distances.
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        let mut hasher = DefaultHasher::new();
        self.0
            .iter()
            .for_each(|away| away.to_bits().hash(&mut hasher));
        write!(out, "Trail({})", hasher.finish())
    }
}

/// When a bot turns around because of a wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallTurn {
    /// Time from when the wall stops it until then.
    pub delay: Range,
    /// Share of its speed below which a wall stops it. Without it, each touch does that.
    pub speed: Option<f64>,
    /// How far from the wall it already counts as stopped.
    pub gap: f64,
    /// Whether it also turns around between ahead and back, not only to the sides.
    pub ahead: bool,
}

/// How a bot draws its next direction each time that the last one or a rest is over.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Draws {
    /// Chances of the first and of the second half. Without either, the bot rests.
    pub chances: [f64; 2],
    /// Chances of both halves right after the other one, if the bot must not take the same one again.
    pub turns: [f64; 2],
    /// How often it must not do that after each half: always if it never takes the same one twice in a row, and else if its pattern
    /// changed in that half and asks for the other one then.
    pub sure: [f64; 2],
    /// How long each half lasts.
    pub times: [Range; 2],
    /// How long a rest lasts.
    pub rest: Range,
}

impl Draws {
    /// Returns the chances of both halves after one of them, or after a rest.
    pub fn after(&self, last: Option<Half>) -> [f64; 2] {
        let [there, back] = self.turns;
        let (sure, turn) = match last {
            Some(Half::There) => (self.sure[0], [0.0, back]),
            Some(Half::Back) => (self.sure[1], [there, 0.0]),
            None => return self.chances,
        };
        let mixed = |half: usize| (1.0 - sure) * self.chances[half] + sure * turn[half];
        [mixed(0), mixed(1)]
    }
}

/// Movement in one direction and then in the opposite one.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Swing {
    /// Time in the first direction.
    pub there: Range,
    /// Time in the other direction.
    pub back: Range,
    /// Time without movement after each change.
    pub pause: Range,
    /// Time of the first way in either direction, if it is not that of later ones.
    pub first: Option<Range>,
}

/// Movement that a person recorded, of which a bot repeats short parts in a random order.
#[derive(Debug, Clone, PartialEq)]
pub struct Recording {
    /// All steps in their order. Each takes some time.
    pub steps: Vec<Step>,
    /// Number of steps that the bot takes in a row from a random place, before it goes on at another one. It is
    /// at least 1, and at most the number of all steps.
    pub run: usize,
}

impl Recording {
    /// Returns the number of places where the bot can start.
    pub fn places(&self) -> usize {
        self.steps.len() + 1 - self.run
    }

    /// Returns the steps that the bot takes from a place.
    pub fn from_place(&self, place: usize) -> &[Step] {
        &self.steps[place..place + self.run]
    }
}

/// Returns how long recorded steps go in one of two opposite directions, if they do. Steps in the same direction count as
/// one, and the time in neither is a pause after each change.
pub fn recorded_swing(steps: &[Step], way: fn(&Step) -> Option<Half>) -> Option<Swing> {
    let mut times = [Vec::new(), Vec::new()];
    let mut idle = 0.0;
    let mut last = None;
    for step in steps {
        let direction = way(step);
        let times = direction.map(|half| &mut times[usize::from(half == Half::Back)]);
        match times {
            None => idle += step.time,
            Some(times) => match times.last_mut().filter(|_| last == direction) {
                Some(longest) => *longest += step.time,
                None => times.push(step.time),
            },
        }
        last = direction;
    }
    let changes = times[0].len() + times[1].len();
    let [there, back] = times.map(|times| similar(&times));
    (changes > 0).then(|| Swing {
        there,
        back,
        pause: Range::new(0.0, 2.0 * idle / changes as f64),
        first: None,
    })
}

/// Returns the range with the same mean and deviation as some times.
fn similar(times: &[f64]) -> Range {
    let count = times.len().max(1) as f64;
    let mean = times.iter().sum::<f64>() / count;
    let squares = times
        .iter()
        .map(|time| (time - mean).whole_power(2))
        .sum::<f64>();
    let half = (3.0 * squares / count).sqrt().min(mean);
    Range::new(mean - half, mean + half)
}

/// A part of a recording in which the directions stay the same.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    /// Left or right, if it goes there.
    pub sideways: Option<Half>,
    /// Ahead or back, if it goes there.
    pub forward: Option<Half>,
    /// How long it lasts.
    pub time: f64,
}

/// How a bot reacts to hits that do enough damage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reaction {
    /// What it does.
    pub change: Change,
    /// Chance that it does, from 0 to 1.
    pub chance: f64,
    /// Time from the hit until it does.
    pub delay: Range,
    /// Time after a hit with enough damage in which the bot ignores all others.
    pub cooldown: f64,
    /// Damage that is enough. If it is 0, every hit is.
    pub damage: f64,
    /// Time until damage that was not enough is forgotten, counted from the last hit. If it is 0,
    /// a single hit must do enough.
    pub memory: f64,
}

/// What a hit makes a bot do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// It turns around between left and right.
    Sideways,
    /// It turns around between ahead and back.
    Forward,
    /// It takes another pattern.
    Pattern,
    /// It turns around between left and right, and takes a pattern that does not follow the movement of
    /// the player. No pattern does that here.
    Unfollow,
}

/// How a bot keeps one of its several patterns each time that it takes it, and when it decides about
/// its jump key meanwhile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stay {
    /// Time until it takes the next one.
    pub time: Range,
    /// How often it makes a decision that follows one with another pattern, from 0 to 1.
    pub changes: f64,
    /// Chance that it holds its jump key before that decision.
    pub held: f64,
    /// Mean time that is left after that decision, or all of it if there is none.
    pub left: f64,
}

/// Returns how a bot keeps one of these patterns, which it takes in their order or at random, with the
/// usual time for those that have none. It keeps its only one for good, and also one whose time is 0.
pub fn stay(
    patterns: &[Sourced<Pattern>],
    usual: Range,
    in_order: bool,
    pattern: &Pattern,
) -> Option<Stay> {
    let time = pattern.time.unwrap_or(usual);
    let stay = if in_order {
        stay_in_order
    } else {
        stay_at_random
    };
    (patterns.len() > 1 && time.max > 0.0).then(|| stay(patterns, usual, pattern))
}

/// Returns how a bot keeps one of the patterns that it takes in their order. A change does not touch its
/// jump key: it goes on with its interval, and only then decides by the new pattern. A short one can
/// end before that.
fn stay_in_order(patterns: &[Sourced<Pattern>], usual: Range, pattern: &Pattern) -> Stay {
    let mut places = patterns.iter();
    let place = places.position(|other| other.value.name == pattern.name);
    let (later, earlier) = patterns.split_at(place.unwrap_or_default());
    let before = earlier.iter().chain(later).map(|other| &other.value);
    let [round, held] = before.fold([0.0; 2], |key, other| {
        let [changes, _] = first_decision(other.time.unwrap_or(usual).mean(), key[0]);
        let own = other.jumps.map_or([0.0; 2], |it| [it.round(), it.share()]);
        [0, 1].map(|part| changes * own[part] + (1.0 - changes) * key[part])
    });
    let time = pattern.time.unwrap_or(usual);
    let [changes, left] = first_decision(time.mean(), round);
    Stay {
        time,
        changes,
        held,
        left,
    }
}

/// Returns the chance that an interval from before ends within this time, and how much of the time is
/// left then on average.
fn first_decision(time: f64, interval: f64) -> [f64; 2] {
    if time >= interval {
        [1.0, time - interval / 2.0]
    } else {
        [time / interval, time * time / (2.0 * interval)]
    }
}

/// Returns how a bot keeps one of the patterns that it takes at random. It decides about its jump key at
/// each change, but may also take the same pattern again, which is none.
fn stay_at_random(patterns: &[Sourced<Pattern>], usual: Range, pattern: &Pattern) -> Stay {
    let all = patterns.iter().map(|other| &other.value);
    let total: f64 = all.clone().map(|other| other.weight).sum();
    let others = all.filter(|other| other.name != pattern.name);
    let held = others.map(|other| {
        let held = other.jumps.map_or(0.0, |jumps| jumps.share());
        (held, other.weight)
    });
    let held: Vec<_> = held.collect();
    let weight: f64 = held.iter().map(|(_, weight)| weight).sum();
    let time = pattern.time.unwrap_or(usual);
    Stay {
        time,
        changes: weight / total,
        held: weighted_mean(&held).unwrap_or_default(),
        left: time.mean(),
    }
}

/// How a bot uses its jump key, which is also the one of a jetpack. It holds the key for whole
/// intervals. The first one starts when the bot appears or takes the pattern after another one, or
/// follows the last one with another pattern if the bot takes them in their order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Jumps {
    /// Length of an interval.
    pub interval: Range,
    /// In which intervals it holds the key.
    pub held: Held,
}

impl Jumps {
    /// Returns the mean time from one decision about the key to the next one. With a key that is held in
    /// turns with another one, that is the time from one jump to the next one.
    pub fn round(&self) -> f64 {
        match self.held {
            Held::ByChance(_) => self.interval.mean(),
            Held::InTurns { pause } => 2.0 * (self.interval.mean() + pause.mean()),
        }
    }

    /// Returns how much of its time the bot holds the key.
    pub fn share(&self) -> f64 {
        self.held.share(self.interval)
    }
}

/// How a bot crouches. It does so for whole intervals, of which the first one starts when it
/// appears or takes the pattern.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crouching {
    /// Length of an interval.
    pub interval: Range,
    /// In which intervals it crouches.
    pub held: Held,
    /// In which of those that begin in the air, if that is something else.
    pub held_in_air: Option<Held>,
    /// Part of its highest speed that it has meanwhile.
    pub speed: f64,
    /// Highest speed in cm/s that it has meanwhile, if it has none while it stands.
    pub own_speed: f64,
    /// Part of its acceleration that it has meanwhile.
    pub acceleration: f64,
    /// Part of its height that it has meanwhile. Its feet stay where they are.
    pub height: f64,
    /// How it gets down and up again.
    pub lowering: Lowering,
}

impl Crouching {
    /// Returns how the bot is while it crouches.
    pub fn low(&self) -> Low {
        Low {
            speed: self.speed,
            own_speed: self.own_speed,
            acceleration: self.acceleration,
            own_acceleration: 0.0,
            height: self.height,
            lowering: self.lowering,
        }
    }
}

/// How a bot goes down to crouch, and up on the same way. Its height and its speed change together.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Lowering {
    /// Seconds that the whole way takes. A bot without a time does it at once.
    pub time: f64,
    /// Whether the way begins and ends slowly, as a cubic curve that is flat at both ends.
    pub is_smooth: bool,
}

impl Lowering {
    /// Returns how far down a bot is after a share of the time.
    pub fn depth(self, share: f64) -> f64 {
        let share = share.clamp(0.0, 1.0);
        if self.is_smooth {
            share * share * (3.0 - 2.0 * share)
        } else {
            share
        }
    }
}

impl Crouching {
    /// Returns how much of its time the bot crouches.
    pub fn share(&self) -> f64 {
        self.held.share(self.interval)
    }
}

/// In which intervals a bot holds its key for jumping or for crouching.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Held {
    /// In each by this chance, from 0 to 1.
    ByChance(f64),
    /// In every second one. In the others, it holds the other key, and it starts with the one for
    /// jumping.
    InTurns {
        /// Time without any key after each interval.
        pause: Range,
    },
}

impl Held {
    /// Returns for how much of its time a bot holds the key, if it does so for such intervals.
    fn share(self, interval: Range) -> f64 {
        match self {
            Self::ByChance(chance) => chance,
            Self::InTurns { pause } => {
                let time = interval.mean();
                let round = 2.0 * (time + pause.mean());
                if round > 0.0 { time / round } else { 0.0 }
            }
        }
    }
}

/// How a bot shoots at the player whenever it sees him.
#[derive(Debug, Clone, PartialEq)]
pub struct Gun {
    /// What it shoots with. It has no spread and shoots single bullets.
    pub weapon: Weapon,
    /// Chance of each shot to hit, if it is known.
    pub chance: Option<f64>,
    /// Time from the sight of the player to the first shot.
    pub delay: Range,
}

/// A weapon of the player.
#[derive(Debug, Clone, PartialEq)]
pub struct Weapon {
    /// Name of the weapon.
    pub name: String,
    /// Damage of each bullet, next to the shooter.
    pub damage: HitDamage,
    /// Loss of damage with the distance, if there is any.
    pub falloff: Option<Falloff>,
    /// Distance that bullets reach, if it is limited.
    pub reach: Option<f64>,
    /// Bullets of one shot.
    pub bullets: f64,
    /// Time from one shot to the next.
    pub shot_interval: f64,
    /// Whether it goes on shooting while the button is held.
    pub is_automatic: bool,
    /// The magazine, unless the weapon never runs out.
    pub magazine: Option<Magazine>,
    /// What it shoots, if a shot does not hit at once.
    pub projectile: Option<Projectile>,
    /// How far shots miss the crosshair.
    pub spread: Spread,
    /// How the view moves with each shot, if it does.
    pub recoil: Option<Recoil>,
    /// How each bullet pushes what it hits, if it does.
    pub knockback: Option<Knockback>,
    /// Time after a hit in which its target neither moves nor jumps by itself, if there is any.
    pub stun: Option<f64>,
    /// How each bullet slows down what it hits, if it does.
    pub slowdown: Option<Slowdown>,
    /// Where its shots go besides the spread and the recoil.
    pub aiming: Aiming,
}

/// How a hit slows down its target, which still jumps and flies up and down as before. Each hit
/// starts the time anew.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Slowdown {
    /// The target has a part of its speed for a time, and then all of it at once.
    Steady {
        /// Part of its whole speed that is left, from 0 to 1.
        part: f64,
        /// Time until its whole speed comes back.
        time: f64,
    },
    /// Each hit takes a part of the speed that is left, which then comes back evenly.
    Gradual {
        /// Factor of the speed for each hit, from 0 to 1.
        factor: f64,
        /// Part of its whole speed that the target keeps after any number of hits.
        least: f64,
        /// Time from the last hit until its whole speed is back.
        time: f64,
    },
}

/// How a hit pushes its target away from the shooter, before any loss of damage with the
/// distance. The target's own factor changes the speeds on the ground and in the air, but not
/// the others.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Knockback {
    /// Speed along the shot that a hit on the body adds to a target on the ground.
    pub ground: f64,
    /// Speed along the shot that a hit on the body adds to a target that falls or flies.
    pub air: f64,
    /// Factor of both for a hit on the head.
    pub head_factor: f64,
    /// Level speed that each hit adds to any target. A negative one is towards the shooter.
    pub level: Range,
    /// Upward speed that each hit adds to any target. A negative one is downwards.
    pub up: Range,
}

impl Knockback {
    /// Returns the push of two hits at the same time.
    pub fn and(self, other: Self) -> Self {
        let sum = |one: Range, other: Range| Range::new(one.min + other.min, one.max + other.max);
        let ground = self.ground + other.ground;
        let on_head = self.ground * self.head_factor + other.ground * other.head_factor;
        Self {
            ground,
            air: self.air + other.air,
            head_factor: if ground == 0.0 {
                self.head_factor
            } else {
                on_head / ground
            },
            level: sum(self.level, other.level),
            up: sum(self.up, other.up),
        }
    }

    /// Returns nothing if hits never push.
    pub fn if_any(self) -> Option<Self> {
        let nothing = Self {
            head_factor: self.head_factor,
            ..Self::default()
        };
        (self != nothing).then_some(self)
    }
}

/// Loss of damage with the distance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Falloff {
    /// Distance at which the loss starts.
    pub start: f64,
    /// Distance at which it ends.
    pub end: f64,
    /// Damage that is left from there on.
    pub damage: f64,
}

/// A magazine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Magazine {
    /// Shots until it is empty.
    pub shots: f64,
    /// Time to reload it.
    pub reload_time: f64,
    /// Shots that a hit puts back, also one that kills.
    pub shots_per_hit: f64,
    /// Shots that a kill puts back besides those for the hit.
    pub shots_per_kill: f64,
}

/// A bullet that flies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projectile {
    /// Speed.
    pub speed: f64,
    /// Acceleration of its fall in cm/s², which is the pull of the world of its game times its own multiplier.
    pub gravity: f64,
    /// Radius of the bullet.
    pub radius: f64,
    /// Radius of its explosion when it hits somebody, or 0.
    pub explosion_radius: f64,
    /// Whether it leaves a trail.
    pub has_trail: bool,
}

/// Largest angles between the crosshair and a shot from the hip.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spread {
    /// Angle while standing.
    pub standing: f64,
    /// Angle while moving.
    pub moving: f64,
}

/// How far each shot turns the view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Recoil {
    /// Angle upwards.
    pub up: Range,
    /// Angle to the right, negative to the left.
    pub sideways: Range,
    /// Whether the view goes back by itself.
    pub returns: bool,
}
