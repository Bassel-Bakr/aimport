//! Finds the abilities of bots, and says which of them are lost.

use crate::common::ability;
use crate::dash::read as dashes;
use crate::file::kinds::{ABILITIES, DASH, GUN, Kind, MELEE, WEAPON};
use crate::file::names::{split_extension, split_names};
use crate::file::profiles::Profiles;
use crate::reaction::pushes::push;
use crate::weapon::read::reaches_nobody;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::Bot;
use support::settings::Settings;

/// Reason for melee abilities that hurt or push others, unless they are the pushes of a helper.
pub(crate) const MELEE_HITS: &str = "its melee hits on others are lost";

/// Reason for abilities of a bot that shoot, unless it only kills itself with them.
pub(crate) const GUN_ABILITIES: &str = "the shots of its abilities are lost";

/// Reason for a dash that is lost, because another one is converted.
const OTHER_DASH: &str = "another one of its dashes is converted instead, which moves it farther";

/// Tells whether a movement ability moves a bot or changes its health.
fn does_something(ability: &Settings) -> bool {
    let keys = ["MainVelocity", "UpVelocity", "HealthRestore"];
    keys.iter().any(|key| ability.signed(key) != 0.0)
}

/// Reads the abilities of a bot with this character that shoot a weapon, each with that weapon.
pub(crate) fn guns<'a>(
    profiles: &Profiles<'a>,
    bot: &Sourced<Settings>,
    body: &Settings,
) -> Vec<[Sourced<Settings<'a>>; 2]> {
    let abilities = split_names(body.text("AbilityProfileNames")).into_iter();
    let abilities = abilities.map(|name| split_extension(name, &["abilwep"]));
    let abilities = abilities.filter(|(name, extension)| {
        !extension.is_empty() && profiles.section(&GUN, name).is_some()
    });
    let abilities = abilities.map(|(name, _)| {
        let ability = profiles.find(&GUN, name, &bot.sources);
        let name = split_extension(ability.value.text("WeaponProfile"), &["wep"]).0;
        let weapon = profiles.find(&WEAPON, name, &ability.sources);
        [ability, weapon]
    });
    abilities.collect()
}

/// Returns the abilities of a bot with these settings and this character that are not converted,
/// each with the reason why it is lost if it is. Those that the scenario lacks or that never do
/// anything are left out, and so are those that the sources of converted parts name.
pub(crate) fn lost<'a>(
    profiles: &Profiles<'a>,
    bot: &Bot,
    [profile, body]: [&Settings; 2],
    converted: &[String],
) -> Vec<(Sourced<Settings<'a>>, Option<&'static str>)> {
    let names = split_names(body.text("AbilityProfileNames")).into_iter();
    let lost = names.filter_map(|name| lost_ability(profiles, name, bot, [profile, body]));
    let lost = lost.filter(|(ability, _)| {
        let mut sources = ability.sources.iter();
        !sources.any(|source| converted.contains(source))
    });
    lost.collect()
}

/// Reads an ability of a bot with these settings and this character by the name in its list, if
/// the scenario has it, it is no sprint, and it can do anything, with the reason why it is lost. A
/// melee ability of a helper is converted with its pushes.
fn lost_ability<'a>(
    profiles: &Profiles<'a>,
    name: &str,
    bot: &Bot,
    [profile, body]: [&Settings; 2],
) -> Option<(Sourced<Settings<'a>>, Option<&'static str>)> {
    let extensions = ["abilmov", "abilmelee", "abilwep"];
    let (stem, extension) = split_extension(name, &extensions);
    let kind = match extension {
        "abilmov" => &DASH,
        "abilmelee" => &MELEE,
        "abilwep" => &GUN,
        _ => return None,
    };
    profiles.section(kind, stem)?;
    let ability = profiles.find(kind, stem, &[]);
    let settings = &ability.value;
    let is_used = ability::hurts(settings) || ability::is_used(settings, profile);
    let is_helper = bot.is_helper;
    let pushes = extension == "abilmelee" && push(settings, profile, body).is_some();
    let reason = match extension {
        "abilmov" if !does_something(settings) || !dashes::can_work(settings, bot) => None,
        "abilmov" if bot.dash.is_some() && dashes::is_any_dash(settings, profile) => {
            Some(OTHER_DASH)
        }
        "abilmov" => Some(ABILITIES),
        "abilmelee" if is_helper && pushes => None,
        "abilmelee" => (pushes || settings.signed("HurtboxDamage") > 0.0).then_some(MELEE_HITS),
        _ => {
            let weapon = split_extension(settings.text("WeaponProfile"), &["wep"]).0;
            let weapon = WEAPON.read(profiles.section(&WEAPON, weapon));
            (!reaches_nobody(&weapon)).then_some(GUN_ABILITIES)
        }
    };
    let is_kept = reason.is_some() || is_helper && pushes;
    (is_used && is_kept).then_some((ability, reason))
}

/// Reads the abilities of a kind with this extension of a bot with this character that the
/// scenario has.
pub(crate) fn of_kind<'a>(
    profiles: &Profiles<'a>,
    bot: &Sourced<Settings>,
    body: &Settings,
    kind: &'static Kind,
    extension: &str,
) -> Vec<Sourced<Settings<'a>>> {
    let abilities = split_names(body.text("AbilityProfileNames")).into_iter();
    let abilities = abilities.map(|name| split_extension(name, &[extension]));
    let abilities = abilities.filter(|(name, extension)| {
        !extension.is_empty() && profiles.section(kind, name).is_some()
    });
    let abilities = abilities.map(|(name, _)| profiles.find(kind, name, &bot.sources));
    abilities.collect()
}
