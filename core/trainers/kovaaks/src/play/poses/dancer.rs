//! A character that stands, runs and jumps by its animation, frame by frame (`S_MesoFPSChar_ABP` and `S_AnimeFPSChar_ABP`,
//! docs/porting-followup.md, C-111).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::graph::Graph;
use super::rules::POSES;
use super::{Motion, Walk, direction, exits, hanging, nearer, probe, turn_waist};
use geometry::space::Point;
use simulation::SIMULATION;
use simulation::arena::dance::{Dancer, Gait, Habit, Held, Look};
use simulation::arena::skins::Bone;
use simulation::poses::choices::Choice;
use simulation::poses::easing::Easing;
use simulation::poses::limbs::Reach;
use simulation::poses::spaces::{Player, onward};
use simulation::poses::states::Machine;
use simulation::poses::{mixing, shift, whole};
use std::sync::Arc;

/// How many states there are.
const STATES: usize = 4;

/// How many sequences a blend space can mix: three in each of four corners.
const PARTS: usize = 12;

/// The values that all parts of a pose depend on.
#[derive(Debug, Clone, Copy)]
struct Values {
    /// Where the waist and the view look, in degrees.
    aim: [f64; 2],
    /// Where the character goes in degrees, and how fast.
    way: [f64; 2],
    /// The highest speed of the character.
    most: f64,
    /// Which part of the way down to its crouch is behind it.
    depth: f64,
    /// The kind of its weapon.
    kind: usize,
    /// How fast it turns on the spot.
    rate: f64,
    /// Which moment of the sequence for the air shows.
    hanging: f64,
    /// How many seconds pass.
    time: f64,
}

/// How a character holds its weapon in one of the states. Each state has its own, and each kind of weapon goes on by itself.
#[derive(Debug)]
struct Hold {
    /// Which kind counts.
    choice: Choice,
    /// What plays the blend space of each kind.
    players: Vec<Player>,
}

/// The parts of a state that go on, of which each state only uses some.
#[derive(Debug)]
struct Part {
    /// The seconds at which its sequences are.
    seconds: [f64; 2],
    /// What plays its blend spaces.
    players: [Player; 2],
    /// How it holds its weapon.
    hold: Hold,
}

/// Poses to work with.
#[derive(Debug, Default)]
struct Desk {
    /// Those of the sequences of a blend space.
    parts: Vec<Vec<Bone>>,
    /// Those of all kinds of weapons.
    guns: Vec<Vec<Bone>>,
    /// Two that become one.
    pair: [Vec<Bone>; 2],
    /// One that is added to another one.
    extra: Vec<Bone>,
    /// The bones as they are seen from the model.
    bones: Vec<Bone>,
}

/// Moves the bones of a character.
#[derive(Debug)]
pub(super) struct Walker {
    /// Its animation.
    graph: Arc<Graph>,
    /// Which state it is in.
    machine: Machine,
    /// The parts of all states.
    states: Vec<Part>,
    /// To which side it turns on the spot.
    side: Choice,
    /// The seconds at which the sequences for that are.
    turns: [f64; 2],
    /// How fast it turns on the spot (`Turn Rate`).
    rate: f64,
    /// How far its waist was turned the last time (`Z Angle Idle`), which its Blueprint only sets after that rate.
    waist: f64,
    /// The weapon in its hands.
    weapon: Held,
    /// The place on the right hand that the left one reaches (`GunBaseOffset`).
    grip: Point,
    /// How many seconds are left until it finds that place, if it looks for it.
    late: Option<f64>,
    /// The poses of all states.
    poses: Vec<Vec<Bone>>,
    /// The pose of all of them together.
    pose: Vec<Bone>,
    /// Poses to work with.
    desk: Desk,
}

/// Tells how much two poses count that become one, if the second one counts this much. One with hardly any share is left out (`TwoWayBlend`,
/// 0x14268da20), and then the other one stays as it is (0x14266c3f0).
fn shares(second: f64) -> [Option<f64>; 2] {
    let second = second.clamp(0.0, 1.0);
    let numbers = &SIMULATION.poses;
    if second >= numbers.whole {
        [None, Some(1.0)]
    } else if second <= numbers.nothing {
        [Some(1.0), None]
    } else {
        [Some(1.0 - second), Some(second)]
    }
}

