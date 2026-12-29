//! The parts of a body that things in the game touch (0x141060dd0, 0x141061940, 0x141060350 and 0x14104ea50 in KovaaKs,
//! docs/porting-followup.md, C-107). A pillar is not round there: the body `SM_CylinderBody` that zones and shots meet has eight
//! sides, so that its width depends on where a character looks.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

mod depths;
mod meshes;

use geometry::maths::Maths;
use meshes::round_way;
pub use meshes::{Cloth, Dress, Shaped, Worn};

use crate::SIMULATION;
use crate::growth::{of_ball, part, takes};
use contracts::scenario::profiles::Shape;
use geometry::gaps::gap;
use geometry::mesh::{Part as MeshPart, Placement};
use geometry::solid::{Shape as Solidity, Solid, Surface};
use geometry::space::{Point, Rotation, bounds};
use physics::PHYSICS;
use physics::obstacles::{Capsule, Hull, Probe, Ray, Trunk, side, sweep};

/// How many corners a box has.
const CORNERS: usize = 8;

/// The number of the axis along a pillar among those of its sides.
const UP: usize = 2;

/// The corners of a box.
pub type Corners = [Point; CORNERS];

/// The corners of a pillar.
pub type Edges = [Point; 16];

/// The parts of a body with its head, in the order in which the game notices what they touch.
pub type Limbs = [Option<Limb>; 4];

/// A part of a body.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Part {
    /// A ball, or a pillar with a ball at each end.
    Round {
        /// The middle of the ball at the bottom and of that at the top.
        ends: [Point; 2],
        /// The radius.
        radius: f64,
    },
    /// A box. The corners of its floor come first.
    Block(Corners),
    /// A pillar with eight sides.
    Pillar(Edges),
    /// The body of a mesh out of the files of the game.
    Mesh(Shaped),
}

/// A part of a body, and whether it is the head.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limb {
    /// The part.
    pub part: Part,
    /// Whether a hit there is one of the head.
    pub is_head: bool,
}

/// A head as a ball.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Head {
    /// Its radius.
    pub radius: f64,
    /// The gap between it and the body.
    pub gap: f64,
}

/// What a body is made of. Its middle is that of its body and its head together.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Build {
    /// The head, if it has one.
    pub head: Option<Head>,
    /// What shots and zones hit.
    pub flesh: Husk,
    /// What only projectiles hit, on top of the parts of the body.
    pub husk: Husk,
    /// Whether only hits in the head do anything (`HeadshotOnly` in KovaaKs).
    pub is_only_head: bool,
}

/// The profile of the shapes that everything hits, or of those that only projectiles hit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Husk {
    /// The shape of the body.
    pub shape: Shape,
    /// Half of its width.
    pub radius: f64,
    /// Its height.
    pub height: f64,
    /// How far its middle is above that of the character.
    pub lift: f64,
    /// The sizes that are written for its head, if any are.
    pub cap: Option<Cap>,
    /// Whether anything hits its head. Projectiles do if the body has a head, whatever their own profile says (0x14104e5c0 and 0x141069600).
    pub has_head: bool,
    /// The meshes that each profile gives them first (0x141050fa0), if somebody knows them.
    pub usual: Option<Worn>,
    /// The meshes that they have after that, if somebody knows them. A model that is made of the shapes brings its own.
    pub dress: Option<Worn>,
    /// How much smaller the program makes these meshes, if they are larger than the usual ones.
    pub trim: Option<Trim>,
}

/// How much smaller the program makes meshes that are larger than the usual ones (0x141060dd0 and 0x141060350). It gives the head of a ball the size of
/// its body then (0x141060671). Boxes stay as they are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trim {
    /// The scale of balls and heads, and of the body of a cylinder to its sides.
    pub round: f64,
    /// The scale of the body of a cylinder upwards.
    pub high: f64,
}

/// The head of such shapes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cap {
    /// Its radius.
    pub radius: f64,
    /// How far its middle is above that of the body: what stays the same, and what gets less when the character crouches.
    pub rise: [f64; 2],
}

/// A piece of such shapes.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Piece {
    /// Its width and its height, if its mesh is as large as the usual one.
    size: [f64; 2],
    /// How much wider and higher its mesh is made in addition, because it is not.
    trim: [f64; 2],
    /// How far its middle is above that of the character.
    lift: f64,
    /// The size that its body in the physics has got last.
    grown: Grown,
    /// The scale that its mesh had as that body was made. The middle of the body stays where it was then (0x142e7d7c0 and 0x142e8a520).
    born: [f64; 2],
}

/// A size that a body has got (0x142e8a520).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Grown {
    /// The width and the height of the piece then.
    size: [f64; 2],
    /// How much wider and higher its mesh was made in addition.
    trim: [f64; 2],
    /// How wide and how high its character was then, compared to what is written for it.
    scale: [f64; 2],
}

/// The pieces that a character has for every shape, with the sizes that they got last (0x141073510 and 0x141072490). They stay when the
/// character gets another profile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shells {
    /// For which profile and which share of the height of the character the pieces got their sizes last.
    fitted: Option<(Husk, f64)>,
    /// The body and the head of a box.
    block: [Piece; 2],
    /// The body and the head of a ball.
    ball: [Piece; 2],
    /// The body, the head, the upper and the lower ball of a cylinder.
    cylinder: [Piece; 4],
}

