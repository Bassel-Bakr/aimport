//! Makes doors as wide as their doorways (docs/porting-followup.md, C-120).
//!
//! The player of the new game can be thinner than the one of the source, and would get through gaps beside a door that are too narrow there.

#[cfg(test)]
mod tests;

use geometry::space::Point;
use physics::obstacles::Obstacles;

/// An upright box, by its lowest and its highest corner.
pub(super) type Bar = [Point; 2];

/// Fills all gaps between doors that open together, and between them and the walls, that are narrower than the player of the source.
pub(super) fn filled(bars: Vec<Bar>, obstacles: &Obstacles, wide: f64) -> Vec<Bar> {
    let joined = bars.into_iter().fold(Vec::new(), |mut all, bar| {
        join(&mut all, bar, wide);
        all
    });
    let grown = joined.into_iter().map(|bar| grown(bar, obstacles, wide));
    grown.collect()
}

/// Adds a door to others, and makes a single one of it and of all those that are too near for the player to get through between them.
fn join(all: &mut Vec<Bar>, bar: Bar, wide: f64) {
    match all.iter().position(|other| is_near(other, &bar, wide)) {
        Some(near) => {
            let other = all.swap_remove(near);
            let hull = [
                both(bar[0], other[0], f64::min),
                both(bar[1], other[1], f64::max),
            ];
            join(all, hull, wide);
        }
        None => all.push(bar),
    }
}

/// Takes one of two numbers along each axis.
fn both(one: Point, other: Point, take: fn(f64, f64) -> f64) -> Point {
    Point::new(
        take(one.x, other.x),
        take(one.y, other.y),
        take(one.z, other.z),
    )
}

/// Tells whether the gap between two doors along one axis is narrower than the player, while they are side by side along the other one.
fn is_near(one: &Bar, other: &Bar, wide: f64) -> bool {
    let low = both(one[0], other[0], f64::max).axes();
    let high = both(one[1], other[1], f64::min).axes();
    let gap = |axis: usize| low[axis] - high[axis];
    (gap(0) < wide && gap(1) < 0.0) || (gap(1) < wide && gap(0) < 0.0)
}

/// Returns a door that goes on to each wall to which the gap is narrower than the player.
fn grown([low, high]: Bar, obstacles: &Obstacles, wide: f64) -> Bar {
    let middle = (low + high) * 0.5;
    let half = (high - low) * 0.5;
    let more = |direction: Point, half: f64| {
        let far = obstacles.way(middle, direction);
        let gap = far.map(|far| far - half);
        gap.filter(|gap| (0.0..wide).contains(gap)).unwrap_or(0.0)
    };
    let sides = |sign: f64| {
        Point::new(
            more(Point::new(sign, 0.0, 0.0), half.x),
            more(Point::new(0.0, sign, 0.0), half.y),
            0.0,
        )
    };
    [low - sides(-1.0), high + sides(1.0)]
}
