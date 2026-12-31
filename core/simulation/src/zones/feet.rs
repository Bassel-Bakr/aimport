//! Moves the player and the bots of Aimbeast as capsules among all that is solid for them, as the movement component of that game does it
//! (0x1429ff830).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::crowd::{Blocker, carry};
use super::gait::Blank;
use super::rides::pull;
use super::{Run, footing};
use crate::SIMULATION;
use contracts::scenario::profiles::Movement;
use geometry::maths::Maths;
use geometry::space::{Point, Rotation};
use geometry::turns::{exact, quaternion};
use physics::PHYSICS;
use physics::ground::{Air, Gait, Legs, Meeting, Mode, Motor, Rest, Walker, Way};
use physics::heights::dice::Dice;
use physics::obstacles::{Capsule, Footing, Obstacles, Soles, Solids, kept};
use std::f64::consts::TAU;

/// What somebody of Aimbeast knows about its way among solids.
#[derive(Debug)]
pub(super) struct Feet {
    /// Its capsule.
    walker: Walker,
    /// The radius of its capsule, and half of its height.
    size: [f64; 2],
    /// How far the middle of its capsule is above that of its body, along its body.
    mount: f64,
    /// How many times in a frame the highest point of a jump divides its fall.
    peaks: usize,
    /// The speed of its jumps (`JumpVelocity`).
    jump: f64,
    /// The bodies of others that it cannot move through.
    others: Vec<Capsule>,
    /// These with their speeds.
    bodies: Vec<Blocker>,
    /// The direction from its lower end to its upper one.
    axis: Point,
    /// The direction ahead of its capsule, if that has one yet.
    front: Option<[f64; 2]>,
    /// How fast its capsule turned in its last frame, in radians per second.
    turn: f64,
    /// Where its middle was at the begin of its last frame, if nothing has put it somewhere since then.
    start: Option<Point>,
    /// The directions out of the sides that stopped it in its last frame.
    bumps: Vec<Point>,
    /// All that it met then.
    met: Vec<Meeting>,
    /// Whether it walked at the end of the last life of the same body, until it has begun to walk or to fall in this one.
    pub(super) has_walked: Option<bool>,
    /// Whether its game has switched off its collision, so that nothing is solid for it (`SetActorEnableCollision`).
    is_loose: bool,
}

/// A frame in which somebody has just reached a floor.
#[derive(Debug, Clone, Copy)]
pub(super) struct Landing {
    /// What is left of it.
    rest: Rest,
    /// What the air does in it.
    air: Air,
}

/// Returns the turn of a capsule with a direction ahead and one up, as the part of the engine keeps it that has it (0x142b10840 takes it from there).
fn facing([x, y]: [f64; 2], up: Point) -> Rotation {
    if up.z < 1.0 {
        let right = up.cross(Point::new(x, y, 0.0)).unit();
        return Rotation::from_axes([right.cross(up), right, up]);
    }
    exact(kept(quaternion([
        0.0,
        y.arctangent_over(x).to_degrees() as f32,
        0.0,
    ])))
}

impl Feet {
    /// Returns those of somebody with a capsule of this radius and half of a height, whose middle is so far above that of the body, who has not moved yet, whose fall the
    /// highest point of a jump can divide so often, and who jumps with a speed.
    pub(super) fn new((size, mount): ([f64; 2], f64), peaks: usize, jump: f64) -> Self {
        let mut walker = Walker::new(Capsule::upright(Point::default(), size));
        walker.is_player = true;
        Self {
            walker,
            axis: walker.capsule.axis,
            size,
            mount,
            peaks,
            jump,
            others: Vec::new(),
            bodies: Vec::new(),
            front: None,
            turn: 0.0,
            start: None,
            bumps: Vec::new(),
            met: Vec::new(),
            has_walked: Some(false),
            is_loose: false,
        }
    }

