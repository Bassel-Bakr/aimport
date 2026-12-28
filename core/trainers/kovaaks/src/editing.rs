//! Changes a copy of a scenario in its text (docs/builder.md).

mod notes;
mod path;
#[cfg(test)]
mod tests;
mod trails;

use crate::editing::path::Course;
use crate::editing::trails::Trails;
use crate::file::format::{Document, Line, Section};
use crate::file::header;
use crate::map::light::LIGHT;
use crate::map::pieces::Pieces;
use crate::map::reflex::unplaced;
use contracts::NewScenario;
use contracts::draft::{
    About, Change, Dial, Draft, Field, Goal, Group, Order, Pick, Sheet, dial, is_fleeting,
};
use support::draft::{Usual, check, choice, setting, sort, usual};
use support::settings::{Key, parse_signed};

/// Names the settings of the scenario itself in a change.
const TOP: &str = "top";

/// The setting with the name of a scenario or a section, which only the name of the copy changes.
const NAME: &str = "Name";

/// The setting with the name of the file of the map.
const MAP_NAME: &str = "MapName";

/// Settings that name sections, besides those that end with `ProfileNames`.
const NAMING: [&str; 5] = [
    "PlayerProfile",
    "AddedBots",
    "CharacterProfile",
    "AlsoShoot",
    "ADSShoot",
];

/// The usual settings of a scenario.
const SCENARIO: &[Usual] = &[
    usual("Timelimit", "Time", "s"),
    usual("Timescale", "Speed of the game", "×"),
    usual("AddedBots", "Bots, one for each place", ""),
    usual("PlayerProfile", "Character of the player", ""),
    usual("ScorePerKill", "Points for a kill", ""),
    usual("ScorePerHit", "Points for a hit", ""),
    usual("ScorePerDamage", "Points for damage", "per HP"),
    usual("ScoreLossPerMiss", "Points lost by a miss", ""),
    usual("EndChallengeAfterKills", "Ends after this many kills", ""),
    usual("MapScale", "Size of the map", "×"),
    usual("LockedFOVMin", "Smallest field of view", "°"),
    usual("LockedFOVMax", "Largest field of view", "°"),
];

/// The settings that decide about the points.
const DIALS: &[Dial] = &[
    dial(Goal::Kill, TOP, "ScorePerKill"),
    dial(Goal::Hit, TOP, "ScorePerHit"),
    dial(Goal::Miss, TOP, "ScoreLossPerMiss"),
    Dial {
        states: Some(["false", "true"]),
        ..dial(Goal::Accuracy, TOP, "ScoreMultAccuracy")
    },
];

/// The setting with the description.
const DESCRIPTION: &str = "Description";

/// The setting with the tags for a search.
const TAGS: &str = "SearchTags";

/// What a scenario says about itself.
const ABOUT: About = About {
    group: TOP,
    text: Some([DESCRIPTION, "[nl]"]),
    picks: &[
        Pick {
            key: "AimTypeTag",
            label: "Type of aim",
            options: &[("", &["Clicking", "Tracking", "Target Switching", "Other"])],
        },
        Pick {
            key: "AimSubTypeTag",
            label: "Subtype",
            options: &[
                ("Clicking", &["Static", "Dynamic", "Both", "Other"]),
                ("Tracking", &["Smoothness", "Reactivity", "Both", "Other"]),
                ("Target Switching", &["Static", "Slow", "Fast", "Other"]),
                ("Other", &["Other"]),
            ],
        },
        Pick {
            key: "DifficultyTag",
            label: "Difficulty",
            options: &[("", &["1", "2", "3", "4", "5"])],
        },
    ],
    tags: Some(TAGS),
    can_add: true,
};

/// The usual settings of a character.
const CHARACTER: &[Usual] = &[
    usual("MaxHealth", "Health", "HP"),
    usual("MaxSpeed", "Speed", "cm/s"),
    usual("Acceleration", "Acceleration", "cm/s²"),
    choice(
        "MainBBType",
        "Shape",
        &["Spheroid", "Cylindrical", "Cuboid"],
    ),
    usual("MainBBRadius", "Radius", "cm"),
    usual("MainBBHeight", "Height", "cm"),
    usual("MainBBHasHead", "Has a head", ""),
    usual("MainBBHeadRadius", "Radius of the head", "cm"),
    usual("MinRespawnDelay", "Shortest time until it is back", "s"),
    usual("MaxRespawnDelay", "Longest time until it is back", "s"),
    usual("WeaponProfileNames", "Weapons", ""),
    usual("Gravity", "Gravity", "×"),
    usual("JumpVelocity", "Speed of a jump", "cm/s"),
];

