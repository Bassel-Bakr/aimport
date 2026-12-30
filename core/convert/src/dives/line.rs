//! Finds a way through a cave that somebody can walk (docs/porting-followup.md, C-121).
//!
//! The cave is cut into cubes. A step goes to a neighbour on the level and some cubes up or down at once, so the way is never steeper than such a step, and it only turns by an eighth of a circle at a time.

#[cfg(test)]
mod tests;

use super::grid::{AROUND, Grid, Room, cube, middle, slope};
use crate::CONVERT;
use contracts::scenario::map::Map;
use contracts::trainer::Figure;
use geometry::maths::Maths;
use geometry::space::Point;
use physics::obstacles::Obstacles;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// A cave with the body that wants to get through it.
pub(super) struct Cave {
    /// What stops the body.
    space: Space,
    /// Its cubes.
    grid: Grid,
}

/// What stops a body.
struct Space {
    /// All solids.
    obstacles: Obstacles,
    /// The body.
    body: Figure,
}

impl Cave {
    /// Takes the map for a body, if it is not too large.
    pub fn new(map: &Map, body: Figure) -> Option<Self> {
        let space = Space {
            obstacles: Obstacles::of(map),
            body,
        };
        let grid = Grid::new(map)?;
        Some(Self { space, grid })
    }

    /// Returns the way of the middle of the body from one place to the last one of others that it gets to, as places that follow each other.
    pub fn line(&mut self, from: Point, others: &[Point]) -> Option<Vec<Point>> {
        let mut tries = 0..CONVERT.dives.tries;
        let places = tries.find_map(|_| {
            let numbers = self.numbers(from, others)?;
            let cubes = numbers.iter().map(|number| self.grid.cube(*number));
            let places: Vec<_> = cubes.map(middle).collect();
            let steps = (1..places.len()).map(|end| [end - 1, end]);
            let shut: Vec<_> = steps
                .filter(|step| !self.space.is_free(step.map(|index| places[index])))
                .collect();
            for [from, to] in &shut {
                self.grid.shut(numbers[*from], numbers[*to]);
            }
            shut.is_empty().then_some(places)
        })?;
        let mut knots = self.space.knots(&self.space.smoothed(&places))?;
        knots.extend(self.space.landing(&knots));
        Some(knots)
    }

    /// Finds the shortest way to near the farthest place, for which steep parts, turns and walls count as longer, as the numbers of its cubes. It ends where there is a level part ahead, if there is any.
    fn numbers(&mut self, from: Point, others: &[Point]) -> Option<Vec<u32>> {
        let numbers = &CONVERT.dives;
        let (space, grid) = (&self.space, &mut self.grid);
        let room = |place: Point| space.room(place);
        let whole = (numbers.landing / numbers.cube) as usize;
        let mut left = others.to_vec();
        let mut last: Option<(usize, Point)> = None;
        let mut before: Vec<usize> = Vec::new();
        let mut costs: Vec<u64> = Vec::new();
        let mut open = BinaryHeap::new();
        let first = grid.number(cube(from), &room)? as usize * AROUND.len();
        costs.resize(first + AROUND.len(), u64::MAX);
        before.resize(first + AROUND.len(), usize::MAX);
        costs[first..].fill(0);
        open.extend((first..first + AROUND.len()).map(|pose| Reverse((0, pose))));
        while let Some(Reverse((cost, pose))) = open.pop() {
            if costs[pose] < cost {
                continue;
            }
            let (number, ahead) = ((pose / AROUND.len()) as u32, pose % AROUND.len());
            let here = middle(grid.cube(number));
            let is_far = |other: Point| (other - here).length() > numbers.reach;
            if let Some(near) = left.iter().copied().rfind(|other| !is_far(*other)) {
                left.retain(|other| is_far(*other));
                last = Some((pose, near));
            }
            let is_end = last.is_some_and(|(_, end)| left.is_empty() && !is_far(end));
            if is_end && space.run(here, ahead).len() == whole {
                last = last.map(|(_, end)| (pose, end));
                break;
            }
            grid.look(number, &room);
            let least = (grid.count() * AROUND.len()).max(costs.len());
            costs.resize(least, u64::MAX);
            before.resize(least, usize::MAX);
            for direction in around(ahead) {
                let bends = bends(direction, direction == ahead);
                for step in grid.steps(number, direction) {
                    let next = step.end as usize * AROUND.len() + direction;
                    let cost = cost + step.price + bends(step.up);
                    if cost < costs[next] {
                        costs[next] = cost;
                        before[next] = pose;
                        open.push(Reverse((cost, next)));
                    }
                }
            }
        }
        last.map(|(pose, _)| back(&before, pose))
    }
}

impl Space {
    /// Returns the end of a level part after a way that ends on a climb, straight ahead or an eighth of a circle to a side, where there is more room.
    fn landing(&self, knots: &[Point]) -> Option<Point> {
        let [.., before, last] = knots else {
            return None;
        };
        let way = *last - *before;
        if climb(way) <= CONVERT.dives.climb {
            return None;
        }
        let turn = way.y.arctangent_over(way.x).to_degrees() / (360.0 / AROUND.len() as f64);
        let ahead = turn.round().rem_euclid(AROUND.len() as f64) as usize;
        let runs = around(ahead).map(|direction| self.run(*last, direction));
        runs.max_by_key(Vec::len)?.pop()
    }

