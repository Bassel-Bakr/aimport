//! The cubes into which a cave is cut, and the steps between them (docs/porting-followup.md, C-121).
//!
//! The search for a way asks for the same steps again and again, so each cube only looks once at what is around it.

#[cfg(test)]
mod tests;

use crate::CONVERT;
use contracts::scenario::map::Map;
use geometry::maths::Maths;
use geometry::space::Point;

/// A cube of the cave, by its numbers along the axes.
pub(super) type Cube = [i32; 3];

/// The neighbours of a cube on the level, in the order of their directions, which are eighths of a circle.
pub(super) const AROUND: [[i32; 2]; 8] = [
    [1, 0],
    [1, 1],
    [0, 1],
    [-1, 1],
    [-1, 0],
    [-1, -1],
    [0, -1],
    [1, -1],
];

/// How much room a body has at a place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Room {
    /// None.
    None,
    /// It is near a wall.
    Tight,
    /// Nothing is near.
    Wide,
}

/// A step from a cube to another one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Step {
    /// The number of the cube where it ends.
    pub end: u32,
    /// How many cubes it goes up.
    pub up: i32,
    /// How long it counts.
    pub price: u64,
}

/// A cube in which the body has room.
#[derive(Debug, Clone, PartialEq)]
struct Cell {
    /// Its numbers.
    cube: Cube,
    /// Whether nothing is near.
    is_wide: bool,
    /// The steps in each direction, once somebody has asked for them.
    steps: Option<[Vec<Step>; AROUND.len()]>,
}

/// All cubes of the box around a map.
pub(super) struct Grid {
    /// The lowest cube.
    low: Cube,
    /// How many cubes there are along each axis.
    size: [usize; 3],
    /// What is known about each cube: nothing (0), that it has no room (1), or the number of its cell and 2.
    known: Vec<u32>,
    /// The cubes with room, in the order in which they were found.
    cells: Vec<Cell>,
}

impl Grid {
    /// Takes the box around all solids of a map, if it is not too large.
    pub fn new(map: &Map) -> Option<Self> {
        let ends = map.solids.iter().map(|solid| {
            let half = solid.size.length() / 2.0;
            let half = Point::new(half, half, half);
            [cube(solid.position - half), cube(solid.position + half)]
        });
        let [low, high] = ends.reduce(|one, other| {
            let ends = |axis: usize| {
                let low = one[0][axis].min(other[0][axis]);
                [low, one[1][axis].max(other[1][axis])]
            };
            let [x, y, z] = [0, 1, 2].map(ends);
            [[x[0], y[0], z[0]], [x[1], y[1], z[1]]]
        })?;
        let size = [0, 1, 2].map(|axis| (high[axis] - low[axis] + 1) as usize);
        let count: usize = size.iter().product();
        (count <= CONVERT.dives.most).then(|| Self {
            low,
            size,
            known: vec![0; count],
            cells: Vec::new(),
        })
    }

    /// Returns the number of a cube among all, if it is in the box.
    fn place_of(&self, cube: Cube) -> Option<usize> {
        let [x, y, z] = [0, 1, 2].map(|axis| {
            let number = usize::try_from(cube[axis] - self.low[axis]).ok();
            number.filter(|number| *number < self.size[axis])
        });
        Some((x? * self.size[1] + y?) * self.size[2] + z?)
    }

    /// Returns the number of a cube that has room.
    pub fn number(&mut self, cube: Cube, room: &impl Fn(Point) -> Room) -> Option<u32> {
        let place = self.place_of(cube)?;
        if self.known[place] == 0 {
            self.known[place] = match room(middle(cube)) {
                Room::None => 1,
                found => {
                    self.cells.push(Cell {
                        cube,
                        is_wide: found == Room::Wide,
                        steps: None,
                    });
                    self.cells.len() as u32 + 1
                }
            };
        }
        self.known[place].checked_sub(2)
    }

    /// Returns how many cubes with room are known.
    pub fn count(&self) -> usize {
        self.cells.len()
    }

    /// Returns the cube with a number.
    pub fn cube(&self, number: u32) -> Cube {
        self.cells[number as usize].cube
    }

    /// Looks for the steps from a cube, unless that has happened before.
    pub fn look(&mut self, number: u32, room: &impl Fn(Point) -> Room) {
        if self.cells[number as usize].steps.is_none() {
            let steps = std::array::from_fn(|direction| self.ways(number, direction, room));
            self.cells[number as usize].steps = Some(steps);
        }
    }

    /// Returns the steps from a cube in a direction, once it has looked.
    pub fn steps(&self, number: u32, direction: usize) -> &[Step] {
        let steps = self.cells[number as usize].steps.as_ref();
        steps.map_or(&[], |steps| &steps[direction])
    }

    /// Takes a step away.
    pub fn shut(&mut self, from: u32, to: u32) {
        let steps = self.cells[from as usize].steps.iter_mut().flatten();
        steps.for_each(|steps| steps.retain(|step| step.end != to));
    }

    /// Finds the steps from a cube in a direction for which the body has room in all cubes on the way.
    fn ways(&mut self, number: u32, direction: usize, room: &impl Fn(Point) -> Room) -> Vec<Step> {
        let numbers = &CONVERT.dives;
        let [x, y] = AROUND[direction];
        let level = f64::from(x).hypotenuse(f64::from(y));
        let most = (numbers.steepest.to_radians().tangent() * level).floor() as i32;
        let from = self.cube(number);
        let ways = (-most..=most).filter_map(|up| {
            let parts = up.abs().max(1);
            let mut is_wide = true;
            let mut end = None;
            for part in 1..=parts {
                let share =
                    |whole: i32| (f64::from(whole * part) / f64::from(parts)).round() as i32;
                let cube = [from[0] + share(x), from[1] + share(y), from[2] + share(up)];
                let found = self.number(cube, room)?;
                is_wide &= self.cells[found as usize].is_wide;
                end = Some(found);
            }
            let price = price([x, y, up], is_wide) as u64;
            end.map(|end| Step { end, up, price })
        });
        ways.collect()
    }
}

/// Returns how long a step counts: more if it is steep, and if a wall is near.
fn price(step: Cube, is_wide: bool) -> f64 {
    let numbers = &CONVERT.dives;
    let way = middle(step);
    let steep = slope(way) / numbers.steepest;
    let walls = if is_wide { 0.0 } else { numbers.walls };
    way.length() * (1.0 + steep * steep + walls)
}

/// Returns the cube around a place.
pub(super) fn cube(place: Point) -> Cube {
    let axes = place.axes();
    axes.map(|part| (part / CONVERT.dives.cube).round() as i32)
}

/// Returns the middle of a cube.
pub(super) fn middle(cube: Cube) -> Point {
    Point::from(cube.map(|part| f64::from(part) * CONVERT.dives.cube))
}

/// Returns how steep a way is, up or down, as an angle in degrees.
pub(super) fn slope(way: Point) -> f64 {
    let level = way.x.hypotenuse(way.y);
    way.z.abs().arctangent_over(level).to_degrees()
}