/// The usual settings of a bot.
const BOT: &[Usual] = &[
    usual("CharacterProfile", "Character", ""),
    usual("DodgeProfileNames", "Movements", ""),
    usual("DodgeProfileWeights", "Weights of the movements", ""),
    usual(
        "DodgeProfileMinChangeTime",
        "Shortest time of a movement",
        "s",
    ),
    usual(
        "DodgeProfileMaxChangeTime",
        "Longest time of a movement",
        "s",
    ),
    usual(
        "UseMinimumRespawnTime",
        "Always back after the shortest time",
        "",
    ),
];

/// The usual settings of a weapon.
const WEAPON: &[Usual] = &[
    usual("DamagePerShot", "Damage", "HP"),
    usual("HeadshotMultiplier", "Damage at the head", "×"),
    usual("TimeBetweenShots", "Time between shots", "s"),
    choice("Category", "Trigger", &["FullyAuto", "SemiAuto"]),
    choice("Type", "Kind", &["Hitscan", "Projectile"]),
    usual("ShotsPerClick", "Bullets of a shot", ""),
    usual("MagazineMax", "Shots until it reloads", ""),
    usual("ReloadTimeFromEmpty", "Time to reload", "s"),
];

/// The usual settings of a movement.
const MOVEMENT: &[Usual] = &[
    usual("MinLRTimeChange", "Shortest time left or right", "s"),
    usual("MaxLRTimeChange", "Longest time left or right", "s"),
    usual("LeftStrafeTimeMult", "Time to the left", "×"),
    usual("RightStrafeTimeMult", "Time to the right", "×"),
    usual("MinFBTimeChange", "Shortest time ahead or back", "s"),
    usual("MaxFBTimeChange", "Longest time ahead or back", "s"),
    usual("StrafeSwapMinPause", "Shortest pause at a turn", "s"),
    usual("StrafeSwapMaxPause", "Longest pause at a turn", "s"),
    usual("MinTargetDistance", "Smallest distance to the player", "cm"),
    usual("MaxTargetDistance", "Largest distance to the player", "cm"),
    usual("JumpFrequency", "Share of time with jumps", ""),
];

/// Changes a scenario.
pub(crate) fn edit(document: &mut Document, order: Order) -> Result<Draft, String> {
    let Document { top, sections, map } = document;
    let mut pieces = Pieces::read(map, scale(top));
    fit(&mut pieces, top);
    let mut trails = Trails::default();
    pieces.annotate(notes::take(sections));
    for (position, change) in order.changes.iter().enumerate() {
        pieces.change = matches!(
            change,
            Change::Shape { .. }
                | Change::Labels { .. }
                | Change::Path { .. }
                | Change::Spawns { .. }
                | Change::Copies { .. }
        )
        .then_some(position);
        match change {
            Change::Set { group, key, value } => {
                set(top, sections, group, key, value)?;
                fit(&mut pieces, top);
            }
            Change::Place {
                item,
                middle,
                size,
                turn,
            } => pieces.place(item, [*middle, *size, *turn])?,
            Change::Copy { item } => pieces.copy(item)?,
            Change::Remove { item } => pieces.remove(item)?,
            Change::Add { kind, middle } => pieces.add(kind, *middle, teams(top))?,
            Change::Path { bot, points, speed } => {
                let speed = *speed;
                let course = Course { bot, points, speed };
                let trail = course.apply(top, sections, &mut pieces, &trails)?;
                trails.add(trail, position);
            }
            Change::Shape { coats, place, note } => pieces.shape(coats, *place, note.as_deref())?,
            Change::Labels { writing, note } => pieces.write(writing, note.as_deref())?,
            Change::Hide { item } => pieces.hide(item)?,
            Change::Update => {
                pieces.update()?;
                name_new_map(top);
            }
            Change::Drop { change } => {
                pieces.take_back(*change);
                trails.take_back(*change, sections);
            }
            Change::Spawns { places, is_only } => {
                let rise = path::first_rise(top, sections);
                let places: Vec<_> = places.iter().map(|[x, y, z]| [*x, *y, z - rise]).collect();
                pieces.spread(&places, teams(top), *is_only)?;
            }
            Change::Copies { of, places } => {
                pieces.learn(of, teams(top))?;
                if !is_fleeting(order.changes, position) {
                    pieces.multiply(places)?;
                }
            }
            Change::Grow { .. } | Change::Shrink { .. } => {
                return Err("a scenario of KovaaKs has no such list".to_owned());
            }
        }
    }
    let items = pieces.items();
    let kinds = pieces.kinds();
    let colours = pieces.free_colours();
    let is_old = pieces.is_old();
    let map = pieces.map();
    notes::put(sections, &pieces.marks());
    document.map = map;
    let sheet = Sheet {
        groups: groups(document),
        items,
        kinds,
        colours,
        light: colours.is_some().then_some(LIGHT),
        has_paths: colours.is_some(),
        is_old,
        dials: DIALS,
        about: ABOUT,
    };
    rename(&mut document.top, order.name);
    Ok(Draft {
        sheet,
        files: NewScenario {
            content: document.to_string().into_bytes(),
            parts: Vec::new(),
        },
    })
}

