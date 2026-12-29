//! Gives bots that always crouch the speed for that, and leaves out how the ground and jumps change when others crouch
//! (docs/porting-followup.md, C-022).

use contracts::scenario::profiles::{Bot, CrouchKey, Crouching, Held, Pattern};

/// Reason for a bot that crouches in another way while it is in the air or jumps.
const IN_AIR: &str = "jumps and being in the air do not change when it crouches";

/// Reason for a bot that accelerates in another way while it crouches.
const ACCELERATION: &str = "it accelerates as well while it crouches as when it stands";

/// Reason for a bot that only moves while it crouches.
const NO_SPEED: &str = "it does not move while it crouches";

/// Tells whether a jump changes when a bot crouches with a pattern. It stands up to jump if it cannot do that while it crouches,
/// unless its keys take turns.
fn depends_on_air(crouching: &Crouching, key: CrouchKey) -> bool {
    let by_chance = matches!(crouching.held, Held::ByChance(_));
    let stands_up = key.stops_jumps || crouching.held_in_air.is_some();
    key.only_on_ground || (by_chance && stands_up)
}

/// Tells whether a bot always crouches with a pattern.
fn is_constant(pattern: &Pattern, key: CrouchKey) -> bool {
    let jumps = pattern.jumps.is_some();
    pattern.crouching.is_some_and(|crouching| {
        let is_down = crouching.held == Held::ByChance(1.0);
        is_down && !(jumps && depends_on_air(&crouching, key))
    })
}

/// Lets a bot in the air use the chance for that alone, or never crouch if it cannot do that there. The key of a bot that never
/// is in the air has the one for the ground.
fn single(crouching: Crouching, key: CrouchKey, floats: bool) -> Option<Crouching> {
    let held = match crouching.held_in_air {
        Some(in_air) if floats => in_air,
        _ => crouching.held,
    };
    let is_held = held != Held::ByChance(0.0);
    (is_held && !(floats && key.only_on_ground)).then_some(Crouching {
        held,
        held_in_air: None,
        own_speed: 0.0,
        ..crouching
    })
}

/// Replaces how a bot crouches by what does not depend on the ground and on jumps. Returns what is lost by that.
pub(crate) fn settle(bot: &mut Bot) -> Vec<&'static str> {
    let movement = &mut bot.character.movement;
    let key = std::mem::take(&mut movement.crouch);
    let floats = movement.floats();
    let mut losses = Vec::new();
    for pattern in bot.patterns.iter_mut().map(|it| &mut it.value) {
        let Some(crouching) = pattern.crouching else {
            continue;
        };
        let jumps = pattern.jumps.is_some();
        let only_moves_low = crouching.own_speed > 0.0;
        let found = [
            (jumps && depends_on_air(&crouching, key), IN_AIR),
            (crouching.acceleration != 1.0, ACCELERATION),
            (only_moves_low, NO_SPEED),
        ];
        losses.extend(found.iter().filter(|it| it.0).map(|it| it.1));
        pattern.crouching = single(crouching, key, floats);
    }
    let mut patterns = bot.patterns.iter().map(|it| &it.value);
    if !bot.patterns.is_empty() && patterns.all(|it| is_constant(it, key)) {
        losses.retain(|loss| *loss != ACCELERATION);
        slow_down(bot);
    }
    losses.dedup();
    losses
}

/// Gives a bot that always crouches the speed and the acceleration for that. How low it is stays with its patterns.
fn slow_down(bot: &mut Bot) {
    let patterns = bot.patterns.iter_mut();
    let mut share = 1.0;
    for crouching in patterns.filter_map(|it| it.value.crouching.as_mut()) {
        share = crouching.acceleration;
        (crouching.speed, crouching.acceleration) = (1.0, 1.0);
    }
    let movement = &mut bot.character.movement;
    movement.speed = movement.crouch_speed;
    movement.acceleration *= share;
}
