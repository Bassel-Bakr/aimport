//! Where in a volume a character can appear (0x14111be00 and 0x14111b520 in KovaaKs, docs/porting-followup.md, C-107).
//!
//! The game splits the volume into cells until each of them is on one side of what it tests, or too small.

use crate::SIMULATION;
use geometry::maths::Maths;
use geometry::space::{Point, Rotation};
use physics::heights::dice::Dice;

/// A ball around a character, in which nobody appears.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ball {
    /// Its middle.
    pub middle: Point,
    /// Its radius.
    pub radius: f64,
}

/// What a bot appears out of the view of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Watch {
    /// Where the player is.
    pub place: Point,
    /// Where the camera in his eyes looks: the angle to the right of the x axis, up, and of the tilt.
    pub view: [f64; 3],
    /// How wide the view is.
    pub angle: f64,
    /// How far the view reaches.
    pub distance: f64,
    /// Whether bots appear in the view instead.
    pub is_inverted: bool,
}

/// How much of a cell is in something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    /// Nothing.
    None,
    /// Some of it.
    Some,
    /// All of it.
    All,
}

/// A part of a volume, along its own axes.
#[derive(Debug, Clone, Copy)]
struct Cell {
    /// Its middle, from that of the volume.
    middle: Point,
    /// Half of its size along each axis, which is below 0 along an axis that the volume mirrors.
    half: Point,
    /// The cell of which it is a part.
    parent: Option<usize>,
    /// Whether it or a part of it can be used.
    is_open: bool,
}

/// A volume in which characters appear, split into cells. It keeps its lists for the next one.
#[derive(Debug, Default)]
pub struct Cells {
    /// The middle of the volume.
    middle: Point,
    /// How it is turned.
    turn: Rotation,
    /// All cells. The first one is the whole volume.
    all: Vec<Cell>,
    /// The cells that can be used.
    kept: Vec<usize>,
    /// These and all of which they are parts, in the order in which they were kept.
    open: Vec<usize>,
    /// The cells at which a test still has to look.
    left: Vec<usize>,
    /// The middles of the balls that it avoids, along its own axes, and their radii.
    balls: Vec<(Point, f64)>,
}

impl Cell {
    /// Returns how much of the cell is in a ball. A ball that is wholly in the cell does not count. The ends of a mirrored axis are the wrong way round
    /// (0x14111cc90).
    fn in_ball(&self, ball: Point, radius: f64) -> Part {
        let square = radius * radius;
        let (mut near, mut far, mut touches) = (0.0, 0.0, false);
        let sides = self.middle.axes().into_iter().zip(self.half.axes());
        for ((middle, half), at) in sides.zip(ball.axes()) {
            let ways = [at - (middle - half), at - (middle + half)];
            let [low, high] = ways.map(|way| way * way);
            let [is_below, is_above] = [ways[0] < 0.0, ways[1] > 0.0];
            touches |= is_below || is_above || low.min(high) <= square;
            near += if is_below {
                low
            } else if is_above {
                high
            } else {
                0.0
            };
            far += low.max(high);
        }
        if !touches || near >= square || far == square {
            Part::None
        } else if far < square {
            Part::All
        } else {
            Part::Some
        }
    }

    /// Returns how much of the cell is in front of some planes. Each has a direction out of what is in front of all of them, and how
    /// far it is from the start (0x142be1950).
    fn before(&self, planes: &[(Point, f64)], shift: Point) -> Part {
        let mut part = Part::All;
        for (out, start) in planes {
            let way = out.dot(self.middle + shift) - start;
            let [out, half] = [*out, self.half].map(|way| Point::from(way.axes().map(f64::abs)));
            let reach = out.dot(half);
            if way > reach {
                return Part::None;
            }
            if way > -reach {
                part = Part::Some;
            }
        }
        part
    }
}

impl Watch {
    /// Returns the planes around its view for a volume that is turned somehow. The game adds the angles of the way back from that
    /// turn to those of the view.
    fn planes(&self, turn: Rotation) -> [(Point, f64); 5] {
        let [roll, pitch, yaw] = turn.inverse().degrees();
        let [own_yaw, own_pitch, own_roll] = self.view;
        let sight = Rotation::from_degrees(own_roll + roll, own_pitch + pitch, own_yaw + yaw);
        let [ahead, right, up] = [
            Point::new(1.0, 0.0, 0.0),
            Point::new(0.0, 1.0, 0.0),
            Point::new(0.0, 0.0, 1.0),
        ]
        .map(|axis| sight.apply(axis));
        let steep = 1.0 / (self.angle / 2.0).to_radians().tangent();
        let side = |axis: Point| ((axis * steep + ahead) * -1.0).unit();
        [
            (ahead * -1.0, -SIMULATION.arena_cells.near),
            (side(right), 0.0),
            (side(right * -1.0), 0.0),
            (side(up), 0.0),
            (side(up * -1.0), 0.0),
        ]
    }
}

