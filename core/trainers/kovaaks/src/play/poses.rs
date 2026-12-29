//! How the models of characters choose what they show: standing, running or jumping, and how far their waist turns
//! (docs/porting-followup.md, C-111).

pub(crate) mod dancer;
pub(crate) mod graph;
pub(crate) mod rules;

use crate::KOVAAKS;
use geometry::maths::Maths;
use geometry::space::{Point, Rotation};
use serde::Deserialize;
use simulation::SIMULATION;
use simulation::arena::dance::Habit;
use simulation::poses::easing::Easing;
use simulation::poses::states::Exit;

/// What a character does with its legs, in the order of the states of `S_MesoFPSChar_ABP` and `S_AnimeFPSChar_ABP`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Walk {
    /// It stands (`Idle`).
    Idle,
    /// It runs ahead or to a side (`Forward`).
    Forward,
    /// It runs back (`Backward`).
    Backward,
    /// It is in the air (`Jump`).
    Jump,
}

/// The ways out of each state, in the order in which the game asks for them.
const WAYS: [[Walk; 3]; 4] = [
    [Walk::Backward, Walk::Jump, Walk::Forward],
    [Walk::Backward, Walk::Jump, Walk::Idle],
    [Walk::Idle, Walk::Jump, Walk::Forward],
    [Walk::Forward, Walk::Backward, Walk::Idle],
];

/// The numbers that the rules of the states compare with.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bounds {
    /// The speed above which a character runs, in centimetres per second.
    pub speed: f64,
    /// The angle to a side in degrees above which it runs back.
    pub side: f64,
    /// The same angle for a character that runs ahead.
    pub back: f64,
}

/// How a character moves in a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    /// How fast it is, in centimetres per second.
    pub speed: f64,
    /// Where it goes in degrees, seen from where it looks (see [`direction`]).
    pub direction: f64,
    /// Whether it falls and does not climb on a platform (`Is Falling`).
    pub is_falling: bool,
}

impl Motion {
    /// Tells whether a way out of a state is open, by the numbers of the state and of the way.
    pub fn opens(&self, bounds: &Bounds, state: usize, way: usize) -> bool {
        let runs = self.speed > bounds.speed;
        let turns = |side: f64| self.direction > side || self.direction < -side;
        let is_ahead = -bounds.side < self.direction && self.direction < bounds.side;
        match (state, WAYS[state][way]) {
            (_, Walk::Jump) => self.is_falling,
            (IDLE, Walk::Backward) => runs && turns(bounds.side),
            (IDLE, _) => runs,
            (FORWARD, Walk::Backward) => runs && turns(bounds.back),
            (FORWARD | BACKWARD, Walk::Idle) => self.speed < bounds.speed,
            (BACKWARD, _) => runs && is_ahead,
            (_, Walk::Forward) => !self.is_falling && runs,
            (_, Walk::Backward) => !self.is_falling && runs && turns(bounds.side),
            (_, Walk::Idle) => !self.is_falling,
        }
    }
}

/// The number of [`Walk::Idle`].
const IDLE: usize = Walk::Idle as usize;
/// The number of [`Walk::Forward`].
const FORWARD: usize = Walk::Forward as usize;
/// The number of [`Walk::Backward`].
const BACKWARD: usize = Walk::Backward as usize;

/// Returns the ways out of all states for [`simulation::poses::states::Machine`], with the seconds that each change takes.
pub fn exits(lengths: [[f64; 3]; 4]) -> Vec<Vec<Exit>> {
    let ways = WAYS.iter().zip(lengths);
    let exit = |(&to, length)| Exit {
        to: to as usize,
        length,
        easing: Easing::Cubic,
    };
    ways.map(|(ways, lengths)| ways.iter().zip(lengths).map(exit).collect())
        .collect()
}