impl Piece {
    /// Returns a piece as a new character has it, with a scale of its mesh and how far its middle is above that of the character
    /// (0x14105d270, which the Blueprint of a character does not change).
    fn new([scale, lift]: [f64; 2]) -> Self {
        let size = [SIMULATION.arena_bodies.mesh * scale; 2];
        let trim = [1.0; 2];
        Self {
            size,
            trim,
            lift,
            grown: Grown {
                size,
                trim,
                scale: [1.0; 2],
            },
            born: [scale; 2],
        }
    }

    /// Gets a size with a trim, and a place above the middle of its character.
    fn take(&mut self, size: [f64; 2], trim: [f64; 2], lift: f64) {
        (self.size, self.trim, self.lift) = (size, trim, lift);
    }

    /// Gets a new body in the physics, which is as large as it is on a character that is this wide and this high, compared to what is written for it
    /// (0x142b23f20 and 0x142b6fcc0).
    fn begin(&mut self, scale: [f64; 2]) {
        self.grown = self.now(scale);
        self.born = self.grown.whole();
    }

    /// Returns the size that a new body of it gets on a character with a scale.
    fn now(&self, scale: [f64; 2]) -> Grown {
        Grown {
            size: self.size,
            trim: self.trim,
            scale,
        }
    }

    /// Lets its body follow its size on a character with a scale, if the body notices such a small change (0x142e8a520). A ball keeps the smallest part of
    /// its last scale for that.
    fn grow(&mut self, (scale, follows_all): ([f64; 2], bool), is_ball: bool) {
        let (last, now) = (self.grown.whole(), self.now(scale));
        let last = if is_ball { of_ball(last) } else { last };
        if takes(last, now.whole(), follows_all) {
            self.grown = now;
        }
    }

    /// Makes it so small that it is out of the way, but leaves it where it is. How wide and how high its character is compared to what is
    /// written for it does not count for that (0x14106fba0 and 0x142b9bb20).
    fn shrink(&mut self, scale: [f64; 2]) {
        let bodies = &SIMULATION.arena_bodies;
        self.trim = [1.0; 2];
        self.size = scale.map(|scale| {
            if scale.abs() > bodies.nothing {
                bodies.mesh * bodies.shrunk / scale
            } else {
                0.0
            }
        });
    }

    /// Returns it as a ball on a character with a middle and a scale, before it gets the smaller number of that, or as the mesh that it has instead.
    fn ball(
        &self,
        middle: Point,
        sides: [Point; 2],
        scale: [f64; 2],
        cloth: Option<&'static Cloth>,
    ) -> Part {
        self.dressed(middle, sides, scale, cloth)
            .unwrap_or_else(|| {
                let [width, height] = self.grown.before([scale[0].min(scale[1]); 2]);
                round(self.middle(middle), [width.min(height) / 2.0, 0.0])
            })
    }

    /// Returns the mesh that it has on a character with a middle, before it gets the scale of that, if it has one. Its body has the size that it took
    /// over last, like that of any other piece (0x142e8a520).
    fn dressed(
        &self,
        middle: Point,
        sides: [Point; 2],
        scale: [f64; 2],
        cloth: Option<&'static Cloth>,
    ) -> Option<Part> {
        let (size, trim) = (self.grown.before(scale), self.grown.trim);
        let scales =
            std::array::from_fn(|axis| size[axis] * trim[axis] / SIMULATION.arena_bodies.mesh);
        cloth.map(|cloth| Part::Mesh(cloth.on(self.middle(middle), sides, scales)))
    }

    /// Returns it as a box on a character with a middle, before it gets the scale of that, or as the mesh that it has instead.
    fn block(
        &self,
        middle: Point,
        sides: [Point; 2],
        scale: [f64; 2],
        cloth: Option<&'static Cloth>,
    ) -> Part {
        let usual = || block(self.middle(middle), self.grown.before(scale), sides);
        self.dressed(middle, sides, scale, cloth)
            .unwrap_or_else(usual)
    }

    /// Returns where the middle of its body is, seen from its place, with the mesh that it has.
    fn core(&self, cloth: Option<&Cloth>) -> Point {
        cloth.map_or(Point::default(), |cloth| cloth.core(self.born))
    }

    /// Returns its middle on a character with a middle.
    fn middle(&self, middle: Point) -> Point {
        middle + Point::new(0.0, 0.0, self.lift)
    }
}

impl Grown {
    /// Returns the scale of the mesh of the piece.
    fn whole(&self) -> [f64; 2] {
        std::array::from_fn(|axis| {
            self.size[axis] * self.trim[axis] * self.scale[axis] / SIMULATION.arena_bodies.mesh
        })
    }

    /// Returns the size without its trim that becomes this one with a scale.
    fn before(&self, scale: [f64; 2]) -> [f64; 2] {
        std::array::from_fn(|axis| self.size[axis] * part(self.scale[axis], scale[axis]))
    }
}