    /// Takes another size around its middle, which is so far above that of its body from now on, and returns the way of the body that this is. It is never lower than it is
    /// wide, and nothing moves it out of what it is in then but its next movement (`SetCapsuleSize`, 0x142b6a0e0).
    pub(super) fn fit(&mut self, [radius, half]: [f64; 2], mount: f64) -> Point {
        self.size = [radius.max(0.0), half.max(0.0).max(radius)];
        let way = self.axis * (std::mem::replace(&mut self.mount, mount) - mount);
        self.start = self.start.map(|start| start + way);
        way
    }

    /// Returns where the middle of its body is if that of its capsule is there.
    fn below(&self, middle: Point) -> Point {
        middle - self.axis * self.mount
    }

    /// Returns its capsule if the middle of its body is there.
    pub(super) fn capsule(&self, middle: Point) -> Capsule {
        let [radius, half] = self.size;
        Capsule {
            middle: middle + self.axis * self.mount,
            radius,
            half,
            axis: self.axis,
            turn: self.front.map(|front| facing(front, self.axis)),
            coat: 0.0,
        }
    }

    /// Takes the bodies of others that it cannot move through.
    pub(super) fn meet(&mut self, others: impl Iterator<Item = Blocker>) {
        self.bodies.clear();
        self.bodies.extend(others);
        self.others.clear();
        self.others
            .extend(self.bodies.iter().copied().map(Capsule::from));
    }

    /// Lets nothing be solid for it any more. It cannot walk then, and falls through everything (0x142a02c78 to 0x142a02c9e).
    pub(super) fn loosen(&mut self) {
        self.is_loose = true;
    }

    /// Tells whether nothing is solid for it.
    pub(super) fn is_loose(&self) -> bool {
        self.is_loose
    }

    /// Leans its capsule along a direction from its lower end to its upper one.
    pub(super) fn lean(&mut self, axis: Point) {
        self.axis = axis;
    }

    /// Turns its capsule for a frame of its game that is this long. Only at the end of that, the physics finds out how fast that was, the
    /// shorter way around (0x142eead50, and 0x18011a880 in `PhysX3_x64`).
    pub(super) fn look(&mut self, front: [f64; 2], frame: f64) {
        let [x, y] = self.front.replace(front).unwrap_or(front);
        self.turn =
            (x * front[1] - y * front[0]).arctangent_over(x * front[0] + y * front[1]) / frame;
    }

    /// Turns its capsule at once, which the physics does not take for a turn.
    pub(super) fn face(&mut self, front: [f64; 2]) {
        self.front = Some(front);
    }

    /// Returns the direction ahead of its capsule, if that has one yet.
    pub(super) fn front(&self) -> Option<[f64; 2]> {
        self.front
    }

    /// Returns how fast its capsule turned in its last frame, in radians per second.
    pub(super) fn turn(&self) -> f64 {
        self.turn
    }

    /// Notes where its middle is as a frame begins.
    pub(super) fn begin_frame(&mut self, middle: Point) {
        self.start = Some(middle);
    }

    /// Notes that something has put it somewhere, about which the physics does not think that it moved there.
    pub(super) fn jump(&mut self) {
        self.start = None;
    }

    /// Returns how fast its middle, which is here now, got there in its last frame, if a frame of its game is this long (0x18011a880 in `PhysX3_x64`).
    pub(super) fn drift(&self, middle: Point, frame: f64) -> Point {
        self.start
            .map_or_else(Point::default, |start| (middle - start) * (1.0 / frame))
    }

    /// Tells whether it met something in its last frame whose side does not lead up that much.
    pub(super) fn has_met(&self, steepest: f64) -> bool {
        self.met.iter().any(|met| met.side.z < steepest)
    }

    /// Returns the numbers of the others that it met then, if the side with which it met them does not lead up that much. The game tells
    /// both about it, and turns the side round for the other one (0x142b7f570, 0x142a349b0).
    pub(super) fn pushes(&self, steepest: f64) -> impl Iterator<Item = usize> {
        let met = self.met.iter().filter(move |met| -met.side.z < steepest);
        met.filter_map(|met| met.other)
    }