impl Cells {
    /// Begins with a volume of some size, of which all can be used. The size is below 0 along an axis that it mirrors.
    pub fn begin(&mut self, middle: Point, size: Point, turn: Rotation) {
        let whole = Cell {
            middle: Point::default(),
            half: size * 0.5,
            parent: None,
            is_open: true,
        };
        (self.middle, self.turn) = (middle, turn);
        self.all.clear();
        self.all.extend([whole]);
        self.kept.clear();
        self.kept.extend([0]);
        self.open.clear();
    }

    /// Tells whether any of them can be used.
    pub fn is_open(&self) -> bool {
        !self.kept.is_empty()
    }

    /// Only keeps those outside of all balls (0x14111b240).
    pub fn avoid(&mut self, balls: &[Ball]) {
        if balls.is_empty() {
            return;
        }
        let back = self.turn.inverse();
        let mut own = std::mem::take(&mut self.balls);
        own.clear();
        own.extend(
            balls
                .iter()
                .map(|ball| (back.apply(ball.middle - self.middle), ball.radius)),
        );
        self.keep(Part::None, |cell| {
            let mut parts = own
                .iter()
                .map(|(ball, radius)| cell.in_ball(*ball, *radius));
            parts.find(|part| *part != Part::None).unwrap_or(Part::None)
        });
        self.balls = own;
    }

    /// Only keeps those that are wholly as near to the player as bots avoid the view, and then those out of the view, or in it. The game counts them from
    /// the corner that is the place of the volume, and does not turn the way of the player from there to the axes of the volume.
    pub fn hide(&mut self, watch: &Watch) {
        let half = self.all[0].half;
        let player = watch.place - self.middle + self.turn.apply(half) - half;
        self.keep(Part::All, |cell| cell.in_ball(player, watch.distance));
        if !self.is_open() {
            return;
        }
        let planes = watch.planes(self.turn);
        let wanted = if watch.is_inverted {
            Part::All
        } else {
            Part::None
        };
        self.keep(wanted, |cell| cell.before(&planes, player * -1.0));
    }

    /// Only keeps the cells of which a test says a certain part, and splits those that are only partly in it.
    fn keep(&mut self, wanted: Part, test: impl Fn(&Cell) -> Part) {
        self.left.clear();
        std::mem::swap(&mut self.left, &mut self.kept);
        self.open
            .drain(..)
            .for_each(|index| self.all[index].is_open = false);
        while let Some(index) = self.left.pop() {
            let part = test(&self.all[index]);
            if part == wanted {
                self.kept.extend([index]);
                self.reach(index);
            } else if part == Part::Some {
                self.split(index);
            }
        }
    }

    /// Notes that a cell can be used, and with it all of which it is a part (0x14111ce50).
    fn reach(&mut self, index: usize) {
        let mut next = Some(index);
        while let Some(index) = next.filter(|index| !self.all[*index].is_open) {
            self.open.extend([index]);
            let cell = &mut self.all[index];
            cell.is_open = true;
            next = cell.parent;
        }
    }

    /// Splits a cell along each axis on which it is long enough, if there is one (0x14111d0a0).
    fn split(&mut self, index: usize) {
        let whole = self.all[index];
        let least = SIMULATION.arena_cells.least;
        let ends = |half: f64| {
            if half > least {
                &[-0.5, 0.5][..]
            } else {
                &[0.0][..]
            }
        };
        let [x, y, z] = whole.half.axes().map(ends);
        if x.len() * y.len() * z.len() == 1 {
            return;
        }
        let [long, wide, high] = whole
            .half
            .axes()
            .map(|half| if half > least { half * 0.5 } else { half });
        for (x, y, z) in x
            .iter()
            .flat_map(|x| y.iter().flat_map(move |y| z.iter().map(move |z| (x, y, z))))
        {
            self.left.extend([self.all.len()]);
            let way = Point::new(*x, *y, *z).scaled(whole.half);
            self.all.extend([Cell {
                middle: whole.middle + way,
                half: Point::new(long, wide, high),
                parent: Some(index),
                is_open: false,
            }]);
        }
    }

    /// Returns a place in one of the cells that can be used. In each cell that is split, all of its parts have the same chance, however
    /// large what can be used in them is (0x14111b910 and 0x14111bc80).
    pub fn draw(&self, dice: &mut Dice) -> Point {
        let mut at = 0;
        loop {
            let parts = || {
                self.open
                    .iter()
                    .filter(|index| self.all[**index].parent == Some(at))
            };
            let count = parts().count();
            if count == 0 {
                break;
            }
            let picked = dice.pick(count);
            at = parts().nth(picked).map_or(at, |index| *index);
        }
        let cell = &self.all[at];
        let mut part = |half: f64| half * (2.0 * dice.roll() - 1.0);
        let z = part(cell.half.z);
        let y = part(cell.half.y);
        let x = part(cell.half.x);
        self.middle + self.turn.apply(cell.middle + Point::new(x, y, z))
    }
}