impl Default for Shells {
    /// Returns the pieces for projectiles of a character that never got a size.
    fn default() -> Self {
        let [plain, ..] = SIMULATION.arena_bodies.cylinder;
        Self {
            fitted: None,
            block: [Piece::new(plain); 2],
            ball: [Piece::new(plain); 2],
            cylinder: SIMULATION.arena_bodies.cylinder.map(Piece::new),
        }
    }
}

impl Shells {
    /// Returns those that everything hits. The head of a ball is somewhere else there.
    pub fn flesh() -> Self {
        let mut own = Self::default();
        let [_, crown] = &mut own.ball;
        crown.lift = SIMULATION.arena_bodies.crown;
        own
    }

    /// Returns all pieces: those of a box, of a ball and of a cylinder.
    fn all(&mut self) -> impl Iterator<Item = &mut Piece> {
        self.block
            .iter_mut()
            .chain(&mut self.ball)
            .chain(&mut self.cylinder)
    }

    /// Lets the pieces begin with a profile, for a character with a scale (0x1410717e0). Their collision goes off and on for that, which gives each a new
    /// body in the physics (0x141071190), and they get their sizes again.
    pub fn renew(&mut self, scale: [f64; 2]) {
        self.fitted = None;
        self.all().for_each(|piece| piece.begin(scale));
    }

    /// Puts the model on the pieces that everything hits. All of them get the usual meshes in the middle of the character, as large as these are
    /// (0x141050fa0 and 0x142b97cc0), and then those of the model. A piece with another mesh has a new body by that (0x142bc4a10), and all others only
    /// follow. The sizes of the profile come after that.
    pub fn lay(&mut self, husk: &Husk, size: ([f64; 2], bool)) {
        let (scale, _) = size;
        self.fitted = None;
        let [usual, own] =
            [husk.usual, husk.dress].map(|worn| worn.map(Worn::all).unwrap_or_default());
        let mesh = [SIMULATION.arena_bodies.mesh; 2];
        for ((piece, is_ball), is_same) in self.all().zip(own.balls()).zip(own.is_same(&usual)) {
            piece.take(mesh, [1.0; 2], 0.0);
            if is_same {
                piece.grow(size, is_ball);
            } else {
                piece.begin(scale);
            }
        }
    }

    /// Gives the pieces the sizes of a profile, for a character that crouches to a share of its height and has a scale. That happens only if the
    /// profile or the share is a new one. The pieces of all other shapes may get tiny, as those do that only projectiles hit. The bodies of all pieces
    /// follow, unless that changes them too little and they do not follow all changes (0x142e8a520). A character that never got a size has no share.
    pub fn fit(&mut self, husk: &Husk, share: Option<f64>, size: ([f64; 2], bool), shrinks: bool) {
        if let Some(share) = share
            && self.fitted.replace((*husk, share)) != Some((*husk, share))
        {
            self.size_up(husk, share, size.0, shrinks);
        }
        let balls = husk.dress.map(Worn::all).unwrap_or_default().balls();
        self.all()
            .zip(balls)
            .for_each(|(piece, is_ball)| piece.grow(size, is_ball));
    }

    /// Gives the pieces these sizes. If the shapes are too low for their width, nothing changes, which the game reckons in numbers of 32 bits
    /// (0x141073510, 0x141072490 and 0x141065d70).
    fn size_up(&mut self, husk: &Husk, share: f64, scale: [f64; 2], shrinks: bool) {
        let (width, height) = (2.0 * husk.radius, husk.height * share);
        if ((height / 2.0) as f32) < husk.radius as f32 {
            return;
        }
        let head = husk.cap.map(
            |Cap {
                 radius,
                 rise: [own, trunk],
             }| ([2.0 * radius; 2], own + trunk * share),
        );
        let shrink = |piece: &mut Piece| {
            if shrinks {
                piece.shrink(scale);
            }
        };
        let (round, high) = husk.trim.map_or((1.0, 1.0), |trim| (trim.round, trim.high));
        let Self {
            block,
            ball,
            cylinder,
            ..
        } = self;
        let (crown, trim, widest) = match husk.shape {
            Shape::Box => {
                ball.iter_mut().chain(cylinder).for_each(shrink);
                block[0].take([width, height], [1.0; 2], husk.lift);
                (&mut block[1], [1.0; 2], None)
            }
            Shape::Sphere => {
                block.iter_mut().chain(cylinder).for_each(shrink);
                ball[0].take([width; 2], [round; 2], husk.lift);
                (&mut ball[1], [round; 2], husk.trim.map(|_| [width; 2]))
            }
            Shape::Cylinder => {
                block.iter_mut().chain(ball).for_each(shrink);
                let end = height / 2.0 - husk.radius;
                cylinder[0].take([width, height - width], [round, high], husk.lift);
                cylinder[2].take([width; 2], [round; 2], husk.lift + end);
                cylinder[3].take([width; 2], [round; 2], husk.lift - end);
                (&mut cylinder[1], [round; 2], None)
            }
        };
        if let Some((size, rise)) = head {
            crown.take(widest.unwrap_or(size), trim, husk.lift + rise);
        }
    }

    /// Returns how far the shapes with this profile are above the middle of the character, in the order of [`Shells::limbs`].
    pub fn lifts(&self, husk: &Husk) -> [f64; 4] {
        self.used(husk)
            .map(|used| used.map_or(0.0, |(piece, _)| piece.lift))
    }

