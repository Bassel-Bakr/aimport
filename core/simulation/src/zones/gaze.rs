//! What the controller of a bot looks at, which turns the bot before each of its movements (docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

/// What a controller looks at rather than along the way of its bot. It keeps that over all lives (`K2_SetFocus` and `K2_SetFocalPoint`, 0x143371610).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) enum Focus {
    /// It has not been told yet.
    #[default]
    Nothing,
    /// The player, as long as there is one.
    Player,
    /// A place on the map.
    Place([f64; 2]),
}

/// How a controller learns what to look at: from the service of its behavior tree (`SetTargetFocus`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Gaze {
    /// What it looks at.
    pub focus: Focus,
    /// Whether the service takes a step with the next one of the tree. It only does so in every other one, because it leaves with the end of the
    /// sequence to which it belongs, and is only there again after the next begin of that.
    is_due: bool,
}

impl Gaze {
    /// Returns that of a bot whose last life has left this focus.
    pub fn after(focus: Focus) -> Self {
        Self {
            focus,
            is_due: false,
        }
    }

    /// Lets the behavior tree take a step. Its service names what is to look at, if there is still a player.
    pub fn step(&mut self, focus: Option<Focus>) {
        if self.is_due {
            self.focus = focus.unwrap_or(self.focus);
        }
        self.is_due = !self.is_due;
    }
}