    /// Returns the places on a level part from a place on, as long as the body has room and it is not too long.
    fn run(&self, from: Point, direction: usize) -> Vec<Point> {
        let numbers = &CONVERT.dives;
        let [x, y] = AROUND[direction];
        let way = Point::new(x.into(), y.into(), 0.0);
        let step = way * (numbers.cube / way.length());
        let count = (numbers.landing / numbers.cube) as usize;
        let places = (1..=count).map(|number| from + step * number as f64);
        places
            .take_while(|place| self.room(*place) != Room::None)
            .collect()
    }

    /// Returns places as the means of those around them, of as many to each side as the body has room for. Both ends stay.
    fn smoothed(&self, places: &[Point]) -> Vec<Point> {
        let last = places.len() - 1;
        let most = CONVERT.dives.span;
        let mut spans: Vec<_> = (0..=last)
            .map(|index| most.min(index).min(last - index))
            .collect();
        loop {
            let means: Vec<_> = (0..=last)
                .map(|index| mean(&places[index - spans[index]..=index + spans[index]]))
                .collect();
            let is_shut = |end: &usize| !self.is_free([means[end - 1], means[*end]]);
            let mut shut = (1..=last).filter(is_shut).peekable();
            if shut.peek().is_none() || spans.iter().all(|span| *span == 0) {
                return means;
            }
            for index in shut.flat_map(|end| [end - 1, end]) {
                spans[index] = spans[index].saturating_sub(1);
            }
            even(&mut spans);
        }
    }

    /// Returns only as many places as the way needs, so that its parts are long enough for a plate each, or as long as the body has room along them.
    fn knots(&self, places: &[Point]) -> Option<Vec<Point>> {
        let mut knots = vec![*places.first()?];
        let mut from = 0;
        while from + 1 < places.len() {
            let is_long = |to: &usize| (places[*to] - places[from]).length() >= CONVERT.dives.knot;
            let long = (from + 1..places.len()).find(is_long);
            let long = long.unwrap_or(places.len() - 1);
            let mut ends = (from + 1..=long).rev();
            from = ends.find(|to| self.is_free([places[from], places[*to]]))?;
            knots.push(places[from]);
        }
        Some(knots)
    }

    /// Tells whether a ball at a place touches nothing.
    fn is_empty(&self, place: Point, radius: f64) -> bool {
        !self.obstacles.touch(place, radius)
    }

    /// Tells whether the body has room all along a straight way that is not too steep.
    fn is_free(&self, [from, to]: [Point; 2]) -> bool {
        let numbers = &CONVERT.dives;
        let way = to - from;
        let parts = (way.length() / numbers.cube).ceil().max(1.0);
        let mut places = (0..=parts as usize).map(|part| part as f64 / parts);
        slope(way) <= numbers.steepest
            && places.all(|part| self.room(from + way * part) != Room::None)
    }

    /// Returns how much room the body has if its middle is at a place. Balls from its feet to its head stand for it. All of them are inside of the ball around its middle that has to be empty for a wide place.
    fn room(&self, middle: Point) -> Room {
        let Figure { height, radius, .. } = self.body;
        let far = height / 2.0 - radius;
        let count = (far / radius).ceil();
        let mut balls = (0..=(2.0 * count) as usize).map(|ball| ball as f64 / count - 1.0);
        if self.is_empty(middle, CONVERT.dives.wide) {
            Room::Wide
        } else if balls.all(|part| {
            let place = middle + Point::new(0.0, 0.0, far * part);
            self.is_empty(place, radius)
        }) {
            Room::Tight
        } else {
            Room::None
        }
    }
}

/// Returns the middle of some places.
fn mean(places: &[Point]) -> Point {
    let sum = places.iter().fold(Point::default(), |sum, it| sum + *it);
    sum * (1.0 / places.len() as f64)
}

/// Lowers numbers until none is more than 1 above those beside it.
fn even(numbers: &mut [usize]) {
    for index in 1..numbers.len() {
        numbers[index] = numbers[index].min(numbers[index - 1] + 1);
    }
    for index in (1..numbers.len()).rev() {
        numbers[index - 1] = numbers[index - 1].min(numbers[index] + 1);
    }
}

/// Returns a direction with those beside it.
fn around(direction: usize) -> impl Iterator<Item = usize> {
    let count = AROUND.len();
    [direction + count - 1, direction, direction + 1]
        .into_iter()
        .map(move |direction| direction % count)
}

/// Returns how much longer a step in a direction counts by how many cubes it goes up, if it turns. On a slope, the plates of such a turn stand farther apart.
fn bends(direction: usize, is_straight: bool) -> impl Fn(i32) -> u64 {
    let [x, y] = AROUND[direction];
    let level = f64::from(x).hypotenuse(f64::from(y));
    let bend = if is_straight { 0.0 } else { CONVERT.dives.bend };
    move |up| (bend * (1.0 + f64::from(up.abs()) / level)) as u64
}

/// Returns the numbers of the cubes on the way to a pose, from the first one on.
fn back(before: &[usize], last: usize) -> Vec<u32> {
    let next = |pose: &usize| Some(before[*pose]).filter(|pose| *pose != usize::MAX);
    let poses = std::iter::successors(Some(last), next);
    let mut numbers: Vec<_> = poses.map(|pose| (pose / AROUND.len()) as u32).collect();
    numbers.reverse();
    numbers
}

/// Returns how steep a way goes up as an angle in degrees, which is below 0 if it goes down.
pub(super) fn climb(way: Point) -> f64 {
    slope(way) * way.z.signum()
}