    /// Begins a frame where its middle is, with a speed. It walks if it stands, and falls otherwise.
    fn begin(&mut self, middle: Point, speed: Point, stands: bool) {
        let capsule = self.capsule(middle);
        let walker = &mut self.walker;
        walker.capsule = capsule;
        walker.speed = speed;
        walker.mode = if stands { Mode::Walking } else { Mode::Falling };
        if !stands {
            walker.floor = None;
        }
    }

    /// Forgets at the begin of a movement what it met in the last one.
    pub(super) fn forget(&mut self) {
        self.bumps.clear();
        self.met.clear();
    }

    /// Goes along with the thing with a number that carries it, among all that is solid, and returns where its middle is then. This is a movement as any
    /// other, but nothing of that thing stops it (0x142a110f8, 0x142b99290).
    pub(super) fn go_along(
        &mut self,
        (obstacles, thing): (&Obstacles, usize),
        middle: Point,
        way: Point,
        ways: &mut Vec<Way>,
    ) -> Point {
        let capsule = self.capsule(middle);
        let Self {
            walker,
            others,
            bumps,
            met,
            is_loose,
            ..
        } = self;
        walker.capsule = capsule;
        let mut solids = Solids {
            obstacles,
            others,
            trunks: &[],
            is_solid: !*is_loose,
            is_loose: false,
            bumps,
            met,
            ways,
            without: Some(thing),
        };
        walker.ride(&mut solids, way);
        let middle = walker.capsule.middle;
        self.below(middle)
    }

    /// Goes on with what it met in the last life of the same body, about which the game only tells after that has begun a new one (0x142bac76d).
    pub(super) fn remember(&mut self, last: &mut Self) {
        std::mem::swap(&mut self.met, &mut last.met);
    }
}

/// The legs of somebody in a game in which nobody carries others.
struct Loner<'a> {
    /// What its keys do.
    legs: Legs<'a>,
    /// The chance for its directions.
    dice: &'a mut Dice,
    /// The speed of its jumps.
    jump: f64,
    /// The bodies of others that it cannot move through.
    bodies: &'a [Blocker],
    /// What is solid in the map.
    obstacles: &'a Obstacles,
    /// On what it can stand.
    footing: Footing,
}

impl Motor for Loner<'_> {
    /// Changes its speed on the ground.
    fn walk(&mut self, speed: &mut Point, time: f64) {
        if self.legs.movement.acceleration < 0.0 {
            self.legs.turn_back(speed, time);
        } else {
            self.legs.walk(speed, time);
        }
    }

    /// Takes its share of its acceleration in the air for a whole fall.
    fn begin_fall(&mut self, speed: Point) -> bool {
        self.legs.begin_fall(speed)
    }

    /// Changes the level part of its speed in the air.
    fn fall(&mut self, speed: &mut Point, has_keys: bool, time: f64) {
        self.legs.fall(speed, has_keys, time);
    }

    /// Changes its speed while it flies along its view.
    fn fly(&mut self, speed: &mut Point, time: f64) {
        self.legs.fly(speed, time);
    }

    /// Jumps off in any direction (0x1429fd420, 0x1429faff0 and 0x1429fbd20), and takes the speed of the other one with it (0x1429fefff).
    /// If it would be too fast level, the whole speed with its part up is what gets cut to the limit (0x1429fd4e8 to 0x1429fd5a9).
    fn leave(&mut self, speed: Point, _other: usize, [place, feet]: [Point; 2]) -> Option<Point> {
        let numbers = &SIMULATION.zones_feet;
        let fastest = self.legs.movement.speed * numbers.push;
        let (y, x) = (self.dice.roll() * TAU).sine_cosine();
        let speed = speed + Point::new(x, y, numbers.lean).unit() * fastest;
        let part = if speed.x.hypotenuse(speed.y) > fastest {
            fastest / speed.length()
        } else {
            1.0
        };
        let up = self.jump * numbers.up;
        Some(Point::new(speed.x * part, speed.y * part, up) + carry(self.bodies, place, feet))
    }

    /// Takes the speed of the thing along on which it stood with its middle there.
    fn lose(&mut self, capsule: &Capsule, before: Point) -> Point {
        if !self.obstacles.can_change() {
            return Point::default();
        }
        let base = self.obstacles.base(
            &Capsule {
                middle: before,
                ..*capsule
            },
            self.footing,
        );
        base.map_or_else(Point::default, |base| pull(self.obstacles, base, capsule))
    }
}

