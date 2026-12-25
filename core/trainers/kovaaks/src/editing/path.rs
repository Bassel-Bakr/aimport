//! Lets the bots with a name follow a path (docs/builder.md).

#[cfg(test)]
mod tests;

use crate::body::read::hitbox;
use crate::common::rise::Rise;
use crate::common::slots::slot_bots;
use crate::common::teams::Teams;
use crate::editing::trails::{STILL, Trail, Trails};
use crate::editing::{NAME, is_named, replace, teams, text};
use crate::file::format::{Line, Section};
use crate::file::profiles::Profiles;
use crate::file::sections::profile_name;
use crate::file::text::{format_number, format_vector, parse_vector};
use crate::map::pieces::Pieces;
use crate::movement::tilts::own_name;
use crate::movement::write::follower;
use crate::path::aiming::Aim;
use crate::path::write::{PATH_ACCELERATION, course};
use geometry::space::Point;
use support::settings::Settings;

/// The sections of bots.
pub(super) const BOT: &str = "Bot Profile";

/// The sections of characters.
pub(super) const CHARACTER: &str = "Character Profile";

/// The sections of movements.
pub(super) const DODGE: &str = "Dodge Profile";

/// Fewest points of a path. With two of them, it would be a movement to and fro.
const FEWEST: usize = 3;

/// Reason for a path that leads nowhere.
const SHORT: &str = "a path needs three points and a speed";

/// Reason for a bot that the scenario does not have, or whose character it does not have.
const NO_BOT: &str = "the scenario has no such bot, or its character is missing";

/// A path that a bot should follow.
#[derive(Debug, Clone, Copy)]
pub(super) struct Course<'a> {
    /// The name of the bot.
    pub(super) bot: &'a str,
    /// Where the middle of its body turns.
    pub(super) points: &'a [[f64; 3]],
    /// Its speed.
    pub(super) speed: f64,
}

impl Course<'_> {
    /// Gives the bot a character and a movement of its own that follow the path, and puts its waypoints into the map.
    /// Returns how it was before.
    pub(super) fn apply(
        self,
        top: &[Line],
        sections: &mut Vec<Section>,
        pieces: &mut Pieces,
        trails: &Trails,
    ) -> Result<Trail, String> {
        let own = own_name(self.bot);
        let bot = find(sections, BOT, self.bot).or_else(|| find(sections, BOT, own));
        let bot = bot.ok_or(NO_BOT)?;
        let old = text(&sections[bot].lines, "CharacterProfile").unwrap_or_default();
        let body = find(sections, CHARACTER, old).ok_or(NO_BOT)?;
        let profile = Profiles::new(sections).character(old);
        let aim = Aim::of(&hitbox(&profile));
        let points: Vec<_> = self.points.iter().copied().map(Point::from).collect();
        let mut waypoints = aim.waypoints(&points);
        if waypoints.len() < FEWEST || self.speed <= 0.0 {
            return Err(SHORT.to_owned());
        }
        waypoints.rotate_left(1);
        let settings = self.settings(&profile, aim.can_fly());
        let all = names(sections);
        let [character, movement] =
            [CHARACTER, DODGE].map(|kind| free_name(sections, trails, kind, own));
        pieces.append(&objects(
            points[0],
            &waypoints,
            team(top),
            pieces,
            &character,
        ))?;
        pieces.reserve(&all, team(top));
        let mut new = sections[body].clone();
        put(&mut new.lines, NAME, character.clone());
        for (key, value) in settings {
            put(&mut new.lines, key, value);
        }
        let lines = &mut sections[bot].lines;
        let trail = Trail::of(lines, character.clone(), movement.clone());
        put(lines, "CharacterProfile", character);
        put(lines, "DodgeProfileNames", movement.clone());
        put(lines, "DodgeProfileWeights", "1.0".to_owned());
        replace(lines, STILL, "false");
        sections.push(new);
        sections.extend(follower(&movement));
        Ok(trail)
    }

    /// Returns the settings of a character with a profile that follows the path with its speed, and flies if it can. It
    /// appears with the middle of its body at the spawn point. If it flew before, it does not fall.
    fn settings(self, old: &Settings, flies: bool) -> Vec<(&'static str, String)> {
        let speed = format_number(self.speed);
        let acceleration = format_number(PATH_ACCELERATION);
        let offset = format_vector([0.0, 0.0, -Rise::read(old).body()]);
        let mut settings = vec![
            ("SpawnOffsetMin", offset.clone()),
            ("SpawnOffsetMax", offset),
            ("MaxSpeed", speed.clone()),
            ("Acceleration", acceleration.clone()),
            ("ForwardSpeedBias", format_number(1.0)),
            ("IsFlyer", flies.to_string()),
        ];
        if flies || old.flag("IsFlyer") {
            settings.push(("Gravity", format_number(0.0)));
        }
        if flies {
            let none = ["Friction", "BrakingFrictionFactor"];
            settings.extend(none.map(|key| (key, format_number(0.0))));
            settings.extend([
                ("FlightObeysPitch", true.to_string()),
                ("FlightVelocityUp", speed.clone()),
                ("FlightVelocityDown", speed),
                ("FlightAccelUp", acceleration.clone()),
                ("FlightAccelDown", acceleration),
            ]);
        }
        settings
    }
}

