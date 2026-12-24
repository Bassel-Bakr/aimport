//! Changes a copy of a scenario in its text (docs/builder.md).

use super::format::{Document, Line, Map, Section};
use super::map::pieces::Pieces;
use crate::contracts::NewScenario;
use crate::contracts::draft::{Change, Draft, Field, Group, Order, Sheet};
use crate::draft::{Usual, check, choice, setting, sort, usual};
use crate::settings::{Key, parse_signed};

/// Names the settings of the scenario itself in a change.
const TOP: &str = "top";

/// The setting with the name of a scenario or a section, which only the name of the copy changes.
const NAME: &str = "Name";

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
pub(super) fn edit(document: &mut Document, order: Order) -> Result<Draft, String> {
    let Document { top, sections, map } = document;
    let mut pieces = Pieces::read(map, scale(top));
    for change in order.changes {
        match change {
            Change::Set { group, key, value } => {
                set(top, sections, group, key, value)?;
                pieces.scale = scale(top);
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
            Change::Grow { .. } | Change::Shrink { .. } => {
                return Err("a scenario of KovaaKs has no such list".to_owned());
            }
        }
    }
    let items = pieces.items();
    let kinds = pieces.kinds();
    let text = pieces.text();
    document.map = match map {
        Map::Json(_) => Map::Json(text.into()),
        Map::Reflex(_) => Map::Reflex(text.into()),
    };
    let sheet = Sheet {
        groups: groups(document),
        items,
        kinds,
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
    let old = text(lines, key).ok_or_else(missing)?;
    check(kind(old), value)?;
    replace(lines, key, value).ok_or_else(missing)
}

/// Returns the value of a setting, which its last line has.
fn text<'a>(lines: &'a [Line], wanted: &str) -> Option<&'a str> {
    lines.iter().rev().find_map(|line| match line {
        Line::Pair { key, value } if Key(key) == Key(wanted) => Some(value.as_ref()),
        _ => None,
    })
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
        fields.retain(|field| Key(&field.key) != Key(key));
        fields.push(setting(key, value, kind, usual));
    }
    sort(&mut fields, usual);
    fields
}

/// Tests for the changes.
#[cfg(test)]
mod tests {
    use super::*;

    /// A scenario with a bot that is used and one that is not.
    const TEXT: &str = "Name=Old\r\nTimelimit=60.0\r\nPlayerProfile=Me\r\nAddedBots=a.bot;a.bot\r\n\
        MapScale=2.0\r\nOdd line\r\n[Bot Profile]\r\nName=a\r\nCharacterProfile=body\r\n\
        [Bot Profile]\r\nName=b\r\nCharacterProfile=body\r\n[Character Profile]\r\nName=Me\r\n\
        MaxHealth=1.0\r\nWeaponProfileNames=gun;;\r\n[Character Profile]\r\nName=body\r\n\
        MaxHealth=5.0\r\nInvincible=False\r\n[Weapon Profile]\r\nName=gun\r\nDamagePerShot=1.0\r\n\
        [Map Data]\r\n{\"objects\":[{\"type\":\"gameObject\",\"name\":\"SpawnPoint\",\
        \"location\":\"1.0, 2.0, 3.0\",\"rotation\":\"0.0, 0.0, 0.0\",\"scale\":\"1.0, 1.0, 1.0\"}]}";

    /// Changes the scenario, and returns what can be changed then and its text.
    fn change(changes: &[Change]) -> Result<(Sheet, String), String> {
        let mut document = Document::parse(TEXT).expect("the text is valid");
        let order = Order {
            name: "New",
            changes,
        };
        let draft = edit(&mut document, order)?;
        let text = String::from_utf8(draft.files.content).expect("it is text");
        Ok((draft.sheet, text))
    }

    /// Builds a change of a setting.
    fn setting(group: &str, key: &str, value: &str) -> Change {
        Change::Set {
            group: group.to_owned(),
            key: key.to_owned(),
            value: value.to_owned(),
        }
    }

    /// A copy without changes only has another name.
    #[test]
    fn copies_keep_everything() {
        let (_, text) = change(&[]).expect("nothing changes");
        assert_eq!(text, TEXT.replace("Name=Old", "Name=New"));
    }

    /// Only the setting that somebody changes is another one.
    #[test]
    fn settings_can_be_changed() {
        let changes = [
            setting("top", "Timelimit", "30"),
            setting("3", "Invincible", "true"),
        ];
        let (sheet, text) = change(&changes).expect("the changes are valid");
        let expected = TEXT.replace("Name=Old", "Name=New");
        let expected = expected.replace("Timelimit=60.0", "Timelimit=30");
        assert_eq!(
            text,
            expected.replace("Invincible=False", "Invincible=true")
        );
        assert_eq!(sheet.groups[0].fields[0].value, "30");
        for (group, key, value) in [
            ("top", "Timelimit", "soon"),
            ("top", "Name", "x"),
            ("top", "Unknown", "1"),
            ("9", "Name", "x"),
        ] {
            assert!(change(&[setting(group, key, value)]).is_err(), "{key}");
        }
    }

    /// The sheet says what each section is about, and whether the scenario uses it.
    #[test]
    fn sections_are_described() {
        let (sheet, _) = change(&[]).expect("nothing changes");
        let groups = sheet.groups.iter();
        let found: Vec<_> = groups.map(|group| (group.kind, group.is_used)).collect();
        let expected = [
            ("scenario", true),
            ("bot", true),
            ("bot", false),
            ("player", true),
            ("bot", true),
            ("weapon", true),
        ];
        assert_eq!(found, expected);
        let health = &sheet.groups[4].fields[0];
        assert_eq!((health.label, health.unit), (Some("Health"), "HP"));
    }

    /// Items are where a player sees them, so the scale of the map counts.
    #[test]
    fn items_have_the_scale_of_the_map() {
        let (sheet, _) = change(&[]).expect("nothing changes");
        assert_eq!(sheet.items[0].middle, [2.0, 4.0, 6.0]);
        let place = Change::Place {
            item: "0".to_owned(),
            middle: [20.0, 4.0, 6.0],
            size: [1.0; 3],
            turn: [0.0; 3],
        };
        let (_, text) = change(&[place]).expect("the place is valid");
        assert!(text.contains("\"location\":\"10.000000, 2.000000, 3.000000\""));
        assert!(text.contains("\"scale\":\"1.0, 1.0, 1.0\""));
    }
}
