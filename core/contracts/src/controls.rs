//! Which keys a player needs, besides those of the weapon (docs/porting-followup.md, C-122).

use crate::scenario::Scenario;
use std::fmt;

/// Which keys do something.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Controls {
    /// Whether a recording moves the player, so that no key does.
    is_led: bool,
    /// Whether the keys for walking move the player.
    walks: bool,
    /// Whether the key for jumping does. Nobody without gravity gets to the ground, which a jump needs in both games.
    jumps: bool,
}

/// What a player does with other keys than before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Change {
    /// The player has to hold a key, but a recording did that before.
    Released,
    /// A recording moves the player, who did that with keys before.
    Led,
    /// The keys for walking move the player, and nothing did before.
    Walks,
    /// Nothing moves the player any more.
    Stands,
    /// The key for jumping does something that it did not before.
    Jumps,
    /// The key for jumping does nothing any more.
    Stays,
}

impl fmt::Display for Change {
    /// Says what is otherwise.
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(match self {
            Self::Released => {
                "has to hold the keys for walking, but a recording does that in the source"
            }
            Self::Led => "is moved by a recording, but walks by keys in the source",
            Self::Walks => "walks by keys, but cannot walk in the source",
            Self::Stands => "cannot move any more",
            Self::Jumps => "jumps by a key, but cannot jump in the source",
            Self::Stays => "cannot jump any more",
        })
    }
}

impl Controls {
    /// Reads them from a scenario, if it has a player.
    pub fn of(scenario: &Scenario) -> Option<Self> {
        let player = &scenario.player.as_ref()?.value;
        let movement = &player.character.movement;
        let is_led = player.possession.is_some();
        let lands = movement.gravity != 0.0;
        Some(Self {
            is_led,
            walks: !is_led && movement.speed > 0.0,
            jumps: !is_led && lands && movement.can_jump && movement.jump_speed.max > 0.0,
        })
    }

    /// Lists what is otherwise in a new version.
    pub fn changes(self, new: Self) -> Vec<Change> {
        let changes = [
            (self.is_led && new.walks, Change::Released),
            (self.walks && new.is_led, Change::Led),
            (!self.is_led && !self.walks && new.walks, Change::Walks),
            (
                (self.is_led || self.walks) && !new.is_led && !new.walks,
                Change::Stands,
            ),
            (!self.jumps && new.jumps, Change::Jumps),
            (self.jumps && !new.jumps, Change::Stays),
        ];
        let changes = changes.into_iter().filter(|(is_so, _)| *is_so);
        changes.map(|(_, change)| change).collect()
    }
}
