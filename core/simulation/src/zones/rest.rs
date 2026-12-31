//! Tells where a body comes to rest that does nothing by itself (docs/porting-followup.md, C-021).

#[cfg(test)]
mod tests;

use contracts::scenario::profiles::Movement;
use geometry::maths::Maths;
use geometry::space::Point;
use physics::PHYSICS;
use physics::ground::{Air, Gait, Mode, Motor, Walker};
use physics::obstacles::{Capsule, Obstacles, Solids};

/// Nobody's keys, which change no speed.
struct Idle;

impl Motor for Idle {
    fn walk(&mut self, _: &mut Point, _: f64) {}

    fn begin_fall(&mut self, _: Point) -> bool {
        false
    }

    fn fall(&mut self, _: &mut Point, _: bool, _: f64) {}

    fn fly(&mut self, _: &mut Point, _: f64) {}
}

/// Returns where the middle of a capsule comes to rest that somebody without any keys gets, in a game that lets each life begin by walking, also in the air (0x1410458c0
/// of KovaaKs). A floor in reach of a step carries it then, also if nothing pulls it down, and a body in a floor gets out of it (0x142b3f7f0). Without such a floor, it falls, or
/// stays where it is if nothing pulls it down. So does somebody who flies along a view, and who falls without an end.
pub fn rest(body: Capsule, movement: &Movement, obstacles: &Obstacles) -> Point {
    if movement.flight.is_some_and(|flight| flight.whole.is_some()) {
        return body.middle;
    }
    let least = movement.steepest_slope.to_radians().cosine();
    let gait = Gait::new(movement.step_height, least);
    let mut air = Air {
        pull: movement
            .flight
            .map_or(movement.gravity, |flight| flight.pull),
        fastest: PHYSICS.heights.fastest_fall,
        is_light: false,
        keeps_fall: false,
        skips_landing: false,
        peaks: 0,
    };
    let mut walker = Walker::new(body);
    walker.mode = Mode::Walking;
    walker.is_player = true;
    let (bumps, met, ways) = (&mut Vec::new(), &mut Vec::new(), &mut Vec::new());
    let mut solids = Solids {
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
    for _ in 0..PHYSICS.clock.frames {
        let before = (walker.capsule.middle, walker.mode, walker.speed);
        walker.act(
            (&gait, &mut air),
            &mut solids,
            &mut Idle,
            PHYSICS.clock.frame,
        );
        if before == (walker.capsule.middle, walker.mode, walker.speed) {
            return walker.capsule.middle;
        }
    }
    body.middle
}