/// Returns how far above its spawn point the middle of the first bot appears.
pub(super) fn first_rise(top: &[Line], sections: &[Section]) -> f64 {
    let profiles = Profiles::new(sections);
    let slots = text(top, "AddedBots").unwrap_or_default();
    let slot = slots.split(';').next().unwrap_or_default();
    let bots = slot_bots(&profiles, slot);
    let bot = bots.first().and_then(|name| find(sections, BOT, name));
    let character = bot.and_then(|bot| text(&sections[bot].lines, "CharacterProfile"));
    let Some(character) = character else {
        return 0.0;
    };
    let profile = profiles.character(character);
    let ends = ["SpawnOffsetMin", "SpawnOffsetMax"].map(|key| profile.get(key).map(parse_vector));
    let ends = ends.map(|end| end.map_or(0.0, |end| end.z));
    Rise::read(&profile).body() + f64::midpoint(ends[0], ends[1])
}

/// Returns the names of all bots that are too high to fly along a path.
pub(super) fn walkers(sections: &[Section]) -> Vec<String> {
    let profiles = Profiles::new(sections);
    let bots = sections.iter().filter(|section| section.name == BOT);
    let bots = bots.filter(|bot| {
        let character = text(&bot.lines, "CharacterProfile").unwrap_or_default();
        !Aim::of(&hitbox(&profiles.character(character))).can_fly()
    });
    let names = bots.filter_map(|bot| text(&bot.lines, NAME));
    names.map(ToOwned::to_owned).collect()
}

/// Returns the waypoints of a map and the spawn point of a character of some teams that follows them from a start on.
fn objects(
    start: Point,
    waypoints: &[Point],
    teams: u32,
    pieces: &Pieces,
    character: &str,
) -> Vec<serde_json::Value> {
    let shrunk = |point: &Point| *point * (1.0 / pieces.scale);
    let waypoints: Vec<_> = waypoints.iter().map(shrunk).collect();
    let mut groups = 1..;
    let group = groups.find(|group| !pieces.has(&format!("\"Path{group}_1\"")));
    let group = group.unwrap_or_default();
    course(&waypoints, shrunk(&start), group, character, teams)
}

/// Finds a section of a kind by its name.
fn find(sections: &[Section], kind: &str, name: &str) -> Option<usize> {
    let mut sections = sections.iter();
    sections.position(|section| section.name == kind && is_named(section, name))
}

/// Returns the names of all characters, with commas between them.
fn names(sections: &[Section]) -> String {
    let characters = sections.iter().filter(|section| section.name == CHARACTER);
    let names = characters.filter_map(|section| text(&section.lines, NAME));
    names.collect::<Vec<_>>().join(",")
}

/// Returns the team of the first bot, with a bit for each team.
fn team(top: &[Line]) -> u32 {
    match Teams::of(teams(top)[1]).0 {
        0 => 0b10,
        team => team,
    }
}

/// Returns a name for something of a bot that no other section of a kind has, and no path ever had.
fn free_name(sections: &[Section], trails: &Trails, kind: &str, bot: &str) -> String {
    let first = profile_name(&format!("{bot} path"));
    let mut names = std::iter::once(first.clone()).chain((2..).map(|it| format!("{first} {it}")));
    let free = names.find(|name| find(sections, kind, name).is_none() && !trails.has(name));
    free.unwrap_or(first)
}

/// Gives a setting another value, or adds it.
fn put(lines: &mut Vec<Line>, key: &'static str, value: String) {
    if replace(lines, key, &value).is_none() {
        lines.insert(
            0,
            Line::Pair {
                key: key.into(),
                value: value.into(),
            },
        );
    }
}
