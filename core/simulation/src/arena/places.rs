//! Where characters appear (0x141068ac0 and 0x141064600 in KovaaKs, docs/porting-followup.md, C-107).

use super::cells::{Ball, Cells, Watch};
use crate::zones::pilot::angles;
use contracts::scenario::map::Area;
use geometry::space::Point;
use physics::heights::dice::{Dice, weighed};

/// A place where characters appear.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// Where it is, how large, and how it is turned. A point has no size, and that of a volume is below 0 along an axis that it mirrors.
    pub area: Area,
    /// Whether it is a volume.
    pub is_volume: bool,
    /// Where characters look that appear here: the angle to the right of the x axis, up, and of the tilt.
    pub view: [f64; 3],
    /// The teams that use it, each as a bit.
    pub teams: u8,
    /// The names of the characters that use it, if not all do.
    pub names: Option<Vec<String>>,
    /// How often it is used compared to others.
    pub weight: f64,
}

/// Who appears.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Guest<'a> {
    /// The name of its character.
    pub name: &'a str,
    /// The bits of the teams whose places it uses, or 0 if it uses those of all.
    pub team: u8,
}

/// The places that are as good as possible in one way, each as a number and where in it somebody appears.
type Class = Vec<(usize, Point)>;

/// Returns the angle between two others, which are not far from a turn (0x1410a2c20).
fn gap(one: f64, other: f64) -> f64 {
    let turn = 360.0;
    let gaps = [one - other, one + turn - other, one - (other + turn)];
    gaps.into_iter().map(f64::abs).fold(f64::INFINITY, f64::min)
}

impl Watch {
    /// Tells whether bots that avoid its view appear at a point (0x14111a7a0). For a point, the angle is that to each side.
    fn allows(&self, point: Point) -> bool {
        let way = point - self.place;
        if way.length() > self.distance {
            return true;
        }
        let [yaw, pitch] = angles(way);
        let [own_yaw, own_pitch, _] = self.view;
        let is_inside = gap(pitch, own_pitch) <= self.angle && gap(yaw, own_yaw) <= self.angle;
        is_inside == self.is_inverted
    }
}

impl Place {
    /// Tells whether somebody may appear here (0x14111ab10 and 0x14111aa10).
    pub fn is_for(&self, guest: &Guest) -> bool {
        let is_its = |names: &Vec<String>| {
            let mut names = names.iter();
            names.any(|name| name.eq_ignore_ascii_case(guest.name))
        };
        (guest.team == 0 || self.teams & guest.team != 0) && self.names.as_ref().is_none_or(is_its)
    }
}

/// Looks for the places where characters appear. It keeps its lists from one search to the next.
#[derive(Debug, Default)]
pub struct Search {
    /// The places that count: all, those outside of all balls, and those out of the view of the player too.
    classes: [Class; 3],
    /// The parts of the volume at which it looks.
    cells: Cells,
}

impl Search {
    /// Adds where somebody appears in a place with a number to the classes: anywhere, outside of all balls, and out of the view of the player too.
    fn add(
        &mut self,
        (index, place): (usize, &Place),
        (balls, watch): (&[Ball], Option<&Watch>),
        dice: &mut Dice,
    ) {
        let [any, free, hidden] = &mut self.classes;
        let point = place.area.position;
        if !place.is_volume {
            any.extend([(index, point)]);
            let is_near = |ball: &Ball| (point - ball.middle).length() <= ball.radius;
            if balls.iter().any(is_near) {
                return;
            }
            free.extend([(index, point)]);
            if watch.is_some_and(|watch| watch.allows(point)) {
                hidden.extend([(index, point)]);
            }
            return;
        }
        let cells = &mut self.cells;
        cells.begin(point, place.area.size, place.area.turn);
        any.extend([(index, cells.draw(dice))]);
        cells.avoid(balls);
        if !cells.is_open() {
            return;
        }
        free.extend([(index, cells.draw(dice))]);
        if let Some(watch) = watch {
            cells.hide(watch);
            if cells.is_open() {
                hidden.extend([(index, cells.draw(dice))]);
            }
        }
    }

    /// Returns the number of the place where somebody appears, and where in it. Nobody appears without a place that is for them.
    pub fn choose(
        &mut self,
        places: &[Place],
        guest: &Guest,
        (balls, watch): (&[Ball], Option<&Watch>),
        dice: &mut Dice,
    ) -> Option<(usize, Point)> {
        self.classes.iter_mut().for_each(Vec::clear);
        for (index, place) in places.iter().enumerate() {
            if place.is_for(guest) {
                self.add((index, place), (balls, watch), dice);
            }
        }
        let mut full = self.classes.iter().rev().filter(|class| !class.is_empty());
        full.find_map(|class| drawn(places, class, dice))
    }
}

/// Draws one of the places of a class by their weights. If rounding leaves a part of these after the last one, there is none, and the game goes
/// on with the next class (0x141068ac0).
fn drawn(places: &[Place], class: &Class, dice: &mut Dice) -> Option<(usize, Point)> {
    let weights = class.iter().map(|(index, _)| places[*index].weight);
    weighed(weights, dice.roll()).map(|drawn| class[drawn])
}

#[cfg(test)]
mod tests;
