//! The kinds of bots of a scenario in their room.

use super::Traveler;
use contracts::scenario::BotKind;
use contracts::scenario::map::{Map, Path};
use contracts::scenario::profiles::Bot;
use physics::heights::dice::Dice;
use physics::obstacles::Obstacles;
use physics::pushing::Pushers;

/// A kind of bot in its room.
pub struct Role<'a> {
    /// The bot.
    pub bot: &'a Bot,
    /// The bot with what it can meet.
    pub(super) traveler: Traveler<'a>,
    /// The bots that push it.
    pub(super) pushers: Pushers,
    /// The way that it follows, if it does.
    pub(super) path: Option<&'a Path>,
    /// How far the eyes of the player are above the middle of the body.
    pub(super) player_eyes: f64,
}

impl<'a> Role<'a> {
    /// Returns the map of its room.
    pub(crate) fn map(&self) -> &'a Map {
        self.traveler.map
    }

    /// Tells it how far the eyes of the player are above the middle of the body.
    pub fn facing(self, player_eyes: f64) -> Self {
        Self {
            player_eyes,
            ..self
        }
    }

    /// Returns the number of the pattern that the bot takes after the one with a number.
    pub(super) fn next(&self, last: usize, came: &mut u64, dice: &mut Dice) -> usize {
        if self.bot.patterns_in_order {
            (last + 1) % self.traveler.patterns.len().max(1)
        } else {
            self.traveler.drawn(came, dice)
        }
    }

    /// Returns one of the bots of a scenario, if there is a place for it and for a player.
    pub fn new(
        kind: &'a BotKind,
        kinds: &[BotKind],
        map: &'a Map,
        obstacles: &'a Obstacles,
    ) -> Option<Self> {
        let pushers = Pushers::of(&kind.name, kinds, map, obstacles);
        Self::pushed(kind, pushers, map, obstacles)
    }

    /// Returns a bot that some others push, if there is a place for it and for a player.
    pub fn pushed(
        kind: &'a BotKind,
        pushers: Pushers,
        map: &'a Map,
        obstacles: &'a Obstacles,
    ) -> Option<Self> {
        let bot = &kind.profile.as_ref()?.value;
        let player = map.player_spawns.first()?.position;
        let starts = map.areas(&kind.name).to_vec();
        let mut groups = map.spawn_groups.iter();
        let group = groups.find(|group| {
            let mut names = group.bots.iter();
            names.any(|name| name.eq_ignore_ascii_case(&kind.name))
        });
        let path = group.and_then(|group| group.path.as_ref());
        (!starts.is_empty()).then(|| Self {
            bot,
            traveler: Traveler {
                character: &bot.character,
                patterns: &bot.patterns,
                once: &bot.patterns_once,
                pattern_time: bot.pattern_time,
                starts,
                player: [player.x, player.y],
                is_player: false,
                keeps_view: bot.keeps_view,
                map,
                obstacles,
            },
            pushers,
            path: path.map(|path| &path.value).filter(|path| path.speed > 0.0),
            player_eyes: 0.0,
        })
    }
}