impl Hold {
    /// Returns one for some kinds of weapons.
    fn new(kinds: usize) -> Self {
        let mut players = Vec::new();
        players.extend((0..kinds).map(|_| Player::default()));
        Self {
            choice: Choice::new(Easing::Linear, (0..kinds).map(|_| POSES.gun_change)),
            players,
        }
    }

    /// Begins anew.
    fn begin(&mut self) {
        self.choice.restart();
        self.players.iter_mut().for_each(Player::restart);
    }

    /// Lets some time pass. Kinds that do not count stand still.
    fn step(&mut self, graph: &Graph, values: &Values) {
        self.choice.step(values.kind, values.time);
        for (kind, player) in self.players.iter_mut().enumerate() {
            if self.choice.weight(kind).is_some() {
                player.step(
                    &graph.spaces[graph.guns[kind]],
                    values.aim,
                    [values.time, 1.0],
                );
            }
        }
    }

    /// Adds how it holds its weapon to a pose.
    fn add(&self, graph: &Graph, desk: &mut Desk, pose: &mut [Bone]) {
        let Desk {
            parts, guns, extra, ..
        } = desk;
        for (kind, player) in self.players.iter().enumerate() {
            if self.choice.weight(kind).is_some() {
                spread(graph, graph.guns[kind], player, parts, &mut guns[kind]);
            }
        }
        self.choice.mix(guns, extra);
        mixing::add(pose, extra, 1.0);
    }
}

/// Puts the pose of a blend space together.
fn spread(
    graph: &Graph,
    space: usize,
    player: &Player,
    parts: &mut [Vec<Bone>],
    pose: &mut Vec<Bone>,
) {
    let space = &graph.spaces[space];
    for ((sequence, second, _), part) in player.playing(space).zip(&mut *parts) {
        let clip = space.sequences[sequence].animation;
        graph.clips[clip].pose(second, part);
    }
    player.mix(parts, pose);
}

/// Lets a sequence that begins again after its end go on, and returns the second at which it is then.
fn go_on(graph: &Graph, clip: usize, second: f64, time: f64) -> f64 {
    let sequence = &graph.clips[clip].sequence;
    onward(second + time * sequence.pace, sequence.length, true)
}

/// Makes one pose of two, of which each counts as much as it says, or not at all.
fn join(pair: &[Vec<Bone>; 2], shares: [Option<f64>; 2], pose: &mut Vec<Bone>) {
    let parts = pair.iter().zip(shares);
    mixing::mix(
        parts.filter_map(|(part, share)| Some((part.as_slice(), share?))),
        pose,
    );
}

impl Part {
    /// Returns one for some kinds of weapons.
    fn new(kinds: usize) -> Self {
        Self {
            seconds: [0.0; 2],
            players: [Player::default(), Player::default()],
            hold: Hold::new(kinds),
        }
    }

    /// Begins anew.
    fn begin(&mut self) {
        self.seconds = [0.0; 2];
        self.players.iter_mut().for_each(Player::restart);
        self.hold.begin();
    }

    /// Stands for some time.
    fn stand(&mut self, graph: &Graph, values: &Values, desk: &mut Desk, pose: &mut Vec<Bone>) {
        let shares = shares(values.depth);
        for (index, clip) in graph.stands.into_iter().enumerate() {
            if shares[index].is_some() {
                self.seconds[index] = go_on(graph, clip, self.seconds[index], values.time);
                graph.clips[clip].pose(self.seconds[index], &mut desk.pair[index]);
            }
        }
        if shares[0].is_some() {
            for moved in &graph.shifts {
                shift(&graph.joints, &mut desk.pair[0], &mut desk.bones, *moved);
            }
        }
        join(&desk.pair, shares, pose);
        self.hold.step(graph, values);
        self.hold.add(graph, desk, pose);
    }

