//! What paths have changed about bots, so that it can be taken back (docs/builder.md).

use crate::editing::path::{BOT, CHARACTER, DODGE};
use crate::editing::{is_named, replace, text};
use crate::file::format::{Line, Section};
use support::settings::Key;

/// The settings of a bot that a path changes.
const CHANGED: [&str; 4] = [
    "CharacterProfile",
    "DodgeProfileNames",
    "DodgeProfileWeights",
    STILL,
];

/// The setting that keeps a bot from using its movements.
pub(super) const STILL: &str = "NoDodging";

/// What a path has changed about its bot.
#[derive(Debug, Clone)]
pub(super) struct Trail {
    /// The name of the character that the bot got.
    pub(super) character: String,
    /// The name of the movement that it got.
    pub(super) movement: String,
    /// The settings that it had before.
    before: [Option<String>; 4],
    /// The position of the change that added the path.
    change: usize,
    /// Whether the path is gone.
    is_gone: bool,
}

/// All paths that somebody has added.
#[derive(Debug, Default)]
pub(super) struct Trails(Vec<Trail>);

impl Trail {
    /// Remembers the settings of a bot that is about to get a character and a movement.
    pub(super) fn of(bot: &[Line], character: String, movement: String) -> Self {
        Self {
            character,
            movement,
            before: CHANGED.map(|key| text(bot, key).map(str::to_owned)),
            change: 0,
            is_gone: false,
        }
    }

    /// Tells whether a bot follows this path.
    fn leads(&self, bot: &[Line]) -> bool {
        text(bot, CHANGED[0]).is_some_and(|name| Key(name) == Key(&self.character))
    }

    /// Tells whether a section was made for this path.
    fn owns(&self, section: &Section) -> bool {
        let own = [(CHARACTER, &self.character), (DODGE, &self.movement)];
        let mut own = own.iter();
        own.any(|(kind, name)| section.name == *kind && is_named(section, name))
    }

    /// Gives a bot the settings that it had before.
    fn restore(&self, bot: &mut Vec<Line>) {
        for (wanted, old) in CHANGED.iter().zip(&self.before) {
            let is_it =
                |line: &Line| matches!(line, Line::Pair { key, .. } if Key(key) == Key(wanted));
            match old {
                Some(old) => drop(replace(bot, wanted, old)),
                None => bot.retain(|line| !is_it(line)),
            }
        }
    }
}

impl Trails {
    /// Remembers a path that a change has added.
    pub(super) fn add(&mut self, trail: Trail, change: usize) {
        self.0.push(Trail { change, ..trail });
    }

    /// Tells whether a path has ever used a name for a character or a movement, also if it is gone.
    pub(super) fn has(&self, name: &str) -> bool {
        let mut trails = self.0.iter();
        trails
            .any(|it| [&it.character, &it.movement].map(|own| Key(own) == Key(name)) != [false; 2])
    }

    /// Takes the path of a change away. Its bot moves as it did before, or follows an older path that is still there.
    pub(super) fn take_back(&mut self, change: usize, sections: &mut Vec<Section>) {
        for trail in self.0.iter_mut().filter(|trail| trail.change == change) {
            trail.is_gone = true;
        }
        let gone: Vec<_> = self.0.iter().filter(|trail| trail.is_gone).collect();
        for bot in sections.iter_mut().filter(|section| section.name == BOT) {
            while let Some(trail) = gone.iter().find(|trail| trail.leads(&bot.lines)) {
                trail.restore(&mut bot.lines);
            }
        }
        sections.retain(|section| !gone.iter().any(|trail| trail.owns(section)));
    }
}
