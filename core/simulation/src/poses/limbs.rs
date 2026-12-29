//! Arms that bend so that the hand is at some place (`TwoBoneIK`).

use super::mixing::{lean, tidy, unit};
use super::{seen_from, whole};
use crate::SIMULATION;
use crate::arena::skins::{Bone, Joint};
use geometry::maths::Maths;
use geometry::space::{Point, Rotation};

/// How far an arm can become longer, compared to its length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stretch {
    /// At which part of its length it begins to.
    pub start: f64,
    /// How long it can become.
    pub most: f64,
}

/// What an arm does in a pose.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach {
    /// The numbers of the upper bone, the lower one and the hand.
    pub arm: [usize; 3],
    /// The number of the bone that has the place on it that the hand reaches.
    pub target: usize,
    /// That place, seen from this bone.
    pub place: Point,
    /// The place to which the elbow points, seen from the model.
    pub side: Point,
}

impl Reach {
    /// Bends the arm in a pose by some share (0x1426668f0, 0x142645b10 and 0x14267eb30). The second pose is only a place to work with. This is
    /// for arms that cannot become longer and that can twist, and whose hands do not turn with the target.
    pub fn bend(&self, joints: &[Joint], pose: &mut [Bone], bones: &mut Vec<Bone>, share: f64) {
        let numbers = &SIMULATION.poses;
        if share < numbers.nothing {
            return;
        }
        whole(joints, pose, bones);
        let target = &bones[self.target];
        let goal = target.place + target.turn.apply(self.place.scaled(target.scale));
        let mut wanted = self.arm.map(|index| bones[index]);
        bend(wanted.each_mut(), goal, self.side, None);
        let mut parts = self.arm.map(|index| pose[index]);
        for (index, bone) in self.arm.into_iter().zip(wanted) {
            pose[index] = joints[index]
                .parent
                .map_or(bone, |parent| seen_from(&bone, &bones[parent]));
            whole(joints, pose, bones);
        }
        if share < numbers.whole {
            lean(&mut parts, &self.arm.map(|index| pose[index]), share);
            tidy(&mut parts);
            for (index, part) in self.arm.into_iter().zip(parts) {
                pose[index] = part;
            }
        }
    }
}

/// Bends an arm, whose bones are the upper one, the lower one and the hand, all seen from the model (0x14263f400 and 0x14263fa90). The
/// elbow goes to the side where the last place is. The hand keeps its turn.
pub fn bend(
    [upper, lower, hand]: [&mut Bone; 3],
    goal: Point,
    side: Point,
    stretch: Option<Stretch>,
) {
    let lengths = [
        (lower.place - upper.place).length(),
        (hand.place - lower.place).length(),
    ];
    let [elbow, end] = solve(upper.place, [goal, side], lengths, stretch);
    let turn = shortest(way(lower.place - upper.place), way(elbow - upper.place));
    upper.turn = turn.after(upper.turn);
    let turn = shortest(way(hand.place - lower.place), way(end - elbow));
    lower.turn = turn.after(lower.turn);
    lower.place = elbow;
    hand.place = end;
}

/// Returns where the elbow and the hand are (0x14263fb80).
fn solve(
    root: Point,
    [goal, side]: [Point; 2],
    [mut upper, mut lower]: [f64; 2],
    stretch: Option<Stretch>,
) -> [Point; 2] {
    let near = SIMULATION.poses.near;
    let far = (goal - root).length();
    let (ahead, far) = if far < near {
        (Point::new(1.0, 0.0, 0.0), near)
    } else {
        (way(goal - root), far)
    };
    let aside = aside(ahead, side - root);
    let longer = stretch.map_or(1.0, |stretch| longer(stretch, far, upper + lower));
    upper *= longer;
    lower *= longer;
    if upper + lower <= far {
        return [root + ahead * upper, root + ahead * (upper + lower)];
    }
    let double = 2.0 * upper * far;
    let cosine = if double == 0.0 {
        0.0
    } else {
        (far * far + upper * upper - lower * lower) / double
    };
    let height = cosine.clamp(-1.0, 1.0).arccosine().sine() * upper;
    let along = (upper * upper - height * height).max(0.0).sqrt();
    let along = if cosine < 0.0 { -along } else { along };
    [root + ahead * along + aside * height, goal]
}

/// Returns how many times as long an arm becomes.
fn longer(Stretch { start, most }: Stretch, far: f64, length: f64) -> f64 {
    let near = SIMULATION.poses.near;
    if most - start <= near || length <= near {
        return 1.0;
    }
    let share = ((far / length - start) / (most - start)).clamp(0.0, 1.0);
    let more = (most - 1.0) * share;
    if more > near { 1.0 + more } else { 1.0 }
}

/// Returns the direction to which an elbow goes, at a right angle to the way to the hand.
fn aside(ahead: Point, side: Point) -> Point {
    let flat = SIMULATION.poses.flat;
    if side.dot(side) < flat {
        return Point::new(0.0, 1.0, 0.0);
    }
    let normal = ahead.cross(side);
    if normal.dot(normal) < flat {
        return across(ahead);
    }
    let rest = side - ahead * side.dot(ahead);
    if rest.dot(rest) > flat {
        way(rest)
    } else {
        rest
    }
}

/// Returns some direction at a right angle to another one (0x14154eaa0).
fn across(ahead: Point) -> Point {
    let axis = if ahead.z.abs() > ahead.x.abs() && ahead.z.abs() > ahead.y.abs() {
        Point::new(1.0, 0.0, 0.0)
    } else {
        Point::new(0.0, 0.0, 1.0)
    };
    way(axis - ahead * axis.dot(ahead)).cross(ahead)
}

/// Returns the shortest turn from one direction to another one (0x14154ecc0).
fn shortest(from: Point, to: Point) -> Rotation {
    let w = from.dot(to) + 1.0;
    if w >= SIMULATION.poses.opposite {
        let axis = from.cross(to);
        return unit(Rotation {
            x: axis.x,
            y: axis.y,
            z: axis.z,
            w,
        });
    }
    let [x, y, z] = if from.x.abs() > from.y.abs() {
        [-from.z, 0.0, from.x]
    } else {
        [0.0, -from.z, from.y]
    };
    unit(Rotation { x, y, z, w: 0.0 })
}

/// Returns a direction with the length 1, or none at all if it is too short.
fn way(point: Point) -> Point {
    let square = point.dot(point);
    if square < SIMULATION.poses.flat {
        return Point::new(0.0, 0.0, 0.0);
    }
    point * square.sqrt().recip()
}
