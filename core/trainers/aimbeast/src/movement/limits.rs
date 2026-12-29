//! Gives characters that something brakes when they are too fast the speeds that they really reach (docs/porting-followup.md,
//! C-103). Here, nothing brakes them, and only falls have a limit of their own.

#[cfg(test)]
mod tests;

use contracts::scenario::Scenario;
use contracts::scenario::profiles::{Bot, Drag, Flight, Movement, Tuning};
use geometry::maths::Maths;
use physics::drag::{jump_speed, reached, top_speed};

/// What the report says about a bot that is too fast in several directions together.
pub(crate) const TOGETHER: &str = "it is braked when it is too fast in all directions together, and here it keeps its speed to the \
                                   sides while it jumps or falls fast";

/// What it says besides that if somebody has found jumps that make up for it.
const TUNED: &str = "so how strong it jumps and how fast it falls is chosen to get it about as high as in the source, which changes its highest speed and how often it jumps";

/// Returns a scenario without anything that brakes characters, or nothing if there is none.
pub(crate) fn settle(scenario: &Scenario) -> Option<Scenario> {
    let kinds = scenario.bots.value.kinds.iter();
    let mut bots = kinds.filter_map(|kind| Some(&kind.profile.as_ref()?.value.character));
    let player = scenario
        .player
        .as_ref()
        .map(|player| &player.value.character);
    if !bots.any(|bot| bot.movement.drag.is_some())
        && player.is_none_or(|player| player.movement.drag.is_none())
    {
        return None;
    }
    let mut scenario = scenario.clone();
    if let Some(player) = &mut scenario.player {
        let movement = &mut player.value.character.movement;
        *movement = settled(movement, false);
    }
    let kinds = scenario.bots.value.kinds.iter_mut();
    for bot in kinds.filter_map(|kind| kind.profile.as_mut()) {
        let exceeds = exceeds(&bot.value);
        let climbs = climbs(&bot.value);
        let movement = &mut bot.value.character.movement;
        *movement = settled(movement, climbs);
        let is_tuned = exceeds && tune(movement);
        bot.caveats.extend(exceeds.then_some(TOGETHER));
        bot.caveats.extend(is_tuned.then_some(TUNED));
    }
    Some(scenario)
}

/// Gives a bot the jumps that somebody has found for it, and tells whether there are any.
fn tune(movement: &mut Movement) -> bool {
    let Tuning { jump, pull, .. } = movement.tuning;
    for speed in [&mut movement.jump_speed.min, &mut movement.jump_speed.max] {
        *speed *= jump;
    }
    if let Some(jumps) = &mut movement.air_jumps {
        jumps.speed *= jump;
    }
    movement.gravity *= pull;
    let none = Tuning {
        ends: movement.tuning.ends,
        ..Tuning::default()
    };
    movement.tuning != none
}

/// Tells whether a bot moves level with one of its patterns.
fn moves(bot: &Bot) -> bool {
    let mut patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    bot.character.movement.speed > 0.0
        && patterns.any(|it| it.sideways.is_some() || it.forward.is_some())
}

/// Tells whether a bot flies up and down while it moves level.
fn climbs(bot: &Bot) -> bool {
    let mut patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    moves(bot) && patterns.any(|it| it.upward.is_some())
}

/// Tells whether a bot that moves level gets too fast when it jumps from the ground.
fn exceeds(bot: &Bot) -> bool {
    let movement = &bot.character.movement;
    let mut patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    let jumps = moves(bot) && !movement.floats() && patterns.any(|it| it.jumps.is_some());
    let speed = top_speed(movement).hypotenuse(movement.jump_speed.max);
    movement
        .drag
        .is_some_and(|drag| jumps && speed > drag.speed)
}

/// Returns a movement with the speeds that it reaches. A character may use its level flight and that up and down together.
fn settled(movement: &Movement, climbs: bool) -> Movement {
    let Some(drag) = movement.drag else {
        return movement.clone();
    };
    let gravity = movement.gravity;
    let level = [movement.speed, movement.acceleration * control(movement)];
    let beside = if climbs { level } else { [0.0; 2] };
    let together = |own: [f64; 2], other: [f64; 2]| {
        reached(movement.drag, [own[0], other[0]], [own[1], other[1]])[0]
    };
    let flight = movement.flight.map(|flight| Flight {
        up_speed: together([flight.up_speed, flight.up_acceleration], beside),
        down_speed: together([flight.down_speed, flight.down_acceleration], beside),
        ..flight
    });
    let above = movement.flight.filter(|_| climbs);
    let above = above.map_or([0.0; 2], |it| [it.up_speed, it.up_acceleration]);
    let mut settled = movement.clone();
    settled.drag = None;
    settled.speed = together(level, above);
    settled.crouch_speed = together([movement.crouch_speed, level[1]], above);
    settled.flight = flight;
    settled.fall_speed = Some(fastest_fall(drag, gravity));
    for speed in [&mut settled.jump_speed.min, &mut settled.jump_speed.max] {
        *speed = jump_speed(drag, *speed, gravity);
    }
    if let Some(jumps) = &mut settled.air_jumps {
        jumps.speed = jump_speed(drag, jumps.speed, gravity);
    }
    settled
}

/// Returns the share of its acceleration that a character has where it moves.
fn control(movement: &Movement) -> f64 {
    if movement.floats() {
        movement.air_control
    } else {
        1.0
    }
}

/// Returns the highest speed at which a character falls that something brakes, under a gravity.
fn fastest_fall(drag: Drag, gravity: f64) -> f64 {
    drag.speed.max(gravity / drag.rate)
}