/// Returns where a character goes in degrees, seen from where it looks: 0 is ahead, and what is to the left is negative
/// (`CalculateDirection`, 0x142a2eda0).
pub fn direction(velocity: Point, turn: Rotation) -> f64 {
    let numbers = &SIMULATION.poses;
    let is_still = [velocity.x, velocity.y, velocity.z]
        .iter()
        .all(|part| part.abs() <= numbers.near);
    if is_still {
        return 0.0;
    }
    let length = velocity.x.hypotenuse(velocity.y);
    let way = if length * length < numbers.flat {
        Point::default()
    } else {
        Point::new(velocity.x / length, velocity.y / length, 0.0)
    };
    let ahead = turn.apply(Point::new(1.0, 0.0, 0.0));
    let right = turn.apply(Point::new(0.0, 1.0, 0.0));
    let angle = way.dot(ahead).clamp(-1.0, 1.0).arccosine().to_degrees();
    if way.dot(right) < 0.0 { -angle } else { angle }
}

/// Returns a value that is on its way to another one (`FInterpTo`, 0x14154ea40).
pub fn nearer(value: f64, goal: f64, time: f64, pace: f64) -> f64 {
    let missing = goal - value;
    if pace <= 0.0 || missing * missing < SIMULATION.poses.flat {
        return goal;
    }
    value + (time * pace).clamp(0.0, 1.0) * missing
}

/// Returns the line that the game draws in each frame for the pose in the air (`AnimTick`, 0x141062590). It begins at the place of the
/// model. It ends some way from the middle of the character, between its axis up and where it goes, or where it comes from if it rises.
/// It only looks for the first type of objects, and for their simple shapes.
pub fn probe(
    [place, middle]: [Point; 2],
    up: Point,
    velocity: Point,
    is_rising: bool,
) -> [Point; 2] {
    let along = way(velocity) * if is_rising { -1.0 } else { 1.0 };
    [
        place,
        middle + way(along + way(up)) * KOVAAKS.play_poses.probe,
    ]
}

/// Returns how much of the pose in the air counts (`JumpPoseAlpha`), with the start of [`probe`] and the place that it meets. If it meets
/// nothing, the game takes the middle of the world instead.
pub fn hanging(place: Point, met: Option<Point>) -> f64 {
    let numbers = &KOVAAKS.play_poses;
    let height = (place - met.unwrap_or_default()).length();
    1.0 - height.min(numbers.height) * numbers.lower
}

/// Returns the direction of a way, or the way itself if it is too short for that.
fn way(line: Point) -> Point {
    if line.dot(line) > SIMULATION.poses.near {
        line.unit()
    } else {
        line
    }
}

/// Turns the waist of a character for a frame, with where the body and the camera look in degrees (`AnimTick`, 0x141062590). The game does this only
/// for characters with a model.
pub fn turn_waist(habit: &mut Habit, speed: f64, [body, camera]: [f64; 2], time: f64) {
    let numbers = &KOVAAKS.play_poses;
    if speed != 0.0 {
        habit.waist = nearer(habit.waist, 0.0, time, numbers.pace);
        habit.is_free = true;
        return;
    }
    if std::mem::take(&mut habit.is_free) {
        habit.feet = body;
    }
    let [least, most] = numbers.waist;
    habit.waist = within(habit.feet - camera, [least, most]);
    if habit.waist == least || habit.waist == most {
        habit.feet = camera + habit.waist;
    }
}

/// Returns the angle that is nearest to another one between two bounds, all in degrees (0x14154cd30).
fn within(angle: f64, [least, most]: [f64; 2]) -> f64 {
    let middle = f64::midpoint(least, most);
    let beside = turned(angle - middle);
    let far = (most - least) / 2.0;
    if beside > far {
        most
    } else if beside < -far {
        least
    } else {
        turned(angle)
    }
}

/// Returns the same angle between -180 and 180 degrees.
fn turned(angle: f64) -> f64 {
    let angle = angle.rem_euclid(360.0);
    if angle > 180.0 { angle - 360.0 } else { angle }
}
