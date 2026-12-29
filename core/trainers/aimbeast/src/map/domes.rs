//! Finds out which domes can be balls. Aimbeast has no half balls, but a whole one looks and feels the same where nobody
//! sees its other half or gets to it. All other domes are built from plates.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::map::scenery::{Starts, leave, reach, thinned};
use contracts::scenario::map::Map;
use geometry::maths::Maths;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::Point;
use physics::obstacles::Obstacles;

/// What became of the domes that everybody sees.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Domes {
    /// How many are balls.
    pub balls: usize,
    /// How many are built from plates.
    pub plates: usize,
}

/// Returns the map with a ball for each dome that can be one, and without the invisible domes around those that are seen.
/// Where everybody starts between its obstacles is only looked up if there is a dome.
pub(crate) fn round(mut map: Map, starts: impl FnOnce(&Obstacles) -> Starts) -> (Map, Domes) {
    let mut domes = Domes::default();
    let seen: Vec<_> = map
        .solids
        .iter()
        .filter(|it| is_seen(it))
        .cloned()
        .collect();
    if seen.is_empty() {
        return (map, domes);
    }
    let everybody = Everybody::new(&map, starts);
    map.solids.retain_mut(|solid| {
        if !is_dome(solid) {
            return true;
        }
        if !is_seen(solid) {
            return !seen.iter().any(|other| is_same(solid, other));
        }
        let is_ball = everybody.is_outside(solid);
        domes.balls += usize::from(is_ball);
        domes.plates += usize::from(!is_ball);
        if is_ball {
            *solid = ball(solid);
        }
        true
    });
    (map, domes)
}

/// Where everybody can be, and what they see.
struct Everybody {
    /// The places where they start.
    starts: Vec<Point>,
    /// Points around the space that they can get to or see.
    places: Vec<Point>,
}

impl Everybody {
    /// Looks around in a map in which nothing visible is left that stops nothing.
    fn new(map: &Map, starts: impl FnOnce(&Obstacles) -> Starts) -> Self {
        let obstacles = Obstacles::of(map);
        let Starts {
            player,
            walks,
            mut movers,
            others,
        } = starts(&obstacles);
        let eyes = player + Point::new(0.0, 0.0, AIMBEAST.common_bodies.eye_height);
        let starts = [&movers[..], &others[..], &[player, eyes]].concat();
        if walks {
            movers.push(eyes);
        }
        let mut places = reach(movers, &obstacles);
        let watchers = if walks { places.clone() } else { vec![eyes] };
        let screens = map.solids.iter();
        let screens = Obstacles::new(screens.filter(|solid| solid.surface == Surface::Wall));
        for watcher in thinned(&watchers, AIMBEAST.map_scenery.most_starts) {
            places.extend(leave(watcher, &screens).0);
        }
        places.extend(&starts);
        Self { starts, places }
    }

    /// Tells whether nobody starts inside of a dome, gets below it or sees it from there.
    fn is_outside(&self, dome: &Solid) -> bool {
        let below = Solid {
            shape: Shape::Box,
            position: dome.place(Point::new(0.0, 0.0, -1.0)),
            ..dome.clone()
        };
        let is_inside = |start: &Point| is_below_the_top(dome, *start);
        !self.starts.iter().any(is_inside) && Obstacles::new([&below]).is_behind(&self.places)
    }
}

/// Tells whether a solid is a dome.
fn is_dome(solid: &Solid) -> bool {
    matches!(solid.shape, Shape::Dome(_))
}

/// Tells whether a solid is a dome that everybody sees.
fn is_seen(solid: &Solid) -> bool {
    is_dome(solid) && solid.surface == Surface::Wall
}

/// Tells whether two solids fill the same space.
fn is_same(one: &Solid, other: &Solid) -> bool {
    let near = AIMBEAST.map_shells.tiny;
    let corners = [[-0.5, -0.5, -0.5], [0.5, -0.5, 0.5], [-0.5, 0.5, 0.5]].map(Point::from);
    let mut corners = corners.into_iter();
    one.shape == other.shape
        && corners.all(|corner| (one.place(corner) - other.place(corner)).length() < near)
}

/// Tells whether a point is between the flat side and the outside of a dome.
fn is_below_the_top(dome: &Solid, point: Point) -> bool {
    let own = dome.rotation.inverse().apply(point - dome.position);
    let [x, y, z] = own.axes();
    let [width, depth, height] = dome.size.axes();
    let up = z / height + 0.5;
    up > 0.0 && up.hypotenuse((2.0 * x / width).hypotenuse(2.0 * y / depth)) < 1.0
}

/// Returns the ball of which a dome is the upper half.
fn ball(dome: &Solid) -> Solid {
    Solid {
        shape: Shape::Ball,
        position: dome.place(Point::new(0.0, 0.0, -0.5)),
        size: dome.size.scaled(Point::new(1.0, 1.0, 2.0)),
        ..dome.clone()
    }
}