/// Gives the scenario another name.
fn rename(top: &mut Vec<Line>, name: &str) {
    if replace(top, NAME, name).is_none() {
        let line = Line::Pair {
            key: NAME.into(),
            value: name.to_owned().into(),
        };
        top.insert(0, line);
    }
}

/// Gives the map the ending of one in the format of now.
fn name_new_map(top: &mut [Line]) {
    let stem = text(top, MAP_NAME).and_then(|name| name.strip_suffix(".map"));
    if let Some(name) = stem.map(|stem| format!("{stem}.json")) {
        replace(top, MAP_NAME, &name);
    }
}

/// Gives all lines of a setting another value, if there are any.
fn replace(lines: &mut [Line], wanted: &str, new: &str) -> Option<()> {
    let mut is_found = None;
    for line in lines {
        if let Line::Pair { key, value } = line
            && Key(key) == Key(wanted)
        {
            *value = new.to_owned().into();
            is_found = Some(());
        }
    }
    is_found
}

/// Changes a setting.
fn set<'a>(
    top: &mut Vec<Line<'a>>,
    sections: &mut [Section<'a>],
    group: &str,
    key: &str,
    value: &str,
) -> Result<(), String> {
    let lines = match group.parse::<usize>() {
        _ if group == TOP => Some(top),
        Ok(index) => sections.get_mut(index).map(|section| &mut section.lines),
        Err(_) => None,
    };
    let missing = || format!("there is no setting {key}");
    let lines = lines
        .filter(|_| Key(key) != Key(NAME))
        .ok_or_else(missing)?;
    let is_free = group == TOP && [DESCRIPTION, TAGS].iter().any(|it| Key(it) == Key(key));
    let old = text(lines, key).filter(|_| !is_free);
    check(old.map_or("text", kind), value)?;
    if replace(lines, key, value).is_some() {
        return Ok(());
    }
    let is_pick = ABOUT.picks.iter().any(|it| Key(it.key) == Key(key));
    if !is_free && !(group == TOP && is_pick) {
        return Err(missing());
    }
    header::add(lines, key, value);
    Ok(())
}

/// Returns the tags of a scenario for a search.
pub(crate) fn tags(content: &str) -> Vec<String> {
    let top = content.lines().take_while(|line| !line.starts_with('['));
    let pairs = top.filter_map(|line| line.split_once('='));
    let tags = pairs.filter(|(key, _)| Key(key.trim()) == Key(TAGS)).last();
    let tags = tags.into_iter().flat_map(|(_, tags)| tags.split(','));
    let tags = tags.map(str::trim).filter(|tag| !tag.is_empty());
    tags.map(str::to_owned).collect()
}

/// Returns the value of a setting, which its last line has.
fn text<'a>(lines: &'a [Line], wanted: &str) -> Option<&'a str> {
    lines.iter().rev().find_map(|line| match line {
        Line::Pair { key, value } if Key(key) == Key(wanted) => Some(value.as_ref()),
        _ => None,
    })
}

/// Gives the objects of a map its scale, and a place to those that have none.
fn fit(pieces: &mut Pieces, top: &[Line]) {
    let version = text(top, "GameVersion").unwrap_or_default();
    pieces.scale = scale(top);
    pieces.unplaced = unplaced(version, pieces.scale);
}

