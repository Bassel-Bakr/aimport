//! Settings of jetpacks for tests.

use crate::AIMBEAST;
use crate::reaction::jetpack::{Jump, Settings};

/// What the formula gives for the sphere.
pub(crate) const FORMULA: Settings = Settings {
    floor: 578.17,
    ceiling: 486.0,
    force: [640.0; 2],
    on: [1.0, 2.0],
    off: [1.0, 2.0],
    starts: 1.0,
    stops: 1.0,
    fastest: 9999.0,
    gravity: 392.0,
    terminal: 1500.0,
    braking: 0.0,
    jump: None,
};

/// Settings that use everything that a search can change.
pub(crate) const TUNED: Settings = Settings {
    floor: 633.0,
    ceiling: 514.0,
    force: [604.0, 1250.0],
    on: [0.7, 1.9],
    off: [0.9, 1.5],
    starts: 0.7,
    stops: 0.6,
    fastest: 680.0,
    gravity: 500.0,
    terminal: 600.0,
    braking: 1.5,
    jump: None,
};

/// Returns the settings of a bot that jumps at each start of its jetpack, but not close to the ceiling.
pub(crate) fn jumping() -> Settings {
    Settings {
        floor: 100.0,
        ceiling: 0.0,
        force: [0.0; 2],
        fastest: AIMBEAST.reaction_jetpack.no_limit,
        jump: Some(Jump {
            speed: 850.0,
            ceiling: 600.0,
        }),
        ..FORMULA
    }
}
