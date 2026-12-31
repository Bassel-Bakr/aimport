//! Looks for all files that the game needs before it starts a scenario, in its order (`Load Scenario Data From Custom` in `Aimbeast_Functions_Lib`, docs/app.md, "Files that are missing").

#[cfg(test)]
mod tests;

use std::error::Error;
use std::fmt;

use crate::common::profiles::PROFILES;
use crate::file::files::{Files, Profile, Purpose};
use crate::file::format::{SaveObject, Value};
use crate::file::schema::{BOT, CHARACTER, Class, MAP, MOVEMENT, RECORDING, WEAPON};
use crate::play::events::{arms, value};
use contracts::report::Report;
use contracts::trainer::FindFile;
use support::settings::{Settings, shorten};

/// The files without which the game does not start a scenario.
#[derive(Debug, Default)]
pub(crate) struct Missing(Vec<Need>);

/// A file that is missing.
#[derive(Debug)]
struct Need {
    /// What it is called.
    file: String,
    /// The files that name it, unless the scenario itself does.
    owners: Vec<String>,
}

impl fmt::Display for Missing {
    /// Tells a player which files are missing.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let files: Vec<_> = self.0.iter().map(Need::to_string).collect();
        write!(
            f,
            "Files of this scenario are missing or damaged: {}. Aimbeast does not start it without them either.",
            files.join(", ")
        )
    }
}

impl Error for Missing {}

impl fmt::Display for Need {
    /// Names the file, and those that name it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.file)?;
        if self.owners.is_empty() {
            return Ok(());
        }
        write!(f, " (for {})", self.owners.join(", "))
    }
}

/// Checks that all files are there that the game needs to start a scenario.
pub(crate) fn check(
    scenario: &SaveObject,
    settings: &Settings,
    find_file: FindFile,
) -> Result<(), Missing> {
    let mut unused = Report::default();
    let mut search = Search {
        files: Files::new(find_file, &mut unused).with(Purpose::Play),
        missing: Missing::default(),
    };
    search.has(&MAP, settings.text("Map"), None);
    search.look_at_player(settings.text("CharacterProfile"));
    for weapon in arms(scenario, settings).skip(1) {
        search.has(&WEAPON, &weapon, None);
    }
    if let Some(Value::Strs(bots)) = value(scenario, "Bots") {
        bots.iter()
            .for_each(|bot| search.look_at_bot(&bot.to_string()));
    }
    let missing = search.missing;
    if missing.0.is_empty() {
        Ok(())
    } else {
        Err(missing)
    }
}

/// Looks for the files of a scenario.
struct Search<'a> {
    /// Finds and reads them.
    files: Files<'a>,
    /// Those that are missing so far.
    missing: Missing,
}

impl Search<'_> {
    /// Tells whether the game gets something from a file, and notes it if not.
    fn has(&mut self, class: &'static Class, name: &str, owner: Option<&Profile>) -> bool {
        let is_there = self.files.has(class, name);
        if !is_there {
            self.note(class, name, owner);
        }
        is_there
    }

    /// Notes a file that is missing, once for all that name it.
    fn note(&mut self, class: &Class, name: &str, owner: Option<&Profile>) {
        let extension = class.extension;
        let file = if name.is_empty() {
            format!("a .{extension} file without a name")
        } else {
            format!("{}.{extension}", shorten(name))
        };
        let needs = &mut self.missing.0;
        let known = needs
            .iter()
            .position(|need| need.file.eq_ignore_ascii_case(&file));
        let place = known.unwrap_or_else(|| {
            needs.push(Need {
                file,
                owners: Vec::new(),
            });
            needs.len() - 1
        });
        let owners = &mut needs[place].owners;
        let new = owner.map(|owner| owner.source.clone());
        owners.extend(new.filter(|new| !owners.contains(new)));
    }

    /// Looks for the character of the player, then for its weapon, and then for the recording that moves it, if one does (`Aimbeast_Functions_Lib` 2102 to 3130).
    fn look_at_player(&mut self, name: &str) {
        if !self.has(&CHARACTER, name, None) {
            return;
        }
        let Some(player) = self.files.whole(&CHARACTER, name) else {
            return;
        };
        let has_weapon = self.has(&WEAPON, &player.text("Weapon"), Some(&player));
        if has_weapon && player.flag("EnablePossession?") {
            self.has(
                &RECORDING,
                &player.text("PossessionMovProfile"),
                Some(&player),
            );
        }
    }

    /// Looks for a bot, then for its weapon if it shoots, and then for all movement profiles that it counts if it moves (`Aimbeast_Functions_Lib` 8582 to 11520). The game has no name for one
    /// after the tenth.
    fn look_at_bot(&mut self, name: &str) {
        if !self.has(&BOT, name, None) {
            return;
        }
        let Some(bot) = self.files.whole(&BOT, name) else {
            return;
        };
        if bot.flag("CanShoot?") && !self.has(&WEAPON, &bot.text("Weapon"), Some(&bot)) {
            return;
        }
        if !bot.flag("EnableBotMovement?") {
            return;
        }
        let is_recorded = bot.text("MovementProfilesType").eq_ignore_ascii_case("TDS");
        let class = if is_recorded { &RECORDING } else { &MOVEMENT };
        let count = bot.signed("MovementProfilesCount").round() as usize;
        for [profile, ..] in PROFILES.iter().take(count) {
            self.has(class, &bot.text(profile), Some(&bot));
        }
        if count > PROFILES.len() {
            self.has(class, "", Some(&bot));
        }
    }
}
