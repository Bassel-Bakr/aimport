//! Lets bots fly straight at the player by a launch pad at each place where they appear (docs/porting-followup.md, C-044).
//!
//! A bot has no way to fly at somebody by itself. But a pad gives a body that has just appeared in it any speed, and nothing slows down one without gravity and without a movement of its own.

#[cfg(test)]
mod tests;

use crate::common::bodies::half_body;
use crate::common::pads::TrackPad;
use contracts::scenario::BotKind;
use contracts::scenario::map::Spawn;
use contracts::scenario::profiles::{Approach, Character, Leg};
use geometry::space::{Point, Rotation};
use physics::obstacles::{Capsule, Obstacles};

/// A flight that goes straight to the player and ends there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Flight {
    /// How long the bot waits before it.
    wait: f64,
    /// How long it flies.
    time: f64,
    /// How fast.
    speed: f64,
}

/// Returns the flight of a bot that goes straight to the player and is gone there.
pub(crate) fn straight(approach: &Approach) -> Option<Flight> {
    let waits = |leg: &&Leg| leg.speed == 0.0;
    let wait = approach.legs.iter().take_while(waits).map(|leg| leg.time);
    let mut flight = approach.legs.iter().skip_while(waits);
    let (Some(leg), None) = (flight.next(), flight.next()) else {
        return None;
    };
    (leg.speed > 0.0 && leg.time.is_finite()).then(|| Flight {
        wait: wait.sum(),
        time: leg.time,
        speed: leg.speed,
    })
}

/// Returns the flight of all bots of a scenario, and the radius and half the height of the largest one, if they all fly alike and nothing slows them down. A pad throws everybody who touches it, so it must not be there for some of them only.
pub(crate) fn common(kinds: &[&BotKind]) -> Option<(Flight, [f64; 2])> {
    let mut found: Option<(Flight, [f64; 2])> = None;
    for kind in kinds {
        let bot = &kind.profile.as_ref()?.value;
        let Character {
            movement, hitbox, ..
        } = &bot.character;
        let own = straight(bot.approach.as_ref()?)?;
        let (flight, [radius, half]) = found.unwrap_or((own, [0.0; 2]));
        if own != flight || !movement.floats() || movement.air_friction > 0.0 {
            return None;
        }
        let body = [radius.max(hitbox.radius), half.max(half_body(hitbox))];
        found = Some((flight, body));
    }
    found
}

/// Returns how far apart the places of bots with a radius and half a height have to be, so that none touches the pad of another one, which would send it beside its goal.
pub(crate) fn apart([radius, half]: [f64; 2]) -> f64 {
    half + pad(radius).length() / 2.0
}

/// Returns the size of the pad of a bot with a radius.
fn pad(radius: f64) -> Point {
    Point::new(radius, radius, radius)
}

/// Sends a bot with a radius and half a height that appears at a point to a goal, and returns the pad for that. The point moves back by the way of the time for which the bot of the source waits. If something is in the way there,
/// the bot takes that time for its way too, so that it is slower and still gets there at the same moment.
pub(crate) fn launch(
    point: &mut Spawn,
    goal: Point,
    (flight, body): (Flight, [f64; 2]),
    walls: &Obstacles,
) -> TrackPad {
    let Flight { wait, time, speed } = flight;
    let way = (goal - point.position).unit();
    let back = way * (-speed * wait);
    let [radius, _] = body;
    let body = Capsule::upright(point.position, body);
    let speed = if is_free(&body, back, walls) {
        point.position = point.position + back;
        speed
    } else {
        speed * time / (wait + time)
    };
    TrackPad {
        middle: point.position,
        rotation: Rotation::default(),
        size: pad(radius),
        speed: way * speed,
    }
}

/// Tells whether nothing is in the way of a body, and it touches nothing before that. A look along the way leaves out what the body is already in.
fn is_free(body: &Capsule, way: Point, walls: &Obstacles) -> bool {
    walls.first_stop(body, way).is_none() && walls.ways_out(body).is_empty()
}
