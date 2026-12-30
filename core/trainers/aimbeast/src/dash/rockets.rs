//! Lets a player leap whom the explosions of their own shots push in the source (docs/porting-followup.md, C-119).
//!
//! In Aimbeast, nothing that the player shoots ever pushes them: an explosion only looks for bots (`AB_Projectile`, 4294 to 5770). But a player can leap (`AB_C_Trainer`, 17870 to 18753). Without a key for a direction, a leap goes where the player looks, or away from there if its distance is negative. That is
//! what a shot at the ground ahead does. A leap only works in the air, so the jump is as high as a shot straight down throws.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number, text};
use contracts::report::{Chapter, Note};
use contracts::scenario::profiles::{Character, Rocket};
use geometry::maths::Maths;

/// What a player with a leap on the button for shooting has to know: what to do, what leaps, and what else is different.
const BUTTON: [&str; 3] = [
    "Before you play, bind Jump and Leap / Blink to the left mouse button in the settings of Aimbeast, besides Fire. Then a shot throws you up, and a shot in the air throws you away from where you look.",
    "the button",
    "The first shot from the ground always throws you straight up. No scenario can bind a key, so without these settings, shooting does not move you.",
];

/// The same for a leap on the key for jumping.
const KEY: [&str; 3] = [
    "Jump, and press the jump key again in the air. That throws you away from where you look, like a shot at the ground ahead of you.",
    "the jump key",
    "Shooting alone does not move you.",
];

/// How a player leaps instead of being thrown by the own shots.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Leap {
    /// The speed away from where the player looks.
    pub back: f64,
    /// The speed up.
    pub up: f64,
    /// The speed of a jump.
    pub jump: f64,
    /// Seconds until the next leap.
    pub pause: f64,
}

impl Leap {
    /// Returns the leap that gets a player on the ground as far as a shot can, if gravity brings them back. Who can jump on their own keeps that jump.
    pub(crate) fn new(rocket: Rocket, character: &Character) -> Option<Self> {
        let gravity = character.movement.gravity;
        let half = character.hitbox.height / 2.0;
        let thrown = |ahead: f64| {
            let way = ahead.hypotenuse(half);
            let share = way.min(rocket.reach) / rocket.reach;
            let [middle, end] = rocket.push;
            let speed = if way < rocket.reach {
                middle + (end - middle) * share
            } else {
                0.0
            };
            [speed * ahead / way, speed * half / way]
        };
        let tries = AIMBEAST.dash_rockets.tries;
        let shots =
            (0..=tries).map(|step| thrown(rocket.reach * f64::from(step) / f64::from(tries)));
        let [back, up] =
            shots.max_by(|one, other| (one[0] * one[1]).total_cmp(&(other[0] * other[1])))?;
        let [_, straight] = thrown(0.0);
        let own = character.movement.jump_speed.max;
        (gravity > 0.0 && back > 0.0 && up > 0.0).then_some(Self {
            back,
            up,
            jump: if own > 0.0 { own } else { straight },
            pause: rocket.pause,
        })
    }

    /// Changes the records of a player.
    pub(crate) fn change(&self, records: &mut Vec<NamedValue>) {
        records.retain(|(name, _)| *name != "JumpVelocity");
        let [back, up, pause, jump] = [-self.back, self.up, self.pause, self.jump].map(number);
        records.extend([
            ("JumpVelocity", jump),
            ("EnableLeap?", Value::Bool(true)),
            ("LeapMode", text("LEAP")),
            ("LeapChargeTime", pause),
            ("LeapDistanceMin", back.clone()),
            ("LeapDistanceMax", back),
            ("Leap Z Force Min", up.clone()),
            ("Leap Z Force Max", up),
        ]);
    }

    /// Tells somebody who plays or changes the new scenario how the player moves, by the button for shooting or by the key for jumping.
    pub(crate) fn note(&self, by_button: bool) -> Note {
        let Self {
            back,
            up,
            jump,
            pause,
        } = self;
        let [summary, key, alone] = if by_button { BUTTON } else { KEY };
        Note {
            key: "rocket-jumps",
            chapter: Chapter::Player,
            title: "You leap instead of being thrown by your own shots".to_owned(),
            summary: summary.to_owned(),
            before: vec![
                "The shots explode and push the player away. That is how the player gets around."
                    .to_owned(),
            ],
            after: vec![
                "Aimbeast never pushes the player for a shot of their own. So the player can leap."
                    .to_owned(),
                format!(
                    "A leap gives {back:.0} cm/s away from where you look, and {up:.0} cm/s up, as the shot does that throws you farthest. The next one works after {pause:.1} s."
                ),
                format!(
                    "Only a second press of {key} in the air leaps. The first one jumps, with {jump:.0} cm/s up, as much as a shot straight down gives."
                ),
            ],
            differences: vec![
                "Each leap is as strong and as steep as any other, wherever you aim.".to_owned(),
                alone.to_owned(),
            ],
            changes: vec![
                "LeapDistanceMin and LeapDistanceMax are negative, so the leap goes backwards."
                    .to_owned(),
            ],
        }
    }
}