    /// Returns where the middles of the bodies of these shapes are, each seen from the place of the shape on a character that looks along the x axis. Only
    /// meshes have one beside it.
    pub fn cores(&self, husk: &Husk) -> [Point; 4] {
        self.used(husk)
            .map(|used| used.map_or(Point::default(), |(piece, cloth)| piece.core(cloth)))
    }

    /// Returns the pieces that a profile uses with the meshes that they have, in the order of [`Shells::limbs`].
    fn used(&self, husk: &Husk) -> [Option<(&Piece, Option<&'static Cloth>)>; 4] {
        let dress = husk.dress.map(Worn::all).unwrap_or_default();
        match husk.shape {
            Shape::Box => [
                Some((&self.block[1], dress.block[1])),
                Some((&self.block[0], dress.block[0])),
                None,
                None,
            ],
            Shape::Sphere => [
                Some((&self.ball[0], dress.ball[0])),
                Some((&self.ball[1], dress.ball[1])),
                None,
                None,
            ],
            Shape::Cylinder => [2, 3, 1, 0].map(|index: usize| {
                self.cylinder
                    .get(index)
                    .zip(dress.cylinder.get(index).copied())
            }),
        }
    }

    /// Returns the same for the shapes of [`Shells::rest`].
    pub fn spare_lifts(&self) -> [f64; 4] {
        let ([ball, cap], [block, crown]) = (&self.ball, &self.block);
        [ball, cap, crown, block].map(|piece| piece.lift)
    }

    /// Returns the same as [`Shells::cores`] for them.
    pub fn spare_cores(&self, husk: &Husk) -> [Point; 4] {
        let dress = husk.dress.map(Worn::all).unwrap_or_default();
        let ([ball, cap], [block, crown]) = (&self.ball, &self.block);
        let ([sphere, top], [cube, lid]) = (dress.ball, dress.block);
        [
            ball.core(sphere),
            cap.core(top),
            crown.core(lid),
            block.core(cube),
        ]
    }

    /// Returns the ball and the box with their heads, in the order in which the game made them. A character that never got a profile has them on top of
    /// its cylinder (0x14105d270). What the numbers mean is the same as in [`Shells::limbs`].
    pub fn rest(&self, husk: &Husk, middle: Point, yaw: f64, scale: [f64; 2]) -> Limbs {
        let place = (middle, sides(yaw), scale);
        let dress = husk.dress.map(Worn::all).unwrap_or_default();
        let ([ball, cap], [block, crown]) = (
            self.balls(place, dress.ball),
            self.blocks(place, dress.block),
        );
        [body(ball), head(cap), head(crown), body(block)]
    }

    /// Returns the body and the head of the box at a middle, with the directions ahead and to the right and a scale.
    fn blocks(
        &self,
        (middle, sides, scale): (Point, [Point; 2], [f64; 2]),
        [cloth, cap]: [Option<&'static Cloth>; 2],
    ) -> [Part; 2] {
        let [trunk, crown] = &self.block;
        [
            trunk.block(middle, sides, scale, cloth),
            crown.block(middle, sides, scale, cap),
        ]
    }

    /// Returns the ball and its head in the same way.
    fn balls(
        &self,
        (middle, sides, scale): (Point, [Point; 2], [f64; 2]),
        [cloth, cap]: [Option<&'static Cloth>; 2],
    ) -> [Part; 2] {
        let [trunk, crown] = &self.ball;
        [
            trunk.ball(middle, sides, scale, cloth),
            crown.ball(middle, sides, scale, cap),
        ]
    }

    /// Returns the shapes on a character with this profile and middle that looks to a side in degrees (0x14104e5c0 and 0x14104ea50). They have the
    /// sizes that become those of their bodies with the scale of the character.
    pub fn limbs(&self, husk: &Husk, middle: Point, yaw: f64, scale: [f64; 2]) -> Limbs {
        let sides = sides(yaw);
        let place = (middle, sides, scale);
        let dress = husk.dress.map(Worn::all).unwrap_or_default();
        let head = |part| head(part).filter(|_| husk.has_head);
        match husk.shape {
            Shape::Box => {
                let [trunk, crown] = self.blocks(place, dress.block);
                [head(crown), body(trunk), None, None]
            }
            Shape::Sphere => {
                let [trunk, crown] = self.balls(place, dress.ball);
                [body(trunk), head(crown), None, None]
            }
            Shape::Cylinder => {
                let ([trunk, crown, top, bottom], [cloth, cap, upper, lower]) =
                    (&self.cylinder, dress.cylinder);
                let usual = || pillar(trunk.middle(middle), trunk.grown.before(scale), sides);
                let pillar = trunk
                    .dressed(middle, sides, scale, cloth)
                    .unwrap_or_else(usual);
                let part = |piece: &Piece, cloth| piece.ball(middle, sides, scale, cloth);
                [
                    body(part(top, upper)),
                    body(part(bottom, lower)),
                    head(part(crown, cap)),
                    body(pillar),
                ]
            }
        }
    }
}

impl From<Capsule> for Part {
    /// Returns the body of a capsule.
    fn from(
        Capsule {
            middle,
            radius,
            half,
            axis,
            ..
        }: Capsule,
    ) -> Self {
        let straight = axis * (half - radius).max(0.0);
        Self::Round {
            ends: [middle - straight, middle + straight],
            radius,
        }
    }
}

impl Limb {
    /// Returns it on a character with a middle that is this wide and this high compared to what is written for it. A ball stays a ball, and
    /// gets the smaller size of both (0x142e731e0).
    fn resized(self, middle: Point, [width, height]: [f64; 2]) -> Self {
        let size = Point::new(width, width, height);
        self.moved(width.min(height), |place| {
            middle + (place - middle).scaled(size)
        })
    }

    /// Returns it with each of its corners somewhere else, and so many times as thick if it is round.
    fn moved(self, scale: f64, place: impl Fn(Point) -> Point) -> Self {
        let part = match self.part {
            Part::Round { ends, radius } => Part::Round {
                ends: ends.map(place),
                radius: radius * scale,
            },
            Part::Block(corners) => Part::Block(corners.map(place)),
            Part::Pillar(corners) => Part::Pillar(corners.map(place)),
            Part::Mesh(mesh) => Part::Mesh(mesh.moved(place)),
        };
        Self { part, ..self }
    }
}

/// What gives a part with flat sides its form.
#[derive(Debug, Clone, Copy)]
pub enum Mold {
    /// One of those that [`forms`] returns, with its number.
    Own(usize),
    /// A mesh of a model.
    Cloth(&'static Hull),
}

/// Returns a body of each form that a part with flat sides can have without a model, with the corners of its mesh: a box and a pillar.
pub fn forms() -> [Option<Trunk>; 2] {
    let solid = |corners: &[Point]| {
        let part = MeshPart::convex(corners);
        let whole = Placement {
            position: Point::default(),
            rotation: Rotation::default(),
            scale: Point::new(1.0, 1.0, 1.0),
        };
        part.fill(&whole, Surface::Wall)
    };
    let block = Solid {
        shape: Solidity::Box,
        size: Point::new(1.0, 1.0, 1.0),
        ..solid(&unit())
    };
    let pillar = SIMULATION
        .arena_bodies
        .pillar
        .map(|[x, y, z]| Point::new(x, y, z));
    let unit = SIMULATION.arena_bodies.mesh;
    [
        Trunk::new(0, &block, unit),
        Trunk::new(1, &solid(&pillar), unit),
    ]
}

/// Returns the corners of a box whose sides are 1 long, around the origin.
fn unit() -> Corners {
    corners(
        Point::default(),
        [
            Point::new(0.5, 0.0, 0.0),
            Point::new(0.0, 0.5, 0.0),
            Point::new(0.0, 0.0, 0.5),
        ],
    )
}

/// Returns where a mesh with some corners is so that these are at some places, for the directions of its axes there.
fn placed(mesh: &[Point], places: &[Point], axes: [Point; 3]) -> Placement {
    let ends = |all: &[Point], axis: Point| {
        let levels = all.iter().map(|corner| axis.dot(*corner));
        levels.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), level| {
            (low.min(level), high.max(level))
        })
    };
    let own = [
        Point::new(1.0, 0.0, 0.0),
        Point::new(0.0, 1.0, 0.0),
        Point::new(0.0, 0.0, 1.0),
    ];
    let lines: [_; 3] = std::array::from_fn(|axis| {
        let ((low, high), (from, to)) = (ends(mesh, own[axis]), ends(places, axes[axis]));
        let scale = (to - from) / (high - low);
        (scale, from - low * scale)
    });
    Placement {
        position: axes
            .iter()
            .zip(lines)
            .fold(Point::default(), |sum, (axis, (_, far))| sum + *axis * far),
        rotation: Rotation::from_axes(axes),
        scale: Point::from(lines.map(|(scale, _)| scale)),
    }
}

impl Part {
    /// Returns the part of a way after which a line meets it, and the direction out of it there. One that begins in it is there at once, and that
    /// direction leads back then. One that is hardly long meets nothing (0x142b0afd0).
    fn cut(&self, from: Point, way: Point) -> Option<(f64, Point)> {
        let ray = Ray::new(from, way);
        if ray.length <= PHYSICS.obstacles_traces.least {
            return None;
        }
        let met = match self {
            Self::Round { ends, radius } => ray.round(*ends, *radius),
            Self::Block(corners) => ray.block(corners),
            Self::Pillar(corners) => {
                let axes = all_axes(corners);
                let shares = shares(corners);
                let sides = faces(corners, &axes).enumerate();
                let (far, side) =
                    ray.convex(sides.map(|(side, (out, far))| {
                        (out, far, shares[usize::from(side / 2 == UP)])
                    }))?;
                side.map_or_else(
                    || ray.inside(),
                    |side| faces(corners, &axes).nth(side).map(|(out, _)| (far, out)),
                )
            }
            Self::Mesh(mesh) => mesh.cut(&ray),
        };
        met.map(|(far, out)| (far / ray.length, out))
    }

    /// Returns its search through the tree of a map while it stays where it is.
    pub fn probe(&self) -> Probe {
        let Some((mold, place)) = self.trunk() else {
            return self
                .capsule()
                .map_or(Probe::line(Point::default(), Point::default()), |capsule| {
                    Probe::staying(&capsule)
                });
        };
        let (low, high) = match mold {
            Mold::Own(0) => bounds(&unit()),
            Mold::Own(_) => bounds(
                &SIMULATION
                    .arena_bodies
                    .pillar
                    .map(|[x, y, z]| Point::new(x, y, z)),
            ),
            Mold::Cloth(hull) => bounds(&hull.corners),
        };
        let middle = place.position
            + place
                .rotation
                .apply(((low + high) * 0.5).scaled(place.scale));
        let half = ((high - low) * 0.5).scaled(place.scale);
        Probe::block(middle, place.rotation, half, matches!(mold, Mold::Own(0)))
    }

    /// Returns its form and where that is, if it has flat sides.
    pub fn trunk(&self) -> Option<(Mold, Placement)> {
        match self {
            Self::Round { .. } => None,
            Self::Mesh(mesh) => Some(mesh.mold()),
            Self::Block(corners) => Some((Mold::Own(0), placed(&unit(), corners, axes(corners)))),
            Self::Pillar(corners) => {
                let up = rise(corners);
                let edge = corners[0] - corners[1];
                let right = (edge - up * edge.dot(up)).unit();
                let mesh = SIMULATION
                    .arena_bodies
                    .pillar
                    .map(|[x, y, z]| Point::new(x, y, z));
                Some((
                    Mold::Own(1),
                    placed(&mesh, corners, [right.cross(up), right, up]),
                ))
            }
        }
    }

    /// Tells whether it is round.
    pub fn is_round(&self) -> bool {
        matches!(self, Self::Round { .. })
    }

    /// Returns it as a capsule, if it is round.
    pub fn capsule(&self) -> Option<Capsule> {
        let Self::Round {
            ends: [low, high],
            radius,
        } = *self
        else {
            return None;
        };
        let straight = (high - low).length() * 0.5;
        let axis = if straight > 0.0 {
            (high - low).unit()
        } else {
            Point::new(0.0, 0.0, 1.0)
        };
        Some(Capsule {
            middle: (low + high) * 0.5,
            radius,
            half: straight + radius,
            axis,
            turn: None,
            coat: 0.0,
        })
    }

    /// Returns the part of a way after which a ball meets it, and the direction out of it there, if it does and is not in it before.
    pub fn stop(&self, place: Point, radius: f64, way: Point) -> Option<(f64, Point)> {
        if radius <= 0.0 {
            return self.cut(place, way).filter(|(part, _)| *part > 0.0);
        }
        let ball = |step| [place + step];
        match self {
            Self::Round { ends, radius: own } => {
                let thicker = Self::Round {
                    ends: *ends,
                    radius: radius + own,
                };
                thicker.cut(place, way).filter(|(part, _)| *part > 0.0)
            }
            Self::Block(corners) => sweep(ball, corners, radius, way),
            Self::Pillar(corners) => sweep(ball, corners, radius, way),
            Self::Mesh(mesh) => mesh.stop(place, radius, way),
        }
    }

    /// Returns the direction out of the side with which it stops a ball at a place on its way, for the direction out of it there. Something
    /// round has no sides (0x142af11e0).
    pub fn side(&self, place: Point, radius: f64, way: Point, out: Point) -> Point {
        let touch = [out, place - out * radius];
        match self {
            Self::Round { .. } => out,
            Self::Block(corners) => side(faces(corners, &axes(corners)), true, way, touch),
            Self::Pillar(corners) => side(faces(corners, &all_axes(corners)), false, way, touch),
            Self::Mesh(mesh) => side(mesh.faces(), false, way, touch),
        }
    }

    /// Returns the part of its way after which a shot with some radius first touches it, and the direction out of it there. One that begins
    /// in it touches it at once (0x142af0d30): a ray against its own direction, and a ball in that of the shortest way out. A ray that is hardly
    /// long meets nothing, but a ball still meets what it is in (0x142b0afd0, 0x142b0a7e0 and 0x142b0c240).
    pub fn strike(&self, from: Point, radius: f64, way: Point) -> Option<(f64, Point)> {
        if radius <= 0.0 {
            return self.cut(from, way);
        }
        let out = self.exit(from, radius).map(|exit| exit.unit());
        out.map(|out| (0.0, out))
            .or_else(|| self.stop(from, radius, way))
    }

    /// Returns the way that moves a ball out of it that begins in it, if it does. That leads away from the nearest place of what is left of it
    /// without its round edges, or out of the nearest side if the middle of the ball is in that (0x18004beb0 and 0x18003b350 in the library
    /// `PhysX3Common_x64` of KovaaKs). Two balls around the same middle part upwards (0x180038d10 there).
    pub fn exit(&self, place: Point, radius: f64) -> Option<Point> {
        if matches!(self, Self::Mesh(mesh) if !mesh.is_near([place; 2], radius)) {
            return None;
        }
        let (gap, radius) = match self {
            Self::Round { ends, radius: own } => (gap(&[place], ends), radius + own),
            Self::Block(corners) => (gap(&[place], corners), radius),
            Self::Pillar(corners) => (gap(&[place], corners), radius),
            Self::Mesh(mesh) => (mesh.step_from(place), radius),
        };
        let into = radius - gap.length();
        if into <= 0.0 {
            return None;
        }
        match self {
            Self::Round { .. } if gap.length() <= SIMULATION.arena_bodies.level => {
                Some(Point::new(0.0, 0.0, into))
            }
            Self::Round { .. } => Some(gap.unit() * -into),
            Self::Block(corners) => {
                let (left, margin) = rounded(corners);
                round_way(&left, margin, place, radius).or_else(|| leave(corners, place, radius))
            }
            Self::Pillar(_) if gap.length() > 0.0 => Some(gap.unit() * -into),
            Self::Pillar(corners) => leave(corners, place, radius),
            Self::Mesh(mesh) => mesh.way_out(place, radius),
        }
    }

    /// Returns the middle of a ball around it, and the radius of that.
    pub fn ball(&self) -> (Point, f64) {
        let around = |corners: &[Point]| {
            let (low, high) = bounds(corners);
            ((low + high) * 0.5, (high - low).length() / 2.0)
        };
        match self {
            Self::Round { ends, radius } => (
                (ends[0] + ends[1]) * 0.5,
                (ends[1] - ends[0]).length() / 2.0 + radius,
            ),
            Self::Block(corners) => around(corners),
            Self::Pillar(corners) => around(corners),
            Self::Mesh(mesh) => mesh.ball(),
        }
    }

    /// Tells whether it is so far away from a box along the axes that nothing which reaches this far out of that can touch it. That is not close, so that no rounding decides it.
    fn is_far(&self, (low, high): (Point, Point), radius: f64) -> bool {
        let (middle, reach) = self.ball();
        let [low, high, middle] = [low, high, middle].map(Point::axes);
        let step = Point::from(std::array::from_fn(|axis| {
            (low[axis] - middle[axis])
                .max(middle[axis] - high[axis])
                .max(0.0)
        }));
        is_apart(step.length(), reach + radius)
    }

    /// Tells whether all of it is so far inside of a ball that no rounding decides that.
    fn is_within(&self, place: Point, radius: f64) -> bool {
        let (middle, reach) = self.ball();
        let numbers = &PHYSICS.obstacles_trunks;
        ((middle - place).length() + reach) * numbers.wider + numbers.spare < radius
    }

    /// Tells whether it touches a box.
    pub fn touches(&self, corners: &Corners) -> bool {
        if self.is_far(bounds(corners), 0.0) {
            return false;
        }
        match self {
            Self::Round { ends, radius } => gap(ends, corners).length() <= *radius,
            Self::Block(own) => gap(own, corners).length() <= 0.0,
            Self::Pillar(own) => gap(own, corners).length() <= 0.0,
            Self::Mesh(mesh) => mesh.touches(corners),
        }
    }

    /// Tells whether a ball touches it that goes straight from one place to another.
    pub fn meets(&self, way: &[Point; 2], radius: f64) -> bool {
        if self.is_far(bounds(way), radius) {
            return false;
        }
        if self.is_within(way[0], radius) {
            return true;
        }
        if radius <= 0.0 && way[0] != way[1] {
            return self.cut(way[0], way[1] - way[0]).is_some();
        }
        match self {
            Self::Round { ends, radius: own } => gap(ends, way).length() <= radius + own,
            Self::Block(own) => gap(own, way).length() <= radius,
            Self::Pillar(own) => gap(own, way).length() <= radius,
            Self::Mesh(mesh) => mesh.meets(way, radius),
        }
    }
}

/// Tells whether two things that reach this far out of places with a distance are so far away from each other that no rounding decides whether they touch.
pub fn is_apart(distance: f64, reach: f64) -> bool {
    let numbers = &PHYSICS.obstacles_trunks;
    distance > reach * numbers.wider + numbers.spare
}

/// Returns the corners that are left of a box without its round edges, and by how much these are round (0x18004e910).
fn rounded(corners: &Corners) -> (Corners, f64) {
    let middle = (corners[0] + corners[7]) * 0.5;
    let sides = [1, 2, 4].map(|corner| (corners[corner] - corners[0]) * 0.5);
    let halves = sides.map(Point::length);
    let margin = halves.into_iter().fold(f64::INFINITY, f64::min) * PHYSICS.obstacles_exits.core;
    let left =
        |axis: usize| sides[axis] * ((halves[axis] - margin) / halves[axis].max(f64::MIN_POSITIVE));
    (self::corners(middle, [left(0), left(1), left(2)]), margin)
}

/// Returns the direction from the floor of a box or a pillar to its top, along one of its edges.
fn rise(corners: &[Point]) -> Point {
    let edge = if corners.len() == CORNERS {
        corners[4] - corners[0]
    } else {
        corners[2] - corners[1]
    };
    if edge.x == 0.0 && edge.y == 0.0 {
        Point::new(0.0, 0.0, 1.0)
    } else {
        edge.unit()
    }
}

/// Returns the directions at right angles to the sides of a box, whose first two corners are the ends of an edge of its floor.
fn axes(corners: &[Point]) -> [Point; 3] {
    let edge = corners[1] - corners[0];
    let up = rise(corners);
    if up.z == 1.0 {
        let ahead = Point::new(edge.x, edge.y, 0.0).unit();
        return [ahead, Point::new(-ahead.y, ahead.x, 0.0), up];
    }
    let ahead = (edge - up * edge.dot(up)).unit();
    [ahead, up.cross(ahead), up]
}

/// Returns the directions at right angles to the sides of a pillar, which has more of them halfway between those of a box.
fn all_axes(corners: &[Point]) -> [Point; 5] {
    let [ahead, aside, up] = axes(corners);
    [
        ahead,
        aside,
        up,
        (ahead + aside).unit(),
        (ahead - aside).unit(),
    ]
}

/// Returns how many times as long as a pillar its mesh is across and along that (0x18002f7d0).
fn shares(corners: &Edges) -> [f64; 2] {
    let numbers = &SIMULATION.arena_bodies;
    let mesh = |corner: usize| Point::from(numbers.pillar[corner]);
    let own = |[from, to]: [usize; 2]| {
        (corners[to] - corners[from])
            .length()
            .max(f64::MIN_POSITIVE)
    };
    let share =
        |[from, to]: [usize; 2]| (mesh(to) - mesh(from)).length() * numbers.mesh / own([from, to]);
    [share([0, 1]), share([1, 2])]
}

/// Returns the directions out of both sides on each axis of a body, and how far away each side is in its direction.
fn faces<'a>(
    corners: &'a [Point],
    axes: &'a [Point],
) -> impl Iterator<Item = (Point, f64)> + Clone + 'a {
    axes.iter()
        .flat_map(|axis| [*axis, *axis * -1.0])
        .map(|side| {
            let far = corners.iter().map(|corner| side.dot(*corner));
            (side, far.fold(f64::NEG_INFINITY, f64::max))
        })
}