impl Run<'_> {
    /// Tells whether a floor has carried the body that the game has made at the origin. It walks from then on, and nothing changes that before its first life:
    /// its controller has it for a moment (`PlacedInWorldOrSpawned` in `AB_M_BOT`, 0x142b46490, 0x142a09240), and without one it does not move (0x142a0f4e7).
    pub(super) fn has_lain(&self, blank: Blank) -> bool {
        let walker = Walker::new(Capsule::upright(
            Point::default(),
            [blank.radius, blank.half],
        ));
        let (bumps, met, ways) = (&mut Vec::new(), &mut Vec::new(), &mut Vec::new());
        let obstacles = self.traveler.obstacles;
        let solids = Solids {
            obstacles,
            others: &[],
            trunks: &[],
            is_solid: true,
            is_loose: false,
            bumps,
            met,
            ways,
            without: None,
        };
        walker.is_carried(
            &Gait::new(blank.step, blank.least),
            &Soles {
                solids,
                is_flat: false,
            },
        )
    }

    /// Begins to walk or to fall, if it has not done so in this life (0x142c023d0 and 0x142b46490).
    pub(super) fn wake(&mut self, movement: &Movement) {
        if let Some(has_walked) = self.feet.as_mut().and_then(|feet| feet.has_walked.take()) {
            self.take_turn(movement, Default::default(), |walker, gait, soles, legs| {
                walker.wake(gait, soles, legs, has_walked)
            });
        }
    }

    /// Begins to walk on the floor that is there (`SetMovementMode`, 0x142a09ad0).
    pub(super) fn alight(&mut self, movement: &Movement) {
        self.climb.speed = 0.0;
        self.take_turn(movement, Default::default(), |walker, gait, soles, legs| {
            walker.stand(gait, soles, legs)
        });
    }

    /// Stands at the begin of a run if something is close enough below it. Otherwise it falls from rest (`Toggle Freeze Character` 217 to 572 in
    /// `AB_C_Trainer`, after `ReloadConfig` 145).
    pub(super) fn thaw(&mut self, movement: &Movement) {
        let below = self
            .traveler
            .obstacles
            .way(self.middle(), Point::new(0.0, 0.0, -1.0));
        let most = self.half() + SIMULATION.zones_hero.close;
        if below.is_some_and(|way| way <= most) {
            self.alight(movement);
        }
    }

    /// Moves for a frame by the rules of the game, where its keys lead it along these directions ahead and to the right. When it reaches a floor, it stops
    /// in the middle of that, because the game tells about it before anything else happens (0x142a04a46). [`Run::go_on`] does the rest.
    pub(super) fn tread(
        &mut self,
        movement: &Movement,
        way: ([f64; 2], [[f64; 2]; 2]),
    ) -> Option<Landing> {
        let air = Air {
            pull: movement.gravity,
            fastest: PHYSICS.heights.fastest_fall,
            is_light: false,
            keeps_fall: false,
            skips_landing: false,
            peaks: 0,
        };
        self.move_on(
            movement,
            way,
            Landing {
                rest: Rest::whole(self.frame),
                air,
            },
        )
    }

    /// Begins to walk where it has landed, and moves for the rest of that frame, until it lands once more.
    pub(super) fn go_on(
        &mut self,
        movement: &Movement,
        way: ([f64; 2], [[f64; 2]; 2]),
        landing: Landing,
    ) -> Option<Landing> {
        let settles = self.take_turn(movement, way, |walker, gait, soles, legs| {
            walker.land(gait, &landing.air, soles, legs);
            walker.mode == Mode::Walking
        });
        if settles == Some(true) {
            self.spring.land();
        }
        self.move_on(movement, way, landing)
    }

    /// Moves for the rest of a frame, until it reaches a floor.
    fn move_on(
        &mut self,
        movement: &Movement,
        way: ([f64; 2], [[f64; 2]; 2]),
        Landing { rest, mut air }: Landing,
    ) -> Option<Landing> {
        self.body.follow(movement, way.0);
        let rest = self.take_turn(movement, way, |walker, gait, soles, legs| {
            walker.act_until_landing((gait, &mut air), soles, legs, rest)
        });
        rest.flatten().map(|rest| Landing { rest, air })
    }

    /// Lets its capsule do something among all that is solid with its legs, whose keys lead it along these directions, and is where that has
    /// got to then. Without any acceleration, no key counts (0x1429f3161), and with one below 0, they do in no fall (0x1429fb3c2).
    fn take_turn<T>(
        &mut self,
        movement: &Movement,
        (keys, front): ([f64; 2], [[f64; 2]; 2]),
        turn: impl FnOnce(&mut Walker, &Gait, &mut Soles<'_>, &mut Loner<'_>) -> T,
    ) -> Option<T> {
        let (middle, speed, stands) = (self.middle(), self.speed(), self.climb.stands);
        let (is_flat, obstacles) = (self.is_flat, self.traveler.obstacles);
        let feet = self.feet.as_mut()?;
        feet.begin(middle, speed, stands);
        let keys = if movement.acceleration == 0.0 {
            Default::default()
        } else {
            keys
        };
        let least = movement.steepest_slope.to_radians().cosine();
        let gait = Gait {
            peaks: feet.peaks,
            ..Gait::new(movement.step_height, least)
        };
        let Feet {
            walker,
            others,
            bodies,
            jump,
            bumps,
            met,
            is_loose,
            ..
        } = feet;
        let (others, bodies) = (&*others, &*bodies);
        let solids = Solids {
            obstacles,
            others,
            trunks: &[],
            is_solid: !*is_loose,
            is_loose: false,
            bumps,
            met,
            ways: &mut self.ways,
            without: None,
        };
        let mut soles = Soles { solids, is_flat };
        let legs = Legs {
            body: &mut self.body,
            movement,
            keys,
            front,
            soaring: None,
            control: movement.air_control,
        };
        let footing = footing(self.traveler.character);
        let mut legs = Loner {
            legs,
            dice: &mut self.dice,
            jump: *jump,
            bodies,
            obstacles,
            footing,
        };
        let told = turn(walker, &gait, &mut soles, &mut legs);
        let walker = *walker;
        self.arrive(&walker);
        Some(told)
    }

    /// Is where its capsule has got to in a frame.
    fn arrive(&mut self, walker: &Walker) {
        let Walker {
            capsule,
            speed,
            wanted,
            floor,
            mode,
            ..
        } = walker;
        let feet = self.feet.as_ref();
        self.shift(feet.map_or(capsule.middle, |feet| feet.below(capsule.middle)));
        self.body.speed = [speed.x, speed.y];
        self.body.wanted = [wanted.x, wanted.y];
        (self.climb.speed, self.climb.wanted) = (speed.z, wanted.z);
        self.climb.stands = *mode == Mode::Walking;
        let floor = floor.filter(|floor| floor.walks);
        self.out = floor.map_or(Point::new(0.0, 0.0, 1.0), |floor| floor.hit.side);
    }
}
