//! Finds where a player can walk in a map (docs/porting-followup.md, C-120).
//!
//! It is flooded from where the player begins: over floors, steps up as high as a body can take them, falls of any height, and through teleporters. The map is cut into upright columns
//! as wide as half of the body, and the whole body has to fit in each of them.

#[cfg(test)]
mod tests;

use crate::CONVERT;
use contracts::scenario::Scenario;
use contracts::scenario::map::{Effect, Map, Zone};
use geometry::maths::Maths;
use geometry::space::Point;
use physics::obstacles::Obstacles;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// A column of the map, by its numbers along both axes.
type Column = [i64; 2];

/// A floor in a column, with its height in whole centimetres.
type Cell = (Column, i64);

/// A map with what a body needs to walk in it.
pub(crate) struct Ground<'a> {
    /// The map.
    map: &'a Map,
    /// What stops the body.
    obstacles: Obstacles,
    /// How wide a column is.
    wide: f64,
    /// How high the body is.
    height: f64,
    /// How high a step is that it takes.
    step: f64,
    /// The free rooms above each floor, for all columns that somebody has looked at.
    rooms: BTreeMap<Column, Vec<[f64; 2]>>,
    /// Whether the body has room on each floor that somebody has looked at.
    fits: BTreeMap<Cell, bool>,
}

/// All places that a body can get to.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Reach {
    /// The floors.
    cells: BTreeSet<Cell>,
    /// How wide a column is.
    wide: f64,
    /// How high the body is.
    height: f64,
}

impl<'a> Ground<'a> {
    /// Takes the map and the player of a scenario.
    pub fn new(scenario: &'a Scenario) -> Option<Self> {
        let map = &scenario.geometry.as_ref()?.value;
        let character = &scenario.player.as_ref()?.value.character;
        let height = character.hitbox.height;
        Some(Self {
            map,
            obstacles: Obstacles::of(map),
            wide: character.hitbox.radius,
            height,
            step: character.movement.step_height,
            rooms: BTreeMap::new(),
            fits: BTreeMap::new(),
        })
    }

    /// Returns the free rooms in a column that are high enough, each by its floor and its ceiling.
    fn rooms(&mut self, column: Column) -> &[[f64; 2]] {
        let (obstacles, wide, height) = (&self.obstacles, self.wide, self.height);
        self.rooms.entry(column).or_insert_with(|| {
            let [x, y] = column.map(|number| number as f64 * wide);
            let solids = obstacles.column(x, y);
            let ceilings = solids.iter().skip(1).map(|solid| solid.min);
            let ceilings = ceilings.chain([f64::INFINITY]);
            let rooms = solids.iter().zip(ceilings);
            let rooms = rooms.map(|(solid, ceiling)| [solid.max, ceiling]);
            rooms
                .filter(|[floor, ceiling]| ceiling - floor >= height)
                .collect()
        })
    }

    /// Returns the highest floor in a column on which a body gets from a height.
    fn floor(&mut self, column: Column, from: f64) -> Option<f64> {
        let (step, height) = (self.step, self.height);
        let rooms = self.rooms(column).iter();
        let rooms = rooms.filter(|[floor, ceiling]| {
            *floor <= from + step && ceiling - floor.max(from) >= height
        });
        rooms.map(|[floor, _]| *floor).reduce(f64::max)
    }

    /// Returns the column at a place.
    fn column(&self, place: Point) -> Column {
        [place.x, place.y].map(|part| (part / self.wide).round() as i64)
    }