    /// Runs for some time, with the two blend spaces for its way.
    fn run(
        &mut self,
        graph: &Graph,
        (spaces, way): ([usize; 2], [f64; 2]),
        values: &Values,
        desk: &mut Desk,
        pose: &mut Vec<Bone>,
    ) {
        let shares = shares(values.depth);
        for (index, space) in spaces.into_iter().enumerate() {
            if shares[index].is_some() {
                let time = [values.time, POSES.paces[index]];
                self.players[index].step(&graph.spaces[space], way, time);
                spread(
                    graph,
                    space,
                    &self.players[index],
                    &mut desk.parts,
                    &mut desk.pair[index],
                );
            }
        }
        join(&desk.pair, shares, pose);
        self.hold.step(graph, values);
        self.hold.add(graph, desk, pose);
    }

    /// Is in the air for some time.
    fn float(&mut self, graph: &Graph, values: &Values, desk: &mut Desk, pose: &mut Vec<Bone>) {
        let jump = &graph.clips[graph.jump];
        jump.pose(values.hanging.clamp(0.0, jump.sequence.length), pose);
        self.seconds[0] = go_on(graph, graph.floats, self.seconds[0], values.time);
        graph.clips[graph.floats].pose(self.seconds[0], &mut desk.extra);
        mixing::add(pose, &desk.extra, 1.0);
        self.hold.step(graph, values);
        self.hold.add(graph, desk, pose);
    }
}

impl Walker {
    /// Returns one that has not begun yet.
    pub fn new(graph: Arc<Graph>) -> Self {
        let kinds = graph.guns.len();
        let room = || {
            let mut pose = Vec::new();
            pose.reserve_exact(graph.joints.len());
            pose
        };
        let empty = |count: usize| {
            let mut poses = Vec::new();
            poses.extend((0..count).map(|_| room()));
            poses
        };
        let mut states = Vec::new();
        states.extend((0..STATES).map(|_| Part::new(kinds)));
        Self {
            machine: Machine::new(exits(POSES.changes), Walk::Idle as usize, POSES.most, true),
            states,
            side: Choice::new(Easing::Linear, [POSES.turn_change; 2].into_iter()),
            turns: [0.0; 2],
            rate: 0.0,
            waist: 0.0,
            weapon: graph.weapon(None),
            grip: Point::default(),
            late: None,
            poses: empty(STATES),
            pose: room(),
            desk: Desk {
                parts: empty(PARTS),
                guns: empty(kinds),
                ..Desk::default()
            },
            graph,
        }
    }

    /// Turns on the spot in addition to standing. The game does it only while its player moves the mouse.
    fn turn(&mut self, values: &Values) {
        let turning = &POSES.turning;
        let speed = values.rate.abs();
        let share = speed.clamp(0.0, turning.most) - values.depth * turning.crouched;
        if share <= SIMULATION.poses.nothing {
            return;
        }
        let Self {
            graph,
            side,
            turns,
            desk,
            poses,
            ..
        } = self;
        side.step(usize::from(values.rate <= 0.0), values.time);
        let [least, most] = turning.ends;
        let time = values.time * speed.clamp(least, most);
        for (index, clip) in graph.turns.into_iter().enumerate() {
            if side.weight(index).is_some() {
                turns[index] = go_on(graph, clip, turns[index], time);
                graph.clips[clip].pose(turns[index], &mut desk.pair[index]);
            }
        }
        side.mix(&desk.pair, &mut desk.extra);
        mixing::add(&mut poses[Walk::Idle as usize], &desk.extra, share);
    }

    /// Returns how fast it turns on the spot now. It begins from rest in each frame, unless its waist is turned as far as it gets.
    fn turned(&self, waist: f64, gait: &Gait) -> f64 {
        let turning = &POSES.turning;
        let last = if waist.abs() == turning.stops {
            self.rate
        } else {
            0.0
        };
        nearer(last, gait.turn, gait.time, turning.pace)
    }