/// Returns the shortest way that moves a ball out through a side of a box or a pillar.
fn leave(corners: &[Point], place: Point, radius: f64) -> Option<Point> {
    let axes = all_axes(corners);
    let ways = faces(corners, &axes).map(|(side, far)| (side, far - side.dot(place)));
    let (side, way) = ways.min_by(|(_, one), (_, other)| one.total_cmp(other))?;
    Some(side * (way + radius))
}

/// Returns the corners of a box around a point.
fn corners(middle: Point, [ahead, right, up]: [Point; 3]) -> Corners {
    let side = |is_far: bool, axis: Point| axis * if is_far { 1.0 } else { -1.0 };
    std::array::from_fn(|corner| {
        middle
            + side(corner & 1 != 0, ahead)
            + side(corner & 2 != 0, right)
            + side(corner & 4 != 0, up)
    })
}

/// Returns the parts of a character with a middle that is this wide and this high compared to what is written for it. All of them hang on
/// its capsule (0x142b9a570).
pub fn resized(limbs: Limbs, middle: Point, scale: [f64; 2]) -> Limbs {
    limbs.map(|limb| limb.map(|limb| limb.resized(middle, scale)))
}

/// Returns the parts of a character with a middle whose body does not stand upright, by where each way from there leads then.
pub fn tilted(limbs: Limbs, middle: Point, tilt: impl Fn(Point) -> Point) -> Limbs {
    limbs.map(|limb| limb.map(|limb| limb.moved(1.0, |place| middle + tilt(place - middle))))
}