    /// Finds all places that a body can get to from where the player begins and from some more places, while it cannot pass some upright bodies with a radius.
    pub fn flood(&mut self, more: &[Point], closed: &[(Point, f64)]) -> Reach {
        let map = self.map;
        let mut cells = BTreeSet::new();
        let mut open = VecDeque::new();
        let spawns = map.player_spawns.iter().map(|spawn| spawn.position);
        for place in spawns.chain(more.iter().copied()) {
            let column = self.column(place);
            let floor = self.floor(column, place.z);
            open.extend(floor.map(|floor| (column, floor)));
        }
        while let Some((column, floor)) = open.pop_front() {
            if cells.len() >= CONVERT.reach.most || !cells.insert((column, floor.round() as i64)) {
                continue;
            }
            let here = self.middle(column, floor);
            for [x, y] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
                let next = [column[0] + x, column[1] + y];
                let Some(height) = self.floor(next, floor) else {
                    continue;
                };
                let there = self.middle(next, height);
                let is_shut = |(place, radius): &(Point, f64)| {
                    let way = there - *place;
                    way.x.hypotenuse(way.y) < radius + self.wide && way.z.abs() < self.height * 2.0
                };
                if closed.iter().any(is_shut) || !self.has_room((next, height), there) {
                    continue;
                }
                open.push_back((next, height));
                let ends = map.zones.iter().filter_map(|zone| match zone.effect {
                    Effect::Move(passage) if self.crosses(zone, here, there) => Some(passage.place),
                    _ => None,
                });
                for end in ends.collect::<Vec<_>>() {
                    let column = self.column(end);
                    open.extend(self.floor(column, end.z).map(|floor| (column, floor)));
                }
            }
        }
        Reach {
            cells,
            wide: self.wide,
            height: self.height,
        }
    }

    /// Returns the middle of a body on a floor.
    fn middle(&self, column: Column, floor: f64) -> Point {
        let [x, y] = column.map(|number| number as f64 * self.wide);
        Point::new(x, y, floor + self.height / 2.0)
    }

    /// Tells whether a body has room on a floor, where its middle is at a place.
    fn has_room(&mut self, (column, floor): (Column, f64), middle: Point) -> bool {
        let cell = (column, floor.round() as i64);
        if let Some(fits) = self.fits.get(&cell) {
            return *fits;
        }
        let fits = self.fits(middle);
        self.fits.insert(cell, fits);
        fits
    }

    /// Tells whether a body has room at a place, or has it while it takes a step beside that. A ball as wide as nearly all of it stands for the body.
    fn fits(&self, middle: Point) -> bool {
        let numbers = &CONVERT.reach;
        let radius = self.wide * numbers.thick;
        numbers.lifts.iter().any(|lift| {
            let up = Point::new(0.0, 0.0, self.step * lift);
            !self.obstacles.touch(middle + up, radius)
        })
    }

    /// Tells whether the middle of a body gets into a zone on its way from one place to another. The zone counts as so much higher as the body is.
    fn crosses(&self, zone: &Zone, from: Point, to: Point) -> bool {
        let back = zone.rotation.inverse();
        let [from, to] = [from, to].map(|place| back.apply(place - zone.position).axes());
        let half = (zone.size * 0.5 + Point::new(0.0, 0.0, self.height / 2.0)).axes();
        let mut part = [0.0, 1.0];
        for axis in 0..3 {
            let way = to[axis] - from[axis];
            if way == 0.0 {
                if from[axis].abs() > half[axis] {
                    return false;
                }
                continue;
            }
            let ends = [-half[axis], half[axis]].map(|side| (side - from[axis]) / way);
            part[0] = ends[0].min(ends[1]).max(part[0]);
            part[1] = ends[0].max(ends[1]).min(part[1]);
        }
        part[0] <= part[1]
    }
}

impl Reach {
    /// Tells whether a floor is one of them.
    pub fn has(&self, cell: Cell) -> bool {
        self.cells.contains(&cell)
    }

    /// Returns the middle of the body on a floor.
    pub fn middle(&self, (column, floor): Cell) -> Point {
        let [x, y] = column.map(|number| number as f64 * self.wide);
        Point::new(x, y, floor as f64 + self.height / 2.0)
    }

    /// Returns the floor that is nearest to a place.
    pub fn nearest(&self, place: Point) -> Option<Cell> {
        let far = |cell: &Cell| (self.middle(*cell) - place).length();
        let cells = self.cells.iter().copied();
        cells.min_by(|one, other| far(one).total_cmp(&far(other)))
    }

    /// Returns the nearest place to another one on any floor that a condition allows.
    pub fn free(&self, place: Point, is_free: impl Fn(Point) -> bool) -> Option<Point> {
        let places = self.cells.iter().map(|cell| self.middle(*cell));
        let far = |it: &Point| (*it - place).length();
        places
            .filter(|it| is_free(*it))
            .min_by(|one, other| far(one).total_cmp(&far(other)))
    }
}