    /// Lets the state change and go on, and puts the poses of all states that count together.
    fn play(&mut self, values: &Values, is_falling: bool) {
        let [direction, speed] = values.way;
        let motion = Motion {
            speed,
            direction,
            is_falling,
        };
        let mut begins = [false; STATES];
        let is_open = |state, way| motion.opens(&POSES.bounds, state, way);
        self.machine
            .step(values.time, is_open, |state| begins[state] = true);
        for state in (0..STATES).filter(|state| begins[*state]) {
            self.begin_state(state);
        }
        for state in 0..STATES {
            if self.machine.needs(state) {
                self.show(state, values);
            }
        }
        self.machine.mix(&self.poses, &mut self.pose);
    }

    /// Lets a state begin anew.
    fn begin_state(&mut self, state: usize) {
        self.states[state].begin();
        if state == Walk::Idle as usize {
            self.side.restart();
            self.turns = [0.0; 2];
        }
    }

    /// Lets a state go on, and returns its pose. The blend spaces for running ahead take the speed as a share of the highest one, and those for
    /// running back as it is.
    fn show(&mut self, state: usize, values: &Values) {
        let Self {
            graph,
            states,
            desk,
            poses,
            ..
        } = self;
        let (part, pose) = (&mut states[state], &mut poses[state]);
        let [direction, speed] = values.way;
        let [ahead, back] = graph.walks;
        if state == Walk::Idle as usize {
            part.stand(graph, values, desk, pose);
            self.turn(values);
        } else if state == Walk::Forward as usize {
            let share = if values.most == 0.0 {
                0.0
            } else {
                speed / values.most
            };
            part.run(
                graph,
                (ahead, [direction, share * POSES.stride]),
                values,
                desk,
                pose,
            );
        } else if state == Walk::Backward as usize {
            part.run(graph, (back, values.way), values, desk, pose);
        } else {
            part.float(graph, values, desk, pose);
        }
    }
}

/// Notices what the later poses of a character need, at the start of its own step (`AnimTick`, 0x141062590).
pub(crate) fn notice(habit: &mut Habit, look: &Look, meet: &dyn Fn(Point, Point) -> Option<Point>) {
    let [yaw, pitch] = look.camera;
    let rises = look.middle.z > habit.height;
    habit.pitch = pitch;
    habit.height = look.middle.z;
    let [from, to] = probe([look.place, look.middle], look.up, look.velocity, rises);
    habit.hanging = hanging(from, meet(from, to));
    turn_waist(habit, look.velocity.length(), [look.front, yaw], look.time);
}

impl Dancer for Walker {
    fn begin(&mut self, weapon: Held) {
        self.machine.restart(Walk::Idle as usize);
        (0..STATES).for_each(|state| self.begin_state(state));
        self.rate = 0.0;
        self.waist = 0.0;
        self.grip = Point::default();
        self.late = None;
        self.take(weapon);
    }

    fn dance(&mut self, habit: &Habit, gait: &Gait, bones: Option<&mut Vec<Bone>>) {
        self.rate = self.turned(self.waist, gait);
        self.waist = habit.waist;
        let kind = self.weapon.kind;
        let values = Values {
            aim: [habit.waist, habit.pitch],
            way: [direction(gait.velocity, gait.body), gait.velocity.length()],
            most: gait.most,
            depth: gait.depth,
            kind,
            rate: self.rate,
            hanging: habit.hanging,
            time: gait.time,
        };
        self.play(&values, gait.is_falling);
        let Some(bones) = bones else {
            return;
        };
        if kind != POSES.apart {
            let reach = Reach {
                place: self.grip,
                ..self.graph.reach
            };
            reach.bend(
                &self.graph.joints,
                &mut self.pose,
                &mut self.desk.bones,
                1.0,
            );
        }
        whole(&self.graph.joints, &self.pose, bones);
    }

    fn wait(&mut self, time: f64, bones: &[Bone], scale: Point) {
        let Some(left) = self.late.map(|left| left - time) else {
            return;
        };
        self.late = (left > 0.0).then_some(left);
        if self.late.is_none() {
            self.grip = self.graph.grip(self.weapon, bones, scale);
        }
    }

    fn take(&mut self, weapon: Held) {
        self.weapon = weapon;
        self.late = self.late.or(Some(POSES.late));
    }
}

#[cfg(test)]
mod tests;