/// Returns the scale of the map.
fn scale(top: &[Line]) -> f64 {
    let scale = text(top, "MapScale").and_then(parse_signed);
    scale.filter(|scale| *scale > 0.0).unwrap_or(1.0)
}

/// Returns the numbers of the teams of the player and of the first bot.
fn teams<'a>(top: &'a [Line]) -> [&'a str; 2] {
    let [player, bots] = ["PlayerTeam", "BotTeams"].map(|key| text(top, key).unwrap_or_default());
    [player, bots.split(';').next().unwrap_or_default()]
}

/// Says what a setting with this value takes.
fn kind(value: &str) -> &'static str {
    if ["true", "false"].contains(&value.to_ascii_lowercase().as_str()) {
        "switch"
    } else if parse_signed(value).is_some() {
        "number"
    } else {
        "text"
    }
}

/// Returns what a section is about, and its usual settings.
fn topic(section: &Section, player: &str) -> (&'static str, &'static [Usual]) {
    match section.name.as_ref() {
        "Character Profile" if is_named(section, player) => ("player", CHARACTER),
        "Character Profile" => ("bot", CHARACTER),
        "Bot Profile" | "Bot Rotation Profile" => ("bot", BOT),
        "Weapon Profile" => ("weapon", WEAPON),
        "Dodge Profile" => ("movement", MOVEMENT),
        _ => ("other", &[]),
    }
}

/// Tells whether a section has this name, which may have the extension of its kind.
fn is_named(section: &Section, name: &str) -> bool {
    let own = text(&section.lines, NAME).unwrap_or_default();
    let stem = name.rsplit_once('.').map(|(stem, _)| stem);
    let mut names = [Some(name), stem].into_iter().flatten();
    !own.is_empty() && names.any(|name| Key(name) == Key(own))
}

/// Tells which sections the scenario uses, directly or by others.
fn used(document: &Document) -> Vec<bool> {
    let mut used = vec![false; document.sections.len()];
    let mut open = vec![&document.top];
    while let Some(lines) = open.pop() {
        for name in lines.iter().flat_map(names) {
            for (section, is_used) in document.sections.iter().zip(&mut used) {
                if !*is_used && is_named(section, name) {
                    *is_used = true;
                    open.push(&section.lines);
                }
            }
        }
    }
    used
}

/// Returns the names of sections in a line.
fn names<'a>(line: &'a Line) -> impl Iterator<Item = &'a str> {
    let value = match line {
        Line::Pair { key, value }
            if key.ends_with("ProfileNames") || NAMING.iter().any(|it| Key(it) == Key(key)) =>
        {
            value
        }
        _ => "",
    };
    value.split(';').filter(|name| !name.is_empty())
}

/// Lists all settings.
fn groups(document: &Document) -> Vec<Group> {
    let player = text(&document.top, "PlayerProfile").unwrap_or_default();
    let top = Group {
        id: TOP.to_owned(),
        kind: "scenario",
        name: text(&document.top, NAME).unwrap_or_default().to_owned(),
        is_used: true,
        fields: fields(&document.top, SCENARIO),
        lists: Vec::new(),
    };
    let sections = document.sections.iter().zip(used(document)).enumerate();
    let sections = sections.map(|(index, (section, is_used))| {
        let (kind, usual) = topic(section, player);
        let name = text(&section.lines, NAME).unwrap_or_default();
        Group {
            id: index.to_string(),
            kind,
            name: format!("{name} ({})", section.name),
            is_used,
            fields: fields(&section.lines, usual),
            lists: Vec::new(),
        }
    });
    std::iter::once(top).chain(sections).collect()
}

/// Lists the settings in some lines, with the usual ones first. Only the last line of each counts.
fn fields(lines: &[Line], usual: &[Usual]) -> Vec<Field> {
    let mut fields: Vec<Field> = Vec::new();
    for line in lines {
        let Line::Pair { key, value } = line else {
            continue;
        };
        if Key(key) == Key(NAME) {
            continue;
        }
        let kind = kind(value);
        let value = match kind {
            "switch" => value.to_ascii_lowercase(),
            _ => value.to_string(),
        };
        let kind = match kind {
            "number" if !value.contains('.') => "whole",
            _ => kind,
        };
        fields.retain(|field| Key(&field.key) != Key(key));
        fields.push(setting(key, value, kind, usual));
    }
    sort(&mut fields, usual);
    fields
}