/// Returns an upright pillar with round ends around a point.
fn round(middle: Point, [radius, height]: [f64; 2]) -> Part {
    let straight = Point::new(0.0, 0.0, (height / 2.0 - radius).max(0.0));
    Part::Round {
        ends: [middle - straight, middle + straight],
        radius,
    }
}

/// Returns the directions ahead and to the right of a character that looks to a side in degrees.
fn sides(yaw: f64) -> [Point; 2] {
    let (sin, cos) = yaw.to_radians().sine_cosine();
    [Point::new(cos, sin, 0.0), Point::new(-sin, cos, 0.0)]
}

/// Returns an upright box with a width and a height.
fn block(middle: Point, [width, height]: [f64; 2], sides: [Point; 2]) -> Part {
    let [ahead, right] = sides.map(|side| side * (width / 2.0));
    let up = Point::new(0.0, 0.0, height / 2.0);
    Part::Block(corners(middle, [ahead, right, up]))
}

/// Returns the straight part of a cylinder with a width and a height.
fn pillar(middle: Point, [width, height]: [f64; 2], [ahead, right]: [Point; 2]) -> Part {
    Part::Pillar(SIMULATION.arena_bodies.pillar.map(|[x, y, z]| {
        let level = ahead * (x * width) + right * (y * width);
        middle + level + Point::new(0.0, 0.0, z * height)
    }))
}

/// Returns a part that is the head.
fn head(part: Part) -> Option<Limb> {
    Some(Limb {
        part,
        is_head: true,
    })
}

/// Returns a part that is not the head.
fn body(part: Part) -> Option<Limb> {
    Some(Limb {
        part,
        is_head: false,
    })
}

/// Returns the corners of a turned box.
pub fn turned(middle: Point, axes: [Point; 3], size: Point) -> Corners {
    let half = (size * 0.5).axes();
    corners(
        middle,
        std::array::from_fn(|index| axes[index] * half[index]),
    )
}
